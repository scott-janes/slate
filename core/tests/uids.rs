//! Page UIDs and Page addresses (path, UID or `slate://` link) through
//! slate-core's public API, in Spaces that live in temp dirs. Randomness is
//! injected so the UIDs are the format doc's.

mod support;

use slate_core::links::{RandomUids, UidSource};
use slate_core::pages::Author;
use slate_core::spaces::{Spaces, SpacesConfig};
use support::block;
use tempfile::TempDir;

/// Hands out the given UIDs in order.
struct Seq(Vec<&'static str>);

impl UidSource for Seq {
    fn next_uid(&mut self) -> String {
        assert!(!self.0.is_empty(), "asked for more UIDs than the test gave");
        self.0.remove(0).to_string()
    }
}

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
                "[[space]]\nname = \"notes\"\npath = \"{}\"\n\n\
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

    fn put(&self, space: &str, path: &str, text: &str) {
        let file = self.root.path().join(space).join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn contents(&self, space: &str, path: &str) -> String {
        std::fs::read_to_string(self.root.path().join(space).join(path)).unwrap()
    }

    fn rename(&self, space: &str, from: &str, to: &str) {
        let dir = self.root.path().join(space);
        std::fs::create_dir_all(dir.join(to).parent().unwrap()).unwrap();
        std::fs::rename(dir.join(from), dir.join(to)).unwrap();
    }
}

#[test]
fn ensuring_a_uid_adds_it_as_the_last_frontmatter_key() {
    let env = Env::new();
    env.put(
        "notes",
        "spec.md",
        &block("uid-added-to-frontmatter", "Before"),
    );
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let ensured = notes
        .ensure_uid("spec.md", &mut Seq(vec!["k3f9x2qa"]), Author::Slate)
        .unwrap();

    assert_eq!(ensured.uid, "k3f9x2qa");
    assert_eq!(ensured.link.to_string(), "slate://notes/page/k3f9x2qa");
    assert!(ensured.added);
    assert_eq!(
        env.contents("notes", "spec.md"),
        block("uid-added-to-frontmatter", "After")
    );
}

#[test]
fn ensuring_a_uid_on_a_page_without_frontmatter_adds_a_block() {
    let env = Env::new();
    env.put(
        "notes",
        "scratch.md",
        &block("uid-added-without-frontmatter", "Before"),
    );
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    notes
        .ensure_uid("scratch.md", &mut Seq(vec!["7m2p0zcd"]), Author::Slate)
        .unwrap();

    assert_eq!(
        env.contents("notes", "scratch.md"),
        block("uid-added-without-frontmatter", "After")
    );
}

#[test]
fn a_uid_once_set_never_changes() {
    let env = Env::new();
    let after = block("uid-added-to-frontmatter", "After");
    env.put("notes", "spec.md", &after);
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let ensured = notes
        .ensure_uid("spec.md", &mut Seq(vec![]), Author::Slate)
        .unwrap();

    assert_eq!(ensured.uid, "k3f9x2qa");
    assert!(!ensured.added);
    assert_eq!(env.contents("notes", "spec.md"), after);
}

#[test]
fn a_new_uid_is_unique_within_the_space() {
    let env = Env::new();
    env.put("notes", "taken.md", "---\nuid: k3f9x2qa\n---\n");
    env.put("notes", "scratch.md", "# Scratch\n");
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let ensured = notes
        .ensure_uid(
            "scratch.md",
            &mut Seq(vec!["k3f9x2qa", "7m2p0zcd"]),
            Author::Slate,
        )
        .unwrap();

    assert_eq!(ensured.uid, "7m2p0zcd");
}

#[test]
fn random_uids_are_8_characters_from_0_9_a_z() {
    let mut uids = RandomUids;
    let a = uids.next_uid();
    let b = uids.next_uid();
    for uid in [&a, &b] {
        assert_eq!(uid.len(), 8, "{uid}");
        assert!(
            uid.chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()),
            "{uid}"
        );
    }
    assert_ne!(a, b);
}

#[test]
fn a_page_reads_by_path_uid_or_link_and_the_link_survives_a_rename() {
    let env = Env::new();
    env.put(
        "notes",
        "Inbox/auth flow.md",
        "---\nuid: k3f9x2qa\n---\n# Auth\n",
    );
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    for address in [
        "Inbox/auth flow.md",
        "k3f9x2qa",
        "slate://notes/page/k3f9x2qa",
        "slate://page/k3f9x2qa",
        "slate://notes/open/Inbox/auth%20flow",
    ] {
        assert_eq!(
            notes.read(address).unwrap().path(),
            "Inbox/auth flow.md",
            "{address}"
        );
    }

    env.rename("notes", "Inbox/auth flow.md", "projects/aeris/auth.md");
    assert_eq!(
        notes.read("slate://notes/page/k3f9x2qa").unwrap().path(),
        "projects/aeris/auth.md"
    );
}

#[test]
fn a_link_to_another_space_is_not_read_from_this_one() {
    let env = Env::new();
    env.put("work", "a.md", "---\nuid: k3f9x2qa\n---\n");
    let spaces = env.spaces();

    let error = spaces
        .get(Some("notes"))
        .unwrap()
        .read("slate://work/page/k3f9x2qa")
        .unwrap_err()
        .to_string();

    assert!(
        error.contains("`work`") && error.contains("`notes`"),
        "{error}"
    );
}

#[test]
fn locating_a_link_picks_its_space() {
    let env = Env::new();
    env.put("work", "plans/a.md", "---\nuid: k3f9x2qa\n---\n");
    let spaces = env.spaces();

    for (address, space) in [
        ("slate://work/page/k3f9x2qa", None),
        ("slate://page/k3f9x2qa", None),
        ("k3f9x2qa", None),
        ("k3f9x2qa", Some("work")),
        ("slate://work/open/plans/a", None),
        ("plans/a.md", Some("work")),
    ] {
        let (found, path) = spaces.locate(address, space).unwrap();
        assert_eq!(
            (found.name(), path.as_str()),
            ("work", "plans/a.md"),
            "{address}"
        );
    }
    let (found, path) = spaces.locate("plans/a.md", None).unwrap();
    assert_eq!((found.name(), path.as_str()), ("notes", "plans/a.md"));
}

#[test]
fn locating_errors_name_the_problem() {
    let env = Env::new();
    env.put("notes", "a.md", "---\nuid: dupe0001\n---\n");
    env.put("notes", "b.md", "---\nuid: dupe0001\n---\n");
    env.put("notes", "c.md", "---\nuid: both0001\n---\n");
    env.put("work", "d.md", "---\nuid: both0001\n---\n");
    let spaces = env.spaces();
    let error =
        |address: &str, space: Option<&str>| spaces.locate(address, space).unwrap_err().to_string();

    let e = error("slate://notes/page/dupe0001", None);
    assert!(e.contains("`a.md`") && e.contains("`b.md`"), "{e}");

    let e = error("slate://page/both0001", None);
    assert!(e.contains("`c.md`") && e.contains("`d.md`"), "{e}");

    let e = error("slate://page/nope0001", None);
    assert!(
        e.contains("nope0001") && e.contains("notes") && e.contains("work"),
        "{e}"
    );

    let e = error("slate://work/page/both0001", Some("notes"));
    assert!(e.contains("`work`") && e.contains("`notes`"), "{e}");

    let e = error("slate://elsewhere/page/both0001", None);
    assert!(e.contains("elsewhere") && e.contains("notes, work"), "{e}");

    let e = error("slate://notes/nope", None);
    assert!(e.contains("slate://<space>/page/<uid>"), "{e}");
}
