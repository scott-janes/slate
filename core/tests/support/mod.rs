//! Reads the `#### Example: <id>` blocks of `docs/space-format.md`, so tests
//! use the format document's examples verbatim.

#![allow(dead_code)]

const FORMAT_DOC: &str = include_str!("../../../docs/space-format.md");

/// One fenced block of an example, with the label on the line before it
/// (`Input:`, `Before:`, `After (set …):`), without the trailing colon.
pub struct Block {
    pub label: String,
    pub text: String,
}

/// The fenced blocks of example `id`, in order. Panics if there is no such example.
pub fn example(id: &str) -> Vec<Block> {
    let heading = format!("#### Example: {id}");
    let section: Vec<&str> = FORMAT_DOC
        .lines()
        .skip_while(|l| *l != heading)
        .skip(1)
        .collect();
    assert!(
        !section.is_empty(),
        "no example `{id}` in docs/space-format.md"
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
        } else if line.starts_with("#### ") || line.starts_with("## ") || line.starts_with("### ") {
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
    FORMAT_DOC
        .lines()
        .skip_while(|l| *l != heading)
        .skip(1)
        .take_while(|l| !l.starts_with('#'))
        .find_map(|l| l.strip_prefix("Page: `")?.split('`').next())
        .unwrap_or_else(|| panic!("example `{id}` has no `Page:` line"))
        .to_string()
}

/// One Space, `notes`, in a temp dir, with its config.
pub struct TempSpace {
    root: tempfile::TempDir,
}

impl TempSpace {
    pub fn new() -> Self {
        let root = tempfile::TempDir::new().unwrap();
        let config_dir = root.path().join("config");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(
            config_dir.join("config.toml"),
            format!(
                "[[space]]\nname = \"notes\"\npath = \"{}\"\n",
                root.path().join("notes").display()
            ),
        )
        .unwrap();
        std::fs::create_dir_all(root.path().join("notes")).unwrap();
        Self { root }
    }

    pub fn spaces(&self) -> slate_core::spaces::Spaces {
        slate_core::spaces::SpacesConfig::new(
            self.root.path().join("config"),
            self.root.path().join("home"),
        )
        .load()
        .unwrap()
    }

    pub fn put(&self, path: &str, text: &str) {
        let file = self.root.path().join("notes").join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    pub fn contents(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.path().join("notes").join(path)).unwrap()
    }

    /// The Space folder.
    pub fn dir(&self) -> std::path::PathBuf {
        self.root.path().join("notes")
    }
}
