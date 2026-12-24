//! Pages through slate-core's public API: read, write and edit by path, in
//! Spaces that live in temp dirs.

mod support;

use std::path::PathBuf;

use slate_core::pages::{Author, PagePath};
use slate_core::spaces::{Spaces, SpacesConfig};
use support::{block, page_of};
use tempfile::TempDir;

/// Two Spaces in temp dirs: `notes` (the default) and `work`.
struct Env {
    root: TempDir,
}

impl Env {
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        let config_dir = root.path().join("config");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(
            config_dir.join("config.toml"),
            format!(
                "[[space]]\nname = \"notes\"\npath = \"{}\"\ndefault = true\n\n\
                 [[space]]\nname = \"work\"\npath = \"{}\"\n",
                root.path().join("notes").display(),
                root.path().join("work").display(),
            ),
        )
        .unwrap();
        std::fs::create_dir_all(root.path().join("notes")).unwrap();
        std::fs::create_dir_all(root.path().join("work")).unwrap();
        Self { root }
    }

    fn spaces(&self) -> Spaces {
        SpacesConfig::new(
            self.root.path().join("config"),
            self.root.path().join("home"),
        )
        .load()
        .unwrap()
    }

    fn file(&self, space: &str, path: &str) -> PathBuf {
        self.root.path().join(space).join(path)
    }

    fn contents(&self, space: &str, path: &str) -> String {
        std::fs::read_to_string(self.file(space, path)).unwrap()
    }

    fn put(&self, space: &str, path: &str, text: &str) {
        let file = self.file(space, path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
}

#[test]
fn reads_a_page_by_path_in_a_named_space_or_the_default() {
    let env = Env::new();
    let ticket = block("frontmatter-ticket", "Input");
    env.put("work", "plans/TICK-002.md", &ticket);
    env.put("notes", "scratch.md", "# Scratch\n");
    let spaces = env.spaces();

    let page = spaces
        .get(Some("work"))
        .unwrap()
        .read("plans/TICK-002.md")
        .unwrap();
    assert_eq!(page.text(), ticket);
    assert_eq!(page.name(), "plans/TICK-002");
    assert_eq!(page.frontmatter().get("id"), Some("TICK-002"));

    let page = spaces.get(None).unwrap().read("scratch.md").unwrap();
    assert_eq!(page.text(), "# Scratch\n");
}

#[test]
fn an_unknown_space_is_an_error_listing_the_spaces() {
    let env = Env::new();

    let err = env.spaces().get(Some("wrok")).unwrap_err();

    assert_eq!(
        err.to_string(),
        "no Space named `wrok`; the Spaces are: notes, work"
    );
}

#[test]
fn reading_a_missing_page_says_which_page_and_space() {
    let env = Env::new();

    let err = env.spaces().get(None).unwrap().read("nope.md").unwrap_err();

    assert_eq!(err.to_string(), "no Page `nope.md` in Space `notes`");
}

#[test]
fn a_page_is_named_by_its_path_without_md() {
    let path = PagePath::parse(&page_of("page-name")).unwrap();

    assert_eq!(
        path.name(),
        block("page-name", "Reads as")
            .trim_end()
            .strip_prefix("name: ")
            .unwrap()
    );
}

#[test]
fn paths_outside_the_space_or_not_md_are_rejected() {
    for (path, problem) in [
        ("../outside.md", "`..`"),
        ("plans/../../outside.md", "`..`"),
        ("/etc/notes.md", "start with `/`"),
        ("notes.txt", "end in `.md`"),
        ("plans", "end in `.md`"),
        ("", "end in `.md`"),
        (".git/config.md", "hidden"),
        ("plans/.draft.md", "hidden"),
        ("plans//x.md", "empty"),
        ("./x.md", "`.`"),
        ("plans\\x.md", "`\\`"),
    ] {
        let err = PagePath::parse(path).unwrap_err().to_string();
        assert!(
            err.contains(path) && err.contains(problem),
            "{path:?}: {err}"
        );
    }
}

#[test]
fn writes_a_new_page_creating_its_folders_and_says_who_wrote_it() {
    let env = Env::new();
    let spaces = env.spaces();
    let work = spaces.get(Some("work")).unwrap();

    let written = work
        .write(
            "plans/v1/plan.md",
            "# Plan\n",
            Author::Agent("claude-code".into()),
        )
        .unwrap();

    assert_eq!(env.contents("work", "plans/v1/plan.md"), "# Plan\n");
    assert_eq!(written.space(), "work");
    assert_eq!(written.path(), "plans/v1/plan.md");
    assert_eq!(written.by(), &Author::Agent("claude-code".into()));
    assert!(written.created());
}

#[test]
fn writing_an_existing_page_replaces_its_text() {
    let env = Env::new();
    env.put("notes", "idea.md", "old\n");
    let spaces = env.spaces();

    let written = spaces
        .get(None)
        .unwrap()
        .write("idea.md", "new\n", Author::User)
        .unwrap();

    assert_eq!(env.contents("notes", "idea.md"), "new\n");
    assert_eq!(written.by(), &Author::User);
    assert!(!written.created());
}

#[test]
fn writing_to_a_bad_path_writes_nothing() {
    let env = Env::new();
    let spaces = env.spaces();

    let err = spaces
        .get(None)
        .unwrap()
        .write("../escape.md", "x", Author::Slate)
        .unwrap_err();

    assert!(err.to_string().contains("`..`"), "{err}");
    assert!(!env.root.path().join("escape.md").exists());
}

#[test]
fn edit_replaces_text_found_exactly_once_and_leaves_the_rest_byte_identical() {
    let env = Env::new();
    let ticket = block("frontmatter-ticket", "Input");
    env.put("work", "TICK-002.md", &ticket);
    let spaces = env.spaces();

    let written = spaces
        .get(Some("work"))
        .unwrap()
        .edit(
            "TICK-002.md",
            "# TICK-002: Pages",
            "# TICK-002: Pages\n\nRead, write, edit.",
            Author::Agent("claude-code".into()),
        )
        .unwrap();

    assert_eq!(
        env.contents("work", "TICK-002.md"),
        ticket.replace(
            "# TICK-002: Pages",
            "# TICK-002: Pages\n\nRead, write, edit."
        )
    );
    assert!(env.contents("work", "TICK-002.md").starts_with(
        "---\ntype: ticket\nproject: slate\nplan: 2026-12-24-v1\nid: TICK-002\nspec: SPEC-001\n\
         blocked_by: [TICK-001]\nbranch: main\nstate: todo\ncreated: 2026-12-24\n---\n"
    ));
    assert_eq!(written.by(), &Author::Agent("claude-code".into()));
    assert!(!written.created());
}

#[test]
fn edit_fails_and_changes_nothing_when_the_old_text_is_not_found_exactly_once() {
    let env = Env::new();
    env.put("notes", "list.md", "- a\n- b\n- a\n");
    let spaces = env.spaces();
    let notes = spaces.get(None).unwrap();

    let missing = notes
        .edit("list.md", "- c", "- d", Author::User)
        .unwrap_err();
    let twice = notes
        .edit("list.md", "- a", "- d", Author::User)
        .unwrap_err();
    let empty = notes.edit("list.md", "", "- d", Author::User).unwrap_err();

    assert_eq!(
        missing.to_string(),
        "the text to replace isn't in `list.md` (Space `notes`); \
         it must match the Page exactly, including whitespace"
    );
    assert_eq!(
        twice.to_string(),
        "the text to replace is in `list.md` (Space `notes`) 2 times; \
         include more of the surrounding text so it matches once"
    );
    assert_eq!(
        empty.to_string(),
        "the text to replace is empty; give text that is in `list.md` exactly once"
    );
    assert_eq!(env.contents("notes", "list.md"), "- a\n- b\n- a\n");
}

#[test]
fn edit_of_a_missing_page_says_so() {
    let env = Env::new();
    let spaces = env.spaces();

    let err = spaces
        .get(None)
        .unwrap()
        .edit("nope.md", "a", "b", Author::User)
        .unwrap_err();

    assert_eq!(err.to_string(), "no Page `nope.md` in Space `notes`");
}

#[test]
fn edit_of_a_crlf_page_matches_lf_text_and_keeps_crlf() {
    let env = Env::new();
    env.put("notes", "win.md", "# Win\r\n\r\none\r\ntwo\r\n");
    let spaces = env.spaces();

    spaces
        .get(None)
        .unwrap()
        .edit("win.md", "one\ntwo", "one\nand a half\ntwo", Author::User)
        .unwrap();

    assert_eq!(
        env.contents("notes", "win.md"),
        "# Win\r\n\r\none\r\nand a half\r\ntwo\r\n"
    );
}

#[test]
fn overlapping_matches_count_as_more_than_once() {
    let env = Env::new();
    env.put("notes", "ha.md", "hahaha\n");
    let spaces = env.spaces();

    let err = spaces
        .get(None)
        .unwrap()
        .edit("ha.md", "haha", "ho", Author::User)
        .unwrap_err();

    assert!(err.to_string().contains("2 times"), "{err}");
}
