//! Images beside a Page (`docs/space-format/templates.md`, "Images"): saving a pasted
//! or dropped image as `assets/<page-slug>-<n>.<ext>` in the Page's folder
//! (never replacing a file), the images a Page links to (what MCP `read`
//! lists), and reading one of them for the preview. Every file stays inside
//! the Space, symlinks followed.

use std::io::Write;
use std::path::PathBuf;

use crate::pages::PageError;
use crate::spaces::Space;
use crate::wiki;

/// The image kinds slate saves and shows, by extension, with their MIME type.
pub const IMAGE_KINDS: [(&str, &str); 5] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
];

/// Images bigger than this aren't read for the preview.
pub const MAX_IMAGE_BYTES: u64 = 25 * 1024 * 1024;

/// An image saved beside a Page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedImage {
    /// Space-relative, e.g. `notes/assets/cache-layer-1.png`.
    pub path: String,
    /// Relative to the Page's folder, as the Page links it: `assets/cache-layer-1.png`.
    pub link: String,
    /// The absolute file.
    pub file: PathBuf,
}

impl SavedImage {
    /// The markdown that shows it: `![](assets/cache-layer-1.png)`.
    pub fn markdown(&self) -> String {
        format!("![]({})", self.link)
    }
}

/// One image a Page links to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageImage {
    /// Space-relative.
    pub path: String,
    /// The absolute file.
    pub file: PathBuf,
}

/// An image file read for the preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error("slate saves png, jpg, jpeg, gif and webp images, not `{ext}`")]
    Kind { ext: String },
    #[error("`{link}` isn't an image file inside Space `{space}`")]
    NotLocal { space: String, link: String },
    #[error("`{path}` is {size} bytes; slate shows images up to 25 MB")]
    TooBig { path: String, size: u64 },
    #[error("can't save or read `{path}` in Space `{space}`: {source}")]
    Files {
        space: String,
        path: String,
        source: std::io::Error,
    },
    #[error(transparent)]
    Page(#[from] PageError),
}

/// The MIME type of extension `ext` (any case), if slate takes that kind.
fn mime_of(ext: &str) -> Option<&'static str> {
    let ext = ext.to_ascii_lowercase();
    IMAGE_KINDS
        .iter()
        .find(|(e, _)| *e == ext)
        .map(|(_, mime)| *mime)
}

/// Whether the file at `path` (Space-relative) is an image in an `assets/`
/// folder, where [`Space::save_image`] puts them.
pub(crate) fn is_asset(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or_default();
    parts.next() == Some("assets")
        && name
            .rsplit_once('.')
            .is_some_and(|(_, ext)| mime_of(ext).is_some())
}

/// A Page file name's slug for its images: without `.md`, lowercased, each
/// run of other than ASCII letters and digits one `-`, none at the ends;
/// `page` if nothing is left.
pub fn image_slug(file_name: &str) -> String {
    let stem = file_name.strip_suffix(".md").unwrap_or(file_name);
    let mut slug = String::new();
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "page".to_string()
    } else {
        slug.to_string()
    }
}

/// The folder of the Page at Space-relative `page`, with a trailing `/`
/// (empty at the Space root).
fn folder_of(page: &str) -> &str {
    page.rfind('/').map_or("", |i| &page[..=i])
}

/// The target of a markdown image link, from just after its `](`: the text
/// in `<…>`, else up to whitespace or `)`. `None` if it isn't closed.
fn target(after: &str) -> Option<&str> {
    let after = after.trim_start();
    if let Some(rest) = after.strip_prefix('<') {
        let end = rest.find('>')?;
        rest[end..].contains(')').then(|| &rest[..end])
    } else {
        let end = after.find(')')?;
        Some(after[..end].split_whitespace().next().unwrap_or(""))
    }
}

/// The image targets on one line (outside code), in order.
fn image_targets(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find("![") {
        let after = &rest[start + 2..];
        let Some(close) = after.find("](") else { break };
        let from = &after[close + 2..];
        match target(from) {
            Some(t) => {
                out.push(t);
                rest = &from[from.find(t).map_or(0, |i| i + t.len())..];
            }
            None => rest = from,
        }
    }
    out
}

/// `link` (as a Page at `page` writes it) as a Space-relative path, if it
/// is a relative path that stays in the Space.
fn local_path(page: &str, link: &str) -> Option<String> {
    let scheme = link
        .find(':')
        .is_some_and(|colon| !link[..colon].contains('/'));
    if link.is_empty() || link.starts_with('/') || link.starts_with('#') || scheme {
        return None;
    }
    let link = link.split(['#', '?']).next().unwrap_or("");
    let decoded = wiki::percent_decode(link)?;
    let path = wiki::resolve(page, &decoded)?;
    (!path.is_empty()).then_some(path)
}

impl Space {
    /// Saves `bytes`, an image of kind `ext` (`png`, `jpg`, `jpeg`, `gif`,
    /// `webp`, any case), as `assets/<page-slug>-<n>.<ext>` in the folder of
    /// the Page at `page` (any address), `<n>` the lowest number no
    /// `<page-slug>-<n>.*` file there has. An existing file is never replaced.
    pub fn save_image(
        &self,
        page: &str,
        ext: &str,
        bytes: &[u8],
    ) -> Result<SavedImage, AssetError> {
        let ext = ext.to_ascii_lowercase();
        if mime_of(&ext).is_none() {
            return Err(AssetError::Kind { ext });
        }
        let page = self.read(page)?;
        let page_path = page.path();
        let file_name = page_path.rsplit('/').next().unwrap_or(page_path);
        let slug = image_slug(file_name);
        let folder = folder_of(page_path);
        let files = |path: &str, source| AssetError::Files {
            space: self.name().to_string(),
            path: path.to_string(),
            source,
        };
        let dir = self.inside(&format!("{folder}assets"))?;
        let made =
            crate::durable::Folder::make(&dir).map_err(|e| files(&format!("{folder}assets"), e))?;
        // Checked again now the folder is there: it must not lead out.
        self.inside(&format!("{folder}assets/x"))?;
        let taken: Vec<String> = std::fs::read_dir(&dir)
            .map_err(|e| files(&format!("{folder}assets"), e))?
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .collect();
        for n in 1.. {
            let stem = format!("{slug}-{n}.");
            if taken.iter().any(|name| name.starts_with(&stem)) {
                continue;
            }
            let link = format!("assets/{slug}-{n}.{ext}");
            let path = format!("{folder}{link}");
            let file = dir.join(format!("{slug}-{n}.{ext}"));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&file)
            {
                Ok(mut out) => {
                    out.write_all(bytes)
                        .and_then(|()| crate::durable::sync_file(&out))
                        .map_err(|e| files(&path, e))?;
                    made.sync();
                    return Ok(SavedImage { path, link, file });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(files(&path, e)),
            }
        }
        unreachable!("some number is free")
    }

    /// The images the Page at `page` shows: its `![…](…)` links outside
    /// code to files inside the Space, in order, each once.
    pub fn page_images(&self, page: &str) -> Result<Vec<PageImage>, AssetError> {
        let page = self.read(page)?;
        let mut out: Vec<PageImage> = Vec::new();
        for (_, line) in wiki::outside_code(page.text()) {
            for link in image_targets(&line) {
                let Some(path) = local_path(page.path(), link) else {
                    continue;
                };
                if out.iter().any(|i| i.path == path) {
                    continue;
                }
                if let Ok(file) = self.existing_file(&path) {
                    out.push(PageImage { path, file });
                }
            }
        }
        Ok(out)
    }

    /// Reads the image `link` (as the Page at `page` writes it) for the
    /// preview: a png, jpg, jpeg, gif or webp file inside the Space.
    pub fn read_image(&self, page: &str, link: &str) -> Result<Image, AssetError> {
        let page = self.read(page)?;
        let not_local = || AssetError::NotLocal {
            space: self.name().to_string(),
            link: link.to_string(),
        };
        let path = local_path(page.path(), link).ok_or_else(not_local)?;
        let ext = path.rsplit_once('.').map_or("", |(_, e)| e);
        let mime = mime_of(ext).ok_or_else(|| AssetError::Kind {
            ext: ext.to_string(),
        })?;
        let file = self.existing_file(&path).map_err(|_| not_local())?;
        let files = |source| AssetError::Files {
            space: self.name().to_string(),
            path: path.clone(),
            source,
        };
        let size = std::fs::metadata(&file).map_err(files)?.len();
        if size > MAX_IMAGE_BYTES {
            return Err(AssetError::TooBig { path, size });
        }
        let bytes = std::fs::read(&file).map_err(files)?;
        Ok(Image { mime, bytes })
    }

    /// The file at Space-relative `path` if it is there, is a file, and
    /// (symlinks followed) is inside the Space.
    fn existing_file(&self, path: &str) -> Result<PathBuf, PageError> {
        let file = self.inside(path)?;
        if file.is_file() {
            Ok(file)
        } else {
            Err(PageError::NotFound {
                space: self.name().to_string(),
                page: path.to_string(),
            })
        }
    }
}
