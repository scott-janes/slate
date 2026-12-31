//! Page UIDs and Page addresses (path, UID or `slate://` link) through
//! slate-core's public API, in Spaces that live in temp dirs. Randomness is
//! injected so the UIDs are the format doc's.

mod support;

use slate_core::links::{RandomUids, UidSource};
use slate_core::pages::Author;
use support::{TempSpace, block};

/// Hands out the given UIDs in order.
struct Seq(Vec<&'static str>);

impl UidSource for Seq {
    fn next_uid(&mut self) -> String {
        assert!(!self.0.is_empty(), "asked for more UIDs than the test gave");
        self.0.remove(0).to_string()
    }
}

/// Two Spaces in temp dirs: `notes` (the default) and `work`.
fn env() -> TempSpace {
    TempSpace::with(&["notes", "work"])
}

fn rename(env: &TempSpace, space: &str, from: &str, to: &str) {
    let dir = env.dir_of(space);
    std::fs::create_dir_all(dir.join(to).parent().unwrap()).unwrap();
    std::fs::rename(dir.join(from), dir.join(to)).unwrap();
}

#[test]
fn ensuring_a_uid_adds_it_as_the_last_frontmatter_key() {
    let env = env();
    env.put_in(
        "notes",
        "spec.md",
        &block("uid-added-to-frontmatter", "Before"),
    );
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let ensured = notes
        .ensure_uid(
            "spec.md",
            &mut Seq(vec!["k3f9x2qa"]),
            Author::Agent("claude-code".into()),
        )
        .unwrap();
    assert_eq!(
        ensured.written.as_ref().unwrap().by(),
        &Author::Agent("claude-code".into())
    );

    assert_eq!(ensured.uid, "k3f9x2qa");
    assert_eq!(ensured.link.to_string(), "slate://notes/page/k3f9x2qa");
    assert!(ensured.added);
    assert_eq!(
        env.contents_in("notes", "spec.md"),
        block("uid-added-to-frontmatter", "After")
    );
}

#[test]
fn ensuring_a_uid_on_a_page_without_frontmatter_adds_a_block() {
    let env = env();
    env.put_in(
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
        env.contents_in("notes", "scratch.md"),
        block("uid-added-without-frontmatter", "After")
    );
}

#[test]
fn a_uid_once_set_never_changes() {
    let env = env();
    let after = block("uid-added-to-frontmatter", "After");
    env.put_in("notes", "spec.md", &after);
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let ensured = notes
        .ensure_uid("spec.md", &mut Seq(vec![]), Author::Slate)
        .unwrap();

    assert_eq!(ensured.uid, "k3f9x2qa");
    assert!(!ensured.added);
    assert_eq!(env.contents_in("notes", "spec.md"), after);
}

#[test]
fn a_new_uid_is_unique_within_the_space() {
    let env = env();
    env.put_in("notes", "taken.md", "---\nuid: k3f9x2qa\n---\n");
    env.put_in("notes", "scratch.md", "# Scratch\n");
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
    let env = env();
    env.put_in(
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

    rename(
        &env,
        "notes",
        "Inbox/auth flow.md",
        "projects/aeris/auth.md",
    );
    assert_eq!(
        notes.read("slate://notes/page/k3f9x2qa").unwrap().path(),
        "projects/aeris/auth.md"
    );
}

#[test]
fn a_link_to_another_space_is_not_read_from_this_one() {
    let env = env();
    env.put_in("work", "a.md", "---\nuid: k3f9x2qa\n---\n");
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
    let env = env();
    env.put_in("work", "plans/a.md", "---\nuid: k3f9x2qa\n---\n");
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
    let env = env();
    env.put_in("notes", "a.md", "---\nuid: dupe0001\n---\n");
    env.put_in("notes", "b.md", "---\nuid: dupe0001\n---\n");
    env.put_in("notes", "c.md", "---\nuid: both0001\n---\n");
    env.put_in("work", "d.md", "---\nuid: both0001\n---\n");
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

#[cfg(unix)]
#[test]
fn a_dangling_symlink_does_not_break_uid_lookup() {
    let env = env();
    env.put_in("notes", "spec.md", "---\nuid: k3f9x2qa\n---\n# Spec\n");
    std::os::unix::fs::symlink(
        env.root().join("nowhere.md"),
        env.dir_of("notes").join("broken.md"),
    )
    .unwrap();
    let spaces = env.spaces();

    let (space, path) = spaces.locate("k3f9x2qa", None).unwrap();

    assert_eq!((space.name(), path.as_str()), ("notes", "spec.md"));
}

#[test]
fn writing_a_page_keeps_its_uid_when_the_new_text_leaves_it_out() {
    let env = env();
    env.put_in(
        "notes",
        "spec.md",
        &block("uid-added-to-frontmatter", "After"),
    );
    env.put_in(
        "notes",
        "scratch.md",
        &block("uid-added-without-frontmatter", "After"),
    );
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    notes
        .write("spec.md", "---\ntype: spec\n---\n# New\n", Author::User)
        .unwrap();
    notes
        .write("scratch.md", "# Just text\n", Author::User)
        .unwrap();

    assert_eq!(
        env.contents_in("notes", "spec.md"),
        "---\ntype: spec\nuid: k3f9x2qa\n---\n# New\n"
    );
    assert_eq!(
        env.contents_in("notes", "scratch.md"),
        "---\nuid: 7m2p0zcd\n---\n# Just text\n"
    );
}

#[test]
fn writing_a_page_with_its_own_uid_is_fine_and_another_uid_is_refused() {
    let env = env();
    let before = block("uid-added-to-frontmatter", "After");
    env.put_in("notes", "spec.md", &before);
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let err = notes
        .write("spec.md", "---\nuid: zzzzzzzz\n---\n# New\n", Author::User)
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "`spec.md` has uid `k3f9x2qa`, and a Page UID never changes; \
         write it with `uid: k3f9x2qa`, or leave `uid:` out and slate keeps it"
    );
    assert_eq!(env.contents_in("notes", "spec.md"), before);

    notes
        .write("spec.md", "---\nuid: k3f9x2qa\n---\n# New\n", Author::User)
        .unwrap();
    assert_eq!(
        env.contents_in("notes", "spec.md"),
        "---\nuid: k3f9x2qa\n---\n# New\n"
    );
}

#[test]
fn an_edit_that_changes_or_removes_the_uid_is_refused() {
    let env = env();
    let before = block("uid-added-to-frontmatter", "After");
    env.put_in("notes", "spec.md", &before);
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let changed = notes
        .edit("spec.md", "uid: k3f9x2qa", "uid: zzzzzzzz", Author::User)
        .unwrap_err();
    let removed = notes
        .edit("spec.md", "uid: k3f9x2qa\n", "", Author::User)
        .unwrap_err();

    for err in [changed, removed] {
        assert_eq!(
            err.to_string(),
            "this edit changes the `uid: k3f9x2qa` of `spec.md`, and a Page UID \
             never changes; leave that line as it is"
        );
    }
    assert_eq!(env.contents_in("notes", "spec.md"), before);

    notes
        .edit(
            "spec.md",
            "# SPEC-001 — Auth flow",
            "# SPEC-001 — Login",
            Author::User,
        )
        .unwrap();
    assert!(
        env.contents_in("notes", "spec.md")
            .contains("uid: k3f9x2qa\n")
    );
}

#[test]
fn a_page_path_without_md_names_the_page_as_a_link_would() {
    let env = env();
    env.put_in("notes", "plans/v1/plan.md", "# Plan\n");
    env.put_in("work", "inbox/auth flow.md", "# Auth\n");
    let spaces = env.spaces();

    for (address, space, want) in [
        ("plans/v1/plan", None, ("notes", "plans/v1/plan.md")),
        ("plans/v1/plan.md", None, ("notes", "plans/v1/plan.md")),
        (
            "inbox/auth flow",
            Some("work"),
            ("work", "inbox/auth flow.md"),
        ),
    ] {
        let (found, path) = spaces.locate(address, space).unwrap();
        assert_eq!((found.name(), path.as_str()), want, "{address}");
    }
    let notes = spaces.get(Some("notes")).unwrap();
    assert_eq!(notes.read("plans/v1/plan").unwrap().text(), "# Plan\n");
    notes.write("notes/idea", "# Idea\n", Author::User).unwrap();
    assert_eq!(env.contents_in("notes", "notes/idea.md"), "# Idea\n");
}

#[test]
fn a_uid_shaped_name_without_md_is_a_page_when_no_page_has_that_uid() {
    let env = env();
    env.put_in("notes", "scratch1.md", "# Scratch\n");
    env.put_in("notes", "other.md", "---\nuid: k3f9x2qa\n---\n");
    let spaces = env.spaces();

    let (found, path) = spaces.locate("scratch1", None).unwrap();
    assert_eq!((found.name(), path.as_str()), ("notes", "scratch1.md"));
    let notes = spaces.get(Some("notes")).unwrap();
    assert_eq!(notes.read("scratch1").unwrap().text(), "# Scratch\n");
    let (_, path) = spaces.locate("k3f9x2qa", None).unwrap();
    assert_eq!(path.as_str(), "other.md");
}

#[test]
fn a_new_page_can_be_written_at_a_uid_shaped_name_without_md() {
    let env = env();
    env.put_in("notes", "other.md", "---\nuid: k3f9x2qa\n---\n");
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    notes.write("scratch2", "# Two\n", Author::User).unwrap();
    let (found, path) = spaces.locate("scratch3", None).unwrap();
    assert_eq!((found.name(), path.as_str()), ("notes", "scratch3.md"));
    let (found, path) = spaces.locate("scratch4", Some("notes")).unwrap();
    assert_eq!((found.name(), path.as_str()), ("notes", "scratch4.md"));

    assert_eq!(env.contents_in("notes", "scratch2.md"), "# Two\n");
    // A UID some Page has is still that Page.
    assert_eq!(notes.locate("k3f9x2qa").unwrap().as_str(), "other.md");
}

#[test]
fn page_addresses_resolve_as_the_format_doc_example_says() {
    let env = TempSpace::new();
    env.put("plans/v1/plan.md", "# Plan\n");
    env.put("other.md", "---\nuid: k3f9x2qa\n---\n");
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let addresses: Vec<String> = block("page-address", "Input")
        .lines()
        .map(String::from)
        .collect();
    let want: Vec<(String, String)> = block("page-address", "Reads as")
        .lines()
        .map(|l| {
            let (address, path) = l.rsplit_once(": ").unwrap();
            (address.to_string(), path.to_string())
        })
        .collect();

    assert_eq!(addresses.len(), want.len());
    for (address, path) in &want {
        assert!(addresses.contains(address), "{address}");
        assert_eq!(notes.locate(address).unwrap().as_str(), path, "{address}");
        let (space, found) = spaces.locate(address, None).unwrap();
        assert_eq!(
            (space.name(), found.as_str()),
            ("notes", path.as_str()),
            "{address}"
        );
    }
}
