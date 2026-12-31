//! Reads the `#### Example: <id>` blocks of the format document
//! (`docs/space-format/`, every file in it), so tests use its examples
//! verbatim.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const FORMAT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/space-format");

/// Every file of the format document as (file name, text), sorted by name.
pub fn format_files() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = std::fs::read_dir(FORMAT_DIR)
        .unwrap_or_else(|e| panic!("{FORMAT_DIR}: {e}"))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "md"))
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&path).unwrap())
        })
        .collect();
    files.sort();
    files
}

/// The whole format document, its files one after another.
fn format_doc() -> &'static str {
    static DOC: OnceLock<String> = OnceLock::new();
    DOC.get_or_init(|| {
        format_files()
            .into_iter()
            .map(|(_, text)| text + "\n")
            .collect()
    })
}

/// One fenced block of an example, with the label on the line before it
/// (`Input:`, `Before:`, `After (set …):`), without the trailing colon.
pub struct Block {
    pub label: String,
    pub text: String,
}

/// Every example id in `text` (one format file), in order.
pub fn example_ids(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .filter_map(|l| l.strip_prefix("#### Example: "))
}

/// The fenced blocks of example `id`, in order. Panics if there is no such example.
pub fn example(id: &str) -> Vec<Block> {
    let heading = format!("#### Example: {id}");
    let section: Vec<&str> = format_doc()
        .lines()
        .skip_while(|l| *l != heading)
        .skip(1)
        .collect();
    assert!(
        !section.is_empty(),
        "no example `{id}` in docs/space-format/"
    );

    let mut blocks = Vec::new();
    let mut label = String::new();
    let mut i = 0;
    while i < section.len() {
        let line = section[i];
        if line.starts_with("```") {
            let fence: String = line.chars().take_while(|c| *c == '`').collect();
            let mut text = String::new();
            i += 1;
            while section[i] != fence {
                text.push_str(section[i]);
                text.push('\n');
                i += 1;
            }
            blocks.push(Block {
                label: label.trim_end_matches(':').to_string(),
                text,
            });
        } else if line.starts_with('#') && line.trim_start_matches('#').starts_with(' ') {
            break;
        } else if !line.trim().is_empty() {
            label = line.to_string();
        }
        i += 1;
    }
    blocks
}

/// The block whose label starts with `label` (`After` matches `After (set …)`).
pub fn block(id: &str, label: &str) -> String {
    example(id)
        .into_iter()
        .find(|b| b.label.starts_with(label))
        .unwrap_or_else(|| panic!("example `{id}` has no `{label}:` block"))
        .text
}

/// The `frontmatter:` mapping of a `Reads as:` block, as (key, raw value) pairs.
pub fn reads_as_frontmatter(id: &str) -> Vec<(String, String)> {
    let yaml = block(id, "Reads as");
    let mut lines = yaml.lines();
    let first = lines.next().unwrap();
    if first == "frontmatter: {}" {
        return Vec::new();
    }
    assert_eq!(first, "frontmatter:", "example `{id}`");
    lines
        .map(|l| {
            let (key, value) = l.trim_start().split_once(": ").unwrap();
            (key.to_string(), value.to_string())
        })
        .collect()
}

/// The `Page:` path of an example, without the backticks.
pub fn page_of(id: &str) -> String {
    let heading = format!("#### Example: {id}");
    format_doc()
        .lines()
        .skip_while(|l| *l != heading)
        .skip(1)
        .take_while(|l| !l.starts_with('#'))
        .find_map(|l| l.strip_prefix("Page: `")?.split('`').next())
        .unwrap_or_else(|| panic!("example `{id}` has no `Page:` line"))
        .to_string()
}

/// Spaces in a temp dir, each in its own folder `<root>/<name>`, with the
/// Spaces config in `<root>/config` and the home in `<root>/home`. The first
/// Space is the default; `put`, `contents` and `dir` work in it.
pub struct TempSpace {
    root: tempfile::TempDir,
    names: Vec<String>,
}

impl TempSpace {
    /// One Space, `notes`.
    pub fn new() -> Self {
        Self::with(&["notes"])
    }

    /// The Spaces `names`, in config order, each with an existing folder.
    pub fn with(names: &[&str]) -> Self {
        let env = Self::empty();
        let config_dir = env.config_dir();
        std::fs::create_dir_all(&config_dir).unwrap();
        // A Windows path has backslashes in it; TOML basic strings need
        // each one escaped, or `\U` reads as a unicode escape.
        let path_of = |name: &str| env.dir_of(name).display().to_string().replace('\\', "\\\\");
        let toml: String = names
            .iter()
            .map(|name| {
                format!(
                    "[[space]]\nname = \"{name}\"\npath = \"{}\"\n\n",
                    path_of(name)
                )
            })
            .collect();
        std::fs::write(config_dir.join("config.toml"), toml).unwrap();
        for name in names {
            std::fs::create_dir_all(env.dir_of(name)).unwrap();
        }
        Self {
            names: names.iter().map(|n| n.to_string()).collect(),
            ..env
        }
    }

    /// No Spaces and no config file yet: for tests of the Spaces config.
    pub fn empty() -> Self {
        Self {
            root: tempfile::TempDir::new().unwrap(),
            names: Vec::new(),
        }
    }

    pub fn spaces(&self) -> slate_core::spaces::Spaces {
        self.config().load().unwrap()
    }

    pub fn config(&self) -> slate_core::spaces::SpacesConfig {
        slate_core::spaces::SpacesConfig::new(self.config_dir(), self.home())
    }

    pub fn config_dir(&self) -> std::path::PathBuf {
        self.root.path().join("config")
    }

    pub fn home(&self) -> std::path::PathBuf {
        self.root.path().join("home")
    }

    /// The temp dir holding everything.
    pub fn root(&self) -> &std::path::Path {
        self.root.path()
    }

    /// Writes a file in the first Space, creating its folders.
    pub fn put(&self, path: &str, text: &str) {
        self.put_in(&self.names[0], path, text);
    }

    pub fn put_in(&self, space: &str, path: &str, text: &str) {
        let file = self.dir_of(space).join(path);
        let parent = file.parent().unwrap();
        let fresh = !parent.exists();
        std::fs::create_dir_all(parent).unwrap();
        if fresh {
            // Linux inotify attaches its watch for a new folder when the
            // create event is handled; a file written in the same tick is
            // missed (macOS FSEvents watches the whole tree, so it never
            // raced there). Give the watcher a beat to attach.
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        std::fs::write(file, text).unwrap();
    }

    /// A file's text in the first Space.
    pub fn contents(&self, path: &str) -> String {
        self.contents_in(&self.names[0], path)
    }

    pub fn contents_in(&self, space: &str, path: &str) -> String {
        std::fs::read_to_string(self.dir_of(space).join(path)).unwrap()
    }

    /// The first Space's folder.
    pub fn dir(&self) -> std::path::PathBuf {
        self.dir_of(&self.names[0])
    }

    pub fn dir_of(&self, space: &str) -> std::path::PathBuf {
        self.root.path().join(space)
    }
}

/// The platform's cache root under `home`, as slate-core's
/// `Dirs::under_home` gives it: macOS's `Library/Caches/slate`, XDG's
/// `~/.cache/slate` elsewhere, and on Windows `AppData/Local/slate`.
pub fn cache_root(home: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    let path = home.join("Library/Caches/slate");
    #[cfg(windows)]
    let path = home.join("AppData/Local/slate");
    #[cfg(not(any(target_os = "macos", windows)))]
    let path = home.join(".cache/slate");
    path
}

/// The platform's data root under `home`, as `Dirs::under_home` gives it:
/// macOS's `Library/Application Support/slate`, `~/.local/share/slate`
/// elsewhere, and on Windows `AppData/Roaming/slate`.
pub fn data_root(home: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    let path = home.join("Library/Application Support/slate");
    #[cfg(windows)]
    let path = home.join("AppData/Roaming/slate");
    #[cfg(not(any(target_os = "macos", windows)))]
    let path = home.join(".local/share/slate");
    path
}
