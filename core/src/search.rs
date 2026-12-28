//! Full-text search: a tantivy index per Space, kept in the Space's cache
//! folder (`<cache root>/<space>/search`), never in the Space. The Pages
//! are the only source of truth: an index that is missing, unreadable or
//! of another version is built again from them, and opening one catches it
//! up with Pages changed while nothing watched (each Page's size and
//! modified time are kept in `pages.json` beside it). While open it
//! follows the watcher's batches ([`SearchIndex::update`]).
//!
//! The app and `slate mcp` may both open a Space's index. Neither holds
//! tantivy's writer between changes; a change waits briefly for the other's
//! to finish.
//!
//! Query syntax ([`SearchIndex::search`]): words (every one must match, in
//! any case), `"a phrase"`, a word with parts (`TICK-013`) as a phrase,
//! `-word` or `-"a phrase"` to leave Pages out, `title:` and `path:` to look
//! only there, `fm:` to look in the frontmatter (which plain words never
//! match); the last word matches as a prefix while it is being typed (no
//! space after it). A match in the title counts most, then the path.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tantivy::collector::{Count, DocSetCollector, TopDocs};
use tantivy::directory::error::LockError;
use tantivy::query::{
    BooleanQuery, BoostQuery, FuzzyTermQuery, Occur, PhrasePrefixQuery, PhraseQuery, Query,
    TermQuery,
};
use tantivy::schema::{Field, IndexRecordOption, STORED, STRING, Schema, TEXT, Value};
use tantivy::tokenizer::TextAnalyzer;
use tantivy::{Index, IndexReader, IndexWriter, ReloadPolicy, TantivyDocument, Term};

use crate::format::Document;
use crate::spaces::{Space, SpacesConfig};
use crate::watcher::{Change, ChangeKind};

/// Bumped when the schema or what is indexed changes: an index of another
/// version is built again.
const VERSION: u32 = 2;
/// The index's folder in the Space's cache folder.
const FOLDER: &str = "search";
const MANIFEST: &str = "pages.json";
/// The longest snippet, in characters, before the `…`s.
const SNIPPET_CHARS: usize = 160;
/// How much of a long line is kept before its first match.
const SNIPPET_LEAD: usize = 40;
const TITLE_BOOST: f32 = 3.0;
const PATH_BOOST: f32 = 1.5;
/// How long a change waits for another process's change to the index.
const LOCK_WAIT: Duration = Duration::from_secs(3);
const WRITER_MEMORY: usize = 20_000_000;

/// One Page that matched.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchHit {
    /// The Space-relative path.
    pub path: String,
    /// The Page's first `# ` heading, else its file name without `.md`.
    pub title: String,
    /// The 1-based line the snippet is from.
    pub line: usize,
    /// That line, trimmed (a long one cut around its first match, with `…`).
    pub snippet: String,
    /// The matched words in `snippet`, as `[from, to)` character
    /// (Unicode scalar, not byte) offsets.
    pub ranges: Vec<[usize; 2]>,
    pub score: f32,
}

/// The best hits, and how many Pages matched in all.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchResults {
    pub hits: Vec<SearchHit>,
    pub total: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error("can't use the search index in {}: {problem}", path.display())]
    Index { path: PathBuf, problem: String },
    #[error(transparent)]
    Spaces(#[from] crate::spaces::SpacesError),
    #[error(transparent)]
    Pages(#[from] crate::pages::PageError),
}

/// A Page's size and modified time when it was indexed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Stamp {
    len: u64,
    modified: u64,
}

/// What `pages.json` holds: the index's version and each indexed Page's stamp.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Manifest {
    version: u32,
    pages: BTreeMap<String, Stamp>,
}

#[derive(Clone, Copy)]
struct Fields {
    /// The path as written, for finding the Page's document again.
    id: Field,
    /// The path's words.
    path: Field,
    title: Field,
    /// The words after the frontmatter.
    body: Field,
    /// The frontmatter's words (`fm:`).
    frontmatter: Field,
    /// The whole file, for the snippet.
    text: Field,
}

/// One Space's full-text index. A clone shares it (tantivy's index and
/// reader), so a search needn't hold the lock that guards its updates.
#[derive(Clone)]
pub struct SearchIndex {
    dir: PathBuf,
    index: Index,
    reader: IndexReader,
    fields: Fields,
}

impl std::fmt::Debug for SearchIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchIndex")
            .field("dir", &self.dir)
            .finish()
    }
}

fn schema() -> (Schema, Fields) {
    let mut builder = Schema::builder();
    let fields = Fields {
        id: builder.add_text_field("id", STRING | STORED),
        path: builder.add_text_field("path", TEXT),
        title: builder.add_text_field("title", TEXT | STORED),
        body: builder.add_text_field("body", TEXT),
        frontmatter: builder.add_text_field("frontmatter", TEXT),
        text: builder.add_text_field("text", STORED),
    };
    (builder.build(), fields)
}

impl SearchIndex {
    /// `space`'s index in its cache folder, built if missing (or unusable)
    /// and caught up with the Pages on disk.
    pub fn open(config: &SpacesConfig, space: &Space) -> Result<Self, SearchError> {
        let cache = config.cache_dir(space)?;
        let dir = cache.join(FOLDER);
        let mut index = match Self::open_existing(&dir) {
            Some(index) => index,
            None => Self::rebuild(&cache, &dir)?,
        };
        index.sync(space)?;
        Ok(index)
    }

    /// Builds the index at `dir` afresh, holding the cache folder's search
    /// lock (`.search.lock`) so the app and `slate mcp` never wipe each
    /// other's: whoever comes second finds it built. The new index is made
    /// in a temp folder beside it and renamed into place, so `dir` is never
    /// half made.
    fn rebuild(cache: &Path, dir: &Path) -> Result<Self, SearchError> {
        let failed = |problem: String| SearchError::Index {
            path: dir.to_path_buf(),
            problem,
        };
        let io = |e: std::io::Error| failed(e.to_string());
        std::fs::create_dir_all(cache).map_err(io)?;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(cache.join(".search.lock"))
            .map_err(io)?;
        lock.lock().map_err(io)?;
        if let Some(index) = Self::open_existing(dir) {
            return Ok(index);
        }
        let fresh = tempfile::Builder::new()
            .prefix(".search-new-")
            .tempdir_in(cache)
            .map_err(io)?;
        drop(Self::create(fresh.path())?);
        if dir.exists() {
            let old = tempfile::Builder::new()
                .prefix(".search-old-")
                .tempdir_in(cache)
                .map_err(io)?;
            std::fs::rename(dir, old.path().join(FOLDER)).map_err(io)?;
        }
        std::fs::rename(fresh.keep(), dir).map_err(io)?;
        Self::open_existing(dir).ok_or_else(|| failed("the new index can't be opened".into()))
    }

    /// The index in `dir`, if it is there, readable and of this version.
    fn open_existing(dir: &Path) -> Option<Self> {
        let manifest = read_manifest(dir)?;
        if manifest.version != VERSION {
            return None;
        }
        let index = Index::open_in_dir(dir).ok()?;
        let (schema, fields) = schema();
        if index.schema() != schema {
            return None;
        }
        // Reading every segment's metadata finds most damage now rather than mid-search.
        let reader = reader(&index).ok()?;
        reader.searcher().segment_readers();
        Some(Self {
            dir: dir.to_path_buf(),
            index,
            reader,
            fields,
        })
    }

    /// A new, empty index in the empty folder `dir`.
    fn create(dir: &Path) -> Result<Self, SearchError> {
        let failed = |problem: String| SearchError::Index {
            path: dir.to_path_buf(),
            problem,
        };
        let (schema, fields) = schema();
        let index = Index::create_in_dir(dir, schema).map_err(|e| failed(e.to_string()))?;
        let reader = reader(&index).map_err(|e| failed(e.to_string()))?;
        let created = Self {
            dir: dir.to_path_buf(),
            index,
            reader,
            fields,
        };
        created.save_manifest(&Manifest {
            version: VERSION,
            pages: BTreeMap::new(),
        })?;
        Ok(created)
    }

    /// Indexes every Page whose size or modified time differs from when it
    /// was indexed and drops those gone. If another process is changing the
    /// index, its committed state is searched as it is.
    fn sync(&mut self, space: &Space) -> Result<(), SearchError> {
        let on_disk: BTreeMap<String, Stamp> = space
            .pages()?
            .into_iter()
            .filter_map(|path| {
                let stamp = stamp(&space.path().join(&path))?;
                Some((path, stamp))
            })
            .collect();
        let indexed = read_manifest(&self.dir).unwrap_or_default().pages;
        let mut changes: Vec<(String, bool)> = indexed
            .keys()
            .filter(|p| !on_disk.contains_key(*p))
            .map(|p| (p.clone(), false))
            .collect();
        changes.extend(
            on_disk
                .iter()
                .filter(|(p, s)| indexed.get(*p) != Some(s))
                .map(|(p, _)| (p.clone(), true)),
        );
        if changes.is_empty() {
            return Ok(());
        }
        match self.apply(space, &changes) {
            Err(SearchError::Index { problem, .. }) if problem == BUSY => Ok(()),
            other => other,
        }
    }

    /// Follows a batch of changed Pages: removed ones drop out, the others
    /// are read again.
    pub fn update(&mut self, space: &Space, changes: &[Change]) -> Result<(), SearchError> {
        let changes: Vec<(String, bool)> = changes
            .iter()
            .map(|c| (c.path.clone(), c.kind != ChangeKind::Removed))
            .collect();
        if changes.is_empty() {
            return Ok(());
        }
        self.apply(space, &changes)
    }

    /// Indexes (`true`) or drops (`false`) each Page, then commits and
    /// records their stamps. A Page that can't be read is dropped.
    fn apply(&mut self, space: &Space, changes: &[(String, bool)]) -> Result<(), SearchError> {
        let failed = |problem: String| SearchError::Index {
            path: self.dir.clone(),
            problem,
        };
        let mut writer = self.writer()?;
        let mut manifest = read_manifest(&self.dir).unwrap_or(Manifest {
            version: VERSION,
            pages: BTreeMap::new(),
        });
        for (path, present) in changes {
            writer.delete_term(Term::from_field_text(self.fields.id, path));
            manifest.pages.remove(path);
            if !present {
                continue;
            }
            let file = space.path().join(path);
            let (Some(stamp), Ok(text)) = (stamp(&file), std::fs::read_to_string(&file)) else {
                continue;
            };
            writer
                .add_document(self.document(path, &text))
                .map_err(|e| failed(e.to_string()))?;
            manifest.pages.insert(path.clone(), stamp);
        }
        writer.commit().map_err(|e| failed(e.to_string()))?;
        self.save_manifest(&manifest)?;
        writer
            .wait_merging_threads()
            .map_err(|e| failed(e.to_string()))?;
        self.reader.reload().map_err(|e| failed(e.to_string()))?;
        Ok(())
    }

    fn document(&self, path: &str, text: &str) -> TantivyDocument {
        let mut doc = TantivyDocument::default();
        doc.add_text(self.fields.id, path);
        doc.add_text(self.fields.path, path);
        doc.add_text(self.fields.title, title(path, text));
        let start = Document::parse(text).body_start();
        doc.add_text(self.fields.frontmatter, &text[..start]);
        doc.add_text(self.fields.body, &text[start..]);
        doc.add_text(self.fields.text, text);
        doc
    }

    /// tantivy's writer, waiting up to [`LOCK_WAIT`] while another process holds it.
    fn writer(&self) -> Result<IndexWriter, SearchError> {
        let start = std::time::Instant::now();
        loop {
            match self.index.writer_with_num_threads(1, WRITER_MEMORY) {
                Ok(writer) => return Ok(writer),
                Err(tantivy::TantivyError::LockFailure(LockError::LockBusy, _))
                    if start.elapsed() < LOCK_WAIT =>
                {
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(tantivy::TantivyError::LockFailure(LockError::LockBusy, _)) => {
                    return Err(SearchError::Index {
                        path: self.dir.clone(),
                        problem: BUSY.to_string(),
                    });
                }
                Err(e) => {
                    return Err(SearchError::Index {
                        path: self.dir.clone(),
                        problem: e.to_string(),
                    });
                }
            }
        }
    }

    fn save_manifest(&self, manifest: &Manifest) -> Result<(), SearchError> {
        let failed = |problem: String| SearchError::Index {
            path: self.dir.clone(),
            problem,
        };
        let json = serde_json::to_string(manifest).map_err(|e| failed(e.to_string()))?;
        let mut file =
            tempfile::NamedTempFile::new_in(&self.dir).map_err(|e| failed(e.to_string()))?;
        std::io::Write::write_all(&mut file, json.as_bytes()).map_err(|e| failed(e.to_string()))?;
        file.persist(self.dir.join(MANIFEST))
            .map_err(|e| failed(e.to_string()))?;
        Ok(())
    }

    /// The Pages matching `query` (see the module docs for its syntax),
    /// best first, at most `limit` of them. Sees everything committed
    /// so far, by this index or by another slate process (`slate mcp`)
    /// sharing its folder.
    pub fn search(&self, query: &str, limit: usize) -> Result<SearchResults, SearchError> {
        self.reader.reload().map_err(|e| SearchError::Index {
            path: self.dir.clone(),
            problem: e.to_string(),
        })?;
        let none = SearchResults {
            hits: Vec::new(),
            total: 0,
        };
        let parts = parse(query);
        let mut analyzer = self
            .index
            .tokenizers()
            .get("default")
            .expect("tantivy has a default tokenizer");
        let mut clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();
        let mut excluded: Vec<(Occur, Box<dyn Query>)> = Vec::new();
        // The words to show in the snippet: the body's, and `fm:`'s.
        let mut words: Vec<(String, bool)> = Vec::new();
        let mut fm_words: Vec<(String, bool)> = Vec::new();
        for part in &parts {
            let tokens = tokens(&mut analyzer, &part.text);
            if tokens.is_empty() {
                continue;
            }
            let fields: Vec<(Field, f32)> = match part.field {
                Some(Scope::Title) => vec![(self.fields.title, 1.0)],
                Some(Scope::Path) => vec![(self.fields.path, 1.0)],
                Some(Scope::Frontmatter) => vec![(self.fields.frontmatter, 1.0)],
                None => vec![
                    (self.fields.title, TITLE_BOOST),
                    (self.fields.path, PATH_BOOST),
                    (self.fields.body, 1.0),
                ],
            };
            if part.exclude {
                excluded.push((Occur::Should, any_field(&fields, &tokens, false)));
            } else {
                clauses.push((Occur::Must, any_field(&fields, &tokens, part.prefix)));
                if part.field != Some(Scope::Path) {
                    let last = tokens.len() - 1;
                    let into = if part.field == Some(Scope::Frontmatter) {
                        &mut fm_words
                    } else {
                        &mut words
                    };
                    into.extend(
                        tokens
                            .into_iter()
                            .enumerate()
                            .map(|(i, t)| (t, part.prefix && i == last)),
                    );
                }
            }
        }
        if clauses.is_empty() || limit == 0 {
            return Ok(none);
        }
        let query = BooleanQuery::new(clauses);
        let failed = |e: tantivy::TantivyError| SearchError::Index {
            path: self.dir.clone(),
            problem: e.to_string(),
        };
        let searcher = self.reader.searcher();
        let (top, total) = if excluded.is_empty() {
            searcher
                .search(
                    &query,
                    &(TopDocs::with_limit(limit).order_by_score(), Count),
                )
                .map_err(failed)?
        } else {
            // The left-out Pages are found on their own and taken away:
            // tantivy (0.27) trips over a phrase under a MustNot.
            let out = searcher
                .search(&BooleanQuery::new(excluded), &DocSetCollector)
                .map_err(failed)?;
            let every = usize::try_from(searcher.num_docs())
                .unwrap_or(usize::MAX)
                .max(1);
            let mut kept: Vec<(f32, tantivy::DocAddress)> = searcher
                .search(&query, &TopDocs::with_limit(every).order_by_score())
                .map_err(failed)?
                .into_iter()
                .filter(|(_, address)| !out.contains(address))
                .collect();
            let total = kept.len();
            kept.truncate(limit);
            (kept, total)
        };
        let mut hits = Vec::with_capacity(top.len());
        for (score, address) in top {
            let doc: TantivyDocument = searcher.doc(address).map_err(failed)?;
            let text_of = |field| {
                doc.get_first(field)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            let path = text_of(self.fields.id);
            let text = text_of(self.fields.text);
            let (line, snippet, ranges) = snippet(&text, &words, &fm_words);
            hits.push(SearchHit {
                path,
                title: text_of(self.fields.title),
                line,
                snippet,
                ranges,
                score,
            });
        }
        Ok(SearchResults { hits, total })
    }
}

/// The problem a change reports when another process held the index too long.
const BUSY: &str = "another slate process is updating it";

fn reader(index: &Index) -> tantivy::Result<IndexReader> {
    index
        .reader_builder()
        .reload_policy(ReloadPolicy::Manual)
        .try_into()
}

fn read_manifest(dir: &Path) -> Option<Manifest> {
    let text = std::fs::read_to_string(dir.join(MANIFEST)).ok()?;
    serde_json::from_str(&text).ok()
}

pub(crate) fn stamp(file: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(file).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some(Stamp {
        len: meta.len(),
        modified: u64::try_from(modified).unwrap_or(u64::MAX),
    })
}

/// A Page's first `# ` heading, else its file name without `.md`.
pub fn title(path: &str, text: &str) -> String {
    crate::board::heading(&Document::parse(text)).unwrap_or_else(|| {
        let file = path.rsplit('/').next().unwrap_or(path);
        file.trim_end_matches(".md").to_string()
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    Title,
    Path,
    Frontmatter,
}

/// One part of a query: a word or a quoted phrase.
#[derive(Debug, PartialEq)]
struct Part {
    text: String,
    exclude: bool,
    field: Option<Scope>,
    /// The last word, still being typed: its last token matches as a prefix.
    prefix: bool,
}

/// Splits a query into its words and quoted phrases.
fn parse(query: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut rest = query;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let mut exclude = false;
        if let Some(after) = rest.strip_prefix('-')
            && !after.is_empty()
            && !after.starts_with(char::is_whitespace)
        {
            exclude = true;
            rest = after;
        }
        let mut field = None;
        for (name, scope) in [
            ("title:", Scope::Title),
            ("path:", Scope::Path),
            ("fm:", Scope::Frontmatter),
        ] {
            if rest
                .get(..name.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(name))
            {
                field = Some(scope);
                rest = &rest[name.len()..];
                break;
            }
        }
        let (text, quoted);
        if let Some(after) = rest.strip_prefix('"') {
            let end = after.find('"').unwrap_or(after.len());
            text = &after[..end];
            rest = after.get(end + 1..).unwrap_or("");
            quoted = true;
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            text = &rest[..end];
            rest = &rest[end..];
            quoted = false;
        }
        parts.push(Part {
            text: text.to_string(),
            exclude,
            field,
            prefix: !quoted && !exclude && rest.is_empty(),
        });
    }
    parts
}

/// `text` as the index's words (split at anything not a letter or digit, lowercased).
fn tokens(analyzer: &mut TextAnalyzer, text: &str) -> Vec<String> {
    let mut stream = analyzer.token_stream(text);
    let mut out = Vec::new();
    while stream.advance() {
        out.push(stream.token().text.clone());
    }
    out
}

/// `tokens` (one word, or a phrase) in any of `fields`, each boosted.
fn any_field(fields: &[(Field, f32)], tokens: &[String], prefix: bool) -> Box<dyn Query> {
    let mut per_field: Vec<(Occur, Box<dyn Query>)> = fields
        .iter()
        .map(|(field, boost)| {
            let terms: Vec<Term> = tokens
                .iter()
                .map(|t| Term::from_field_text(*field, t))
                .collect();
            let query: Box<dyn Query> = match (terms.len(), prefix) {
                (1, false) => Box::new(TermQuery::new(
                    terms[0].clone(),
                    IndexRecordOption::WithFreqs,
                )),
                (1, true) => Box::new(BooleanQuery::new(vec![
                    (
                        Occur::Should,
                        Box::new(TermQuery::new(
                            terms[0].clone(),
                            IndexRecordOption::WithFreqs,
                        )) as Box<dyn Query>,
                    ),
                    (
                        Occur::Should,
                        Box::new(FuzzyTermQuery::new_prefix(terms[0].clone(), 0, true)),
                    ),
                ])),
                (_, false) => Box::new(PhraseQuery::new(terms)),
                (_, true) => Box::new(PhrasePrefixQuery::new(terms)),
            };
            let boosted: Box<dyn Query> = if *boost == 1.0 {
                query
            } else {
                Box::new(BoostQuery::new(query, *boost))
            };
            (Occur::Should, boosted)
        })
        .collect();
    if per_field.len() == 1 {
        return per_field.remove(0).1;
    }
    Box::new(BooleanQuery::new(per_field))
}

/// The line that best shows the match: for `fm:` words alone, the
/// frontmatter line with the most of them; else the body line with the
/// most of the query's words (the first of those); else the first line of
/// text after the frontmatter, which plain words never show. Returns its
/// 1-based number, the trimmed (and, if long, cut) line, and where the
/// words are in it.
fn snippet(
    text: &str,
    words: &[(String, bool)],
    fm_words: &[(String, bool)],
) -> (usize, String, Vec<[usize; 2]>) {
    let doc = Document::parse(text);
    let body: Vec<(usize, &str)> = doc
        .body_lines()
        .into_iter()
        .map(|l| (l.number, doc.line_text(l.line)))
        .collect();
    let start = doc.body_start();
    let frontmatter: Vec<(usize, &str)> = text[..start]
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l))
        .collect();
    let (shown, found) = if words.is_empty() {
        (fm_words, best_line(&frontmatter, fm_words))
    } else {
        (words, best_line(&body, words))
    };
    let (number, line) = found
        .or_else(|| body.iter().find(|(_, l)| !l.trim().is_empty()).copied())
        .unwrap_or((1, ""));
    let (snippet, ranges) = cut(line, shown);
    (number, snippet, ranges)
}

/// The line with the most of `words`, the first of those.
fn best_line<'a>(lines: &[(usize, &'a str)], words: &[(String, bool)]) -> Option<(usize, &'a str)> {
    let mut best: Option<(usize, usize, &'a str)> = None;
    for (number, line) in lines {
        let found = distinct_matches(line, words);
        if found > 0 && best.is_none_or(|(n, _, _)| found > n) {
            best = Some((found, *number, line));
        }
    }
    best.map(|(_, number, line)| (number, line))
}

/// The words of `line`: (char start, char end, lowercased).
fn line_words(line: &str) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut word = String::new();
    let chars: Vec<char> = line.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if c.is_alphanumeric() {
            if start.is_none() {
                start = Some(i);
                word.clear();
            }
            word.extend(c.to_lowercase());
        } else if let Some(s) = start.take() {
            out.push((s, i, word.clone()));
        }
    }
    if let Some(s) = start {
        out.push((s, chars.len(), word));
    }
    out
}

fn matches(word: &str, words: &[(String, bool)]) -> Option<usize> {
    words
        .iter()
        .position(|(w, prefix)| word == w || (*prefix && word.starts_with(w.as_str())))
}

/// How many of `words` are on `line`.
fn distinct_matches(line: &str, words: &[(String, bool)]) -> usize {
    let mut seen = vec![false; words.len()];
    for (_, _, word) in line_words(line) {
        if let Some(i) = matches(&word, words) {
            seen[i] = true;
        }
    }
    seen.into_iter().filter(|s| *s).count()
}

/// `line` trimmed, cut to [`SNIPPET_CHARS`] around its first match if
/// longer, with the char ranges of `words` in what is left.
pub(crate) fn cut(line: &str, words: &[(String, bool)]) -> (String, Vec<[usize; 2]>) {
    let chars: Vec<char> = line.chars().collect();
    let lead = chars.iter().take_while(|c| c.is_whitespace()).count();
    let tail = chars.iter().rev().take_while(|c| c.is_whitespace()).count();
    let end = chars.len().saturating_sub(tail).max(lead);
    let found: Vec<[usize; 2]> = line_words(line)
        .into_iter()
        .filter(|(_, _, w)| matches(w, words).is_some())
        .map(|(s, e, _)| [s, e])
        .collect();
    let (from, to) = if end - lead <= SNIPPET_CHARS {
        (lead, end)
    } else {
        let first = found.first().map_or(lead, |[s, _]| *s);
        let from = first.saturating_sub(SNIPPET_LEAD).max(lead);
        let from = from.min(end - SNIPPET_CHARS);
        (from, from + SNIPPET_CHARS)
    };
    let before = if from > lead { "…" } else { "" };
    let after = if to < end { "…" } else { "" };
    let shift = before.chars().count();
    let text: String = before
        .chars()
        .chain(chars[from..to].iter().copied())
        .chain(after.chars())
        .collect();
    let ranges = found
        .into_iter()
        .filter(|[s, e]| *s >= from && *e <= to)
        .map(|[s, e]| [s - from + shift, e - from + shift])
        .collect();
    (text, ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_splits_into_words_phrases_exclusions_and_fields() {
        let parts = parse(r#"cat "a b" -dog Title:x path:"p q" las"#);
        let shown: Vec<(&str, bool, Option<Scope>, bool)> = parts
            .iter()
            .map(|p| (p.text.as_str(), p.exclude, p.field, p.prefix))
            .collect();
        assert_eq!(
            shown,
            [
                ("cat", false, None, false),
                ("a b", false, None, false),
                ("dog", true, None, false),
                ("x", false, Some(Scope::Title), false),
                ("p q", false, Some(Scope::Path), false),
                ("las", false, None, true),
            ]
        );
    }

    #[test]
    fn a_lone_minus_is_a_word() {
        let parts = parse("a - b");
        assert_eq!(parts[1].text, "-");
        assert!(!parts[1].exclude);
    }
}
