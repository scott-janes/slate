//! Semantic search: Pages found by meaning rather than by their words.
//! Each Page is cut into chunks (see [`chunks`]: one per paragraph, a
//! heading with the paragraph under it, a code block whole), each chunk is
//! turned into a vector by an [`Embedder`] (the real one is all-MiniLM-L6-v2
//! through fastembed, see `crate::embedding`; tests use [`FakeEmbedder`]), and
//! a query is ranked against them by cosine similarity: a Page scores as
//! its closest chunk, and the hit shows that chunk's first line of text.
//! "Similar pages" ranks the other Pages against the mean of a Page's chunks.
//!
//! The vectors live in the Space's cache folder (`<cache root>/<space>/semantic`),
//! never in the Space: one file, written whole and atomically, holding each
//! Page's size and modified time beside its chunks. Opening it embeds only
//! the Pages changed since (and drops those gone); [`SemanticIndex::update`]
//! follows the watcher's batches. Vectors of another model, or of another
//! [`VERSION`], are thrown away and every Page embedded again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};

use crate::search::{SearchHit, SearchResults, Stamp, cut, stamp, title};
use crate::spaces::{Space, SpacesConfig};
use crate::watcher::{Change, ChangeKind};

/// Bumped when chunking or the file changes: vectors of another version are rebuilt.
pub const VERSION: u32 = 1;
/// The vectors' folder in the Space's cache folder.
const FOLDER: &str = "semantic";
const FILE: &str = "vectors.bin";
/// What the file starts with.
const MAGIC: &[u8; 8] = b"SLATEVEC";
/// A chunk longer than this (in characters) is cut at a line end.
const MAX_CHUNK: usize = 1000;
/// A Page scoring less than this against a query (or Page) isn't listed.
pub const MIN_SCORE: f32 = 0.15;

/// `[semantic]` in config.toml. Off by default: turning it on downloads
/// the model (see `crate::embedding`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SemanticSettings {
    pub enabled: bool,
    /// Which embedder model runs (`crate::embedding`): empty or unset is
    /// the default, `all-MiniLM-L6-v2`. Vectors of another model are
    /// thrown away, so changing it re-embeds every Page.
    pub model: String,
}

impl Default for SemanticSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            model: crate::embedding::MODEL.to_string(),
        }
    }
}

/// Turns text into vectors. The real one is a local model; tests use [`FakeEmbedder`].
pub trait Embedder: Send + Sync {
    /// The model's name: vectors made by another model are rebuilt.
    fn model(&self) -> &str;
    /// One vector per text, all of the same length.
    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, String>;
}

/// A stand-in for the model, for tests and for trying the app without the
/// download (`SLATE_EMBEDDER=fake`): each word (letters and digits,
/// lowercased) adds one to a dimension picked by its hash, then the
/// vector is scaled to length 1. Texts sharing words are close; texts
/// sharing none are at 0. Counts how many texts it embedded.
#[derive(Debug)]
pub struct FakeEmbedder {
    name: String,
    embedded: AtomicUsize,
}

impl Default for FakeEmbedder {
    fn default() -> Self {
        Self::named("fake")
    }
}

impl FakeEmbedder {
    const DIMS: usize = 4096;

    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_string(),
            embedded: AtomicUsize::new(0),
        }
    }

    /// How many texts it has embedded.
    pub fn embedded(&self) -> usize {
        self.embedded.load(Ordering::SeqCst)
    }
}

impl Embedder for FakeEmbedder {
    fn model(&self) -> &str {
        &self.name
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, String> {
        self.embedded.fetch_add(texts.len(), Ordering::SeqCst);
        Ok(texts
            .iter()
            .map(|text| {
                let mut v = vec![0.0f32; Self::DIMS];
                for word in text
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| !w.is_empty())
                {
                    // FNV-1a, so the same word lands in the same place on every run.
                    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
                    for b in word.to_lowercase().bytes() {
                        hash ^= u64::from(b);
                        hash = hash.wrapping_mul(0x0100_0000_01b3);
                    }
                    v[(hash % Self::DIMS as u64) as usize] += 1.0;
                }
                normalised(v)
            })
            .collect())
    }
}

/// One chunk of a Page: its 1-based first line and its text (lines joined by `\n`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub line: usize,
    pub text: String,
}

/// A chunk as the index keeps it: where it is, the line a hit shows, and its vector.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    /// The 1-based line a hit opens at: the chunk's first line that isn't a heading.
    line: usize,
    /// That line, trimmed and cut like a full-text snippet.
    snippet: String,
    #[serde(skip)]
    vector: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PageEntry {
    stamp: Stamp,
    title: String,
    chunks: Vec<Entry>,
}

/// The file's header (the vectors follow it, in page then chunk order).
#[derive(Debug, Default, Serialize, Deserialize)]
struct Header {
    version: u32,
    model: String,
    dims: usize,
    pages: BTreeMap<String, PageEntry>,
}

#[derive(Debug, thiserror::Error)]
pub enum SemanticError {
    #[error("can't use the semantic index in {}: {problem}", path.display())]
    Index { path: PathBuf, problem: String },
    #[error("the embedding model failed: {0}")]
    Embed(String),
    #[error(transparent)]
    Spaces(#[from] crate::spaces::SpacesError),
    #[error(transparent)]
    Pages(#[from] crate::pages::PageError),
}

/// One Space's vectors.
pub struct SemanticIndex {
    dir: PathBuf,
    embedder: Arc<dyn Embedder>,
    data: Header,
}

impl std::fmt::Debug for SemanticIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SemanticIndex")
            .field("dir", &self.dir)
            .field("model", &self.data.model)
            .finish()
    }
}

impl SemanticIndex {
    /// `space`'s vectors from its cache folder (empty if missing, unreadable,
    /// or of another model or version), caught up with the Pages on disk.
    pub fn open(
        config: &SpacesConfig,
        space: &Space,
        embedder: Arc<dyn Embedder>,
    ) -> Result<Self, SemanticError> {
        let dir = config.cache_dir(space)?.join(FOLDER);
        let data = read(&dir.join(FILE))
            .filter(|h| h.version == VERSION && h.model == embedder.model())
            .unwrap_or_else(|| Header {
                version: VERSION,
                model: embedder.model().to_string(),
                dims: 0,
                pages: BTreeMap::new(),
            });
        let mut index = Self {
            dir,
            embedder,
            data,
        };
        index.sync(space)?;
        Ok(index)
    }

    /// Embeds every Page whose size or modified time differs from when it
    /// was embedded and drops those gone; writes the file if anything changed.
    fn sync(&mut self, space: &Space) -> Result<(), SemanticError> {
        let on_disk: BTreeMap<String, Stamp> = space
            .pages()?
            .into_iter()
            .filter_map(|path| {
                let stamp = stamp(&space.path().join(&path))?;
                Some((path, stamp))
            })
            .collect();
        let mut changes: Vec<(String, bool)> = self
            .data
            .pages
            .keys()
            .filter(|p| !on_disk.contains_key(*p))
            .map(|p| (p.clone(), false))
            .collect();
        changes.extend(
            on_disk
                .iter()
                .filter(|(p, s)| self.data.pages.get(*p).map(|e| &e.stamp) != Some(s))
                .map(|(p, _)| (p.clone(), true)),
        );
        let wrote_before = self.dir.join(FILE).exists();
        if changes.is_empty() && wrote_before {
            return Ok(());
        }
        self.apply(space, &changes)
    }

    /// Follows a batch of changed Pages: removed ones drop out, the others are embedded again.
    pub fn update(&mut self, space: &Space, changes: &[Change]) -> Result<(), SemanticError> {
        let changes: Vec<(String, bool)> = changes
            .iter()
            .map(|c| (c.path.clone(), c.kind != ChangeKind::Removed))
            .collect();
        if changes.is_empty() {
            return Ok(());
        }
        self.apply(space, &changes)
    }

    /// Embeds (`true`) or drops (`false`) each Page, then writes the file.
    /// A Page that can't be read is dropped.
    fn apply(&mut self, space: &Space, changes: &[(String, bool)]) -> Result<(), SemanticError> {
        let mut read_pages: Vec<(String, Stamp, String, Vec<Piece>)> = Vec::new();
        for (path, present) in changes {
            self.data.pages.remove(path);
            if !present {
                continue;
            }
            let file = space.path().join(path);
            let (Some(stamp), Ok(text)) = (stamp(&file), std::fs::read_to_string(&file)) else {
                continue;
            };
            read_pages.push((path.clone(), stamp, title(path, &text), pieces(&text)));
        }
        let texts: Vec<&str> = read_pages
            .iter()
            .flat_map(|(_, _, _, pieces)| pieces.iter().map(|p| p.chunk.text.as_str()))
            .collect();
        let mut vectors = if texts.is_empty() {
            Vec::new()
        } else {
            self.embedder
                .embed(&texts)
                .map_err(SemanticError::Embed)?
                .into_iter()
                .map(normalised)
                .collect()
        };
        if vectors.len() != texts.len() {
            return Err(SemanticError::Embed(format!(
                "{} vectors for {} texts",
                vectors.len(),
                texts.len()
            )));
        }
        if let Some(first) = vectors.first() {
            self.data.dims = first.len();
        }
        let mut vectors = vectors.drain(..);
        for (path, stamp, title, pieces) in read_pages {
            let chunks = pieces
                .into_iter()
                .map(|p| Entry {
                    line: p.show_line,
                    snippet: cut(&p.show_text, &[]).0,
                    vector: vectors.next().expect("counted above"),
                })
                .collect();
            self.data.pages.insert(
                path,
                PageEntry {
                    stamp,
                    title,
                    chunks,
                },
            );
        }
        self.save()
    }

    fn save(&self) -> Result<(), SemanticError> {
        let failed = |problem: String| SemanticError::Index {
            path: self.dir.clone(),
            problem,
        };
        std::fs::create_dir_all(&self.dir).map_err(|e| failed(e.to_string()))?;
        let header = serde_json::to_vec(&self.data).map_err(|e| failed(e.to_string()))?;
        let mut bytes = Vec::with_capacity(MAGIC.len() + 8 + header.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&(header.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&header);
        for page in self.data.pages.values() {
            for chunk in &page.chunks {
                for x in &chunk.vector {
                    bytes.extend_from_slice(&x.to_le_bytes());
                }
            }
        }
        let mut file =
            tempfile::NamedTempFile::new_in(&self.dir).map_err(|e| failed(e.to_string()))?;
        std::io::Write::write_all(&mut file, &bytes).map_err(|e| failed(e.to_string()))?;
        file.persist(self.dir.join(FILE))
            .map_err(|e| failed(e.to_string()))?;
        Ok(())
    }

    /// The Pages closest in meaning to `query`, best first, at most `limit`.
    pub fn search(&self, query: &str, limit: usize) -> Result<SearchResults, SemanticError> {
        if query.trim().is_empty() {
            return Ok(SearchResults {
                hits: Vec::new(),
                total: 0,
            });
        }
        let vector = self
            .embedder
            .embed(&[query.trim()])
            .map_err(SemanticError::Embed)?
            .pop()
            .map(normalised)
            .ok_or_else(|| SemanticError::Embed("no vector for the query".into()))?;
        Ok(self.rank(&vector, None, limit))
    }

    /// The other Pages closest to the Page at `path` (the mean of its
    /// chunks), best first, at most `limit`. Nothing for a Page with no
    /// chunks or not in the Space.
    pub fn similar(&self, path: &str, limit: usize) -> Result<SearchResults, SemanticError> {
        let Some(page) = self.data.pages.get(path).filter(|p| !p.chunks.is_empty()) else {
            return Ok(SearchResults {
                hits: Vec::new(),
                total: 0,
            });
        };
        let mut mean = vec![0.0f32; self.data.dims];
        for chunk in &page.chunks {
            for (m, x) in mean.iter_mut().zip(&chunk.vector) {
                *m += x;
            }
        }
        Ok(self.rank(&normalised(mean), Some(path), limit))
    }

    /// Every Page (but `skip`) scored as its closest chunk to `vector`.
    fn rank(&self, vector: &[f32], skip: Option<&str>, limit: usize) -> SearchResults {
        let mut scored: Vec<(f32, &str, &PageEntry, &Entry)> = self
            .data
            .pages
            .iter()
            .filter(|(path, _)| Some(path.as_str()) != skip)
            .filter_map(|(path, page)| {
                page.chunks
                    .iter()
                    .map(|c| (dot(vector, &c.vector), c))
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(score, chunk)| (score, path.as_str(), page, chunk))
            })
            .filter(|(score, ..)| *score >= MIN_SCORE)
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        let total = scored.len();
        let hits = scored
            .into_iter()
            .take(limit)
            .map(|(score, path, page, chunk)| SearchHit {
                path: path.to_string(),
                title: page.title.clone(),
                line: chunk.line,
                snippet: chunk.snippet.clone(),
                ranges: Vec::new(),
                score,
            })
            .collect();
        SearchResults { hits, total }
    }
}

/// Reads the file: the header, then each chunk's vector. None if it isn't one.
fn read(file: &Path) -> Option<Header> {
    let bytes = std::fs::read(file).ok()?;
    let rest = bytes.strip_prefix(MAGIC)?;
    let (len, rest) = rest.split_at_checked(8)?;
    let len = usize::try_from(u64::from_le_bytes(len.try_into().ok()?)).ok()?;
    let (header, mut floats) = rest.split_at_checked(len)?;
    let mut header: Header = serde_json::from_slice(header).ok()?;
    let dims = header.dims;
    for page in header.pages.values_mut() {
        for chunk in &mut page.chunks {
            let (these, more) = floats.split_at_checked(dims * 4)?;
            chunk.vector = these
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            floats = more;
        }
    }
    floats.is_empty().then_some(header)
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn normalised(mut v: Vec<f32>) -> Vec<f32> {
    let length = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if length > 0.0 {
        for x in &mut v {
            *x /= length;
        }
    }
    v
}

/// A chunk and the line a hit on it shows.
struct Piece {
    chunk: Chunk,
    show_line: usize,
    show_text: String,
}

/// `text`'s chunks, after its frontmatter: one per paragraph (a run of
/// lines that aren't blank); a heading goes with the paragraph right under
/// it (and stands alone before another heading or at the end); a fenced
/// code block stays whole, blank lines and all; a chunk longer than
/// [`MAX_CHUNK`] characters is cut at line ends; one with no letter or
/// digit (`---`) is left out.
pub fn chunks(text: &str) -> Vec<Chunk> {
    pieces(text).into_iter().map(|p| p.chunk).collect()
}

fn pieces(text: &str) -> Vec<Piece> {
    let lines: Vec<&str> = text.lines().collect();
    let mut start = 0;
    if lines.first().is_some_and(|l| l.trim_end() == "---")
        && let Some(close) = lines[1..].iter().position(|l| l.trim_end() == "---")
    {
        start = close + 2;
    }
    // Paragraphs and headings as (first line index, lines).
    let mut blocks: Vec<(usize, Vec<&str>, bool)> = Vec::new();
    let mut current: Option<(usize, Vec<&str>)> = None;
    let mut fence: Option<String> = None;
    for (i, line) in lines.iter().enumerate().skip(start) {
        let trimmed = line.trim_start();
        if let Some(f) = &fence {
            current.as_mut().expect("in a block").1.push(line);
            if trimmed.starts_with(f.as_str())
                && trimmed
                    .trim_end()
                    .chars()
                    .all(|c| c == f.chars().next().unwrap())
            {
                fence = None;
            }
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let c = trimmed.chars().next().expect("not empty");
            fence = Some(trimmed.chars().take_while(|x| *x == c).collect());
        }
        if line.trim().is_empty() {
            if let Some((first, body)) = current.take() {
                blocks.push((first, body, false));
            }
        } else if is_heading(trimmed) {
            if let Some((first, body)) = current.take() {
                blocks.push((first, body, false));
            }
            blocks.push((i, vec![*line], true));
        } else {
            current.get_or_insert_with(|| (i, Vec::new())).1.push(line);
        }
    }
    if let Some((first, body)) = current.take() {
        blocks.push((first, body, false));
    }
    let mut out = Vec::new();
    let mut heading: Option<(usize, &str)> = None;
    for (first, body, is_head) in blocks {
        if is_head {
            if let Some((at, h)) = heading.take() {
                push(&mut out, at, vec![h], None);
            }
            heading = Some((first, body[0]));
            continue;
        }
        for (at, part) in cut_long(first, body) {
            match heading.take() {
                Some((h_at, h)) => {
                    let mut all = vec![h];
                    all.extend(part);
                    push(&mut out, h_at, all, Some(at));
                }
                None => push(&mut out, at, part, None),
            }
        }
    }
    if let Some((at, h)) = heading.take() {
        push(&mut out, at, vec![h], None);
    }
    out
}

/// Adds a chunk starting at line index `at`; its hit shows `show` (a line
/// index) else its first line that isn't a heading, else its first.
fn push(out: &mut Vec<Piece>, at: usize, lines: Vec<&str>, show: Option<usize>) {
    let text = lines.join("\n");
    if !text.chars().any(char::is_alphanumeric) {
        return;
    }
    let (show_line, show_text) = match show {
        Some(i) => (i, lines[1]),
        None => (at, lines[0]),
    };
    out.push(Piece {
        chunk: Chunk { line: at + 1, text },
        show_line: show_line + 1,
        show_text: show_text.to_string(),
    });
}

/// `body` (starting at line index `first`) in parts of at most [`MAX_CHUNK`] characters, cut at line ends.
fn cut_long(first: usize, body: Vec<&str>) -> Vec<(usize, Vec<&str>)> {
    let mut parts: Vec<(usize, Vec<&str>)> = Vec::new();
    let mut size = 0;
    for (i, line) in body.into_iter().enumerate() {
        let len = line.chars().count() + 1;
        match parts.last_mut() {
            Some((_, lines)) if size + len <= MAX_CHUNK => {
                lines.push(line);
                size += len;
            }
            _ => {
                parts.push((first + i, vec![line]));
                size = len;
            }
        }
    }
    parts
}

fn is_heading(line: &str) -> bool {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&hashes) && line[hashes..].starts_with([' ', '\t'])
}
