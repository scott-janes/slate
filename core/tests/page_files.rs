//! Page files from the sidebar: new Pages and folders, renaming or moving a
//! Page, deleting one, and the Space's folders. Through slate-core's public
//! API on temp dirs; every path must stay inside the Space.

mod support;

use slate_core::pages::{Author, PageError};
use support::TempSpace;

fn env() -> TempSpace {
    TempSpace::new()
}

fn notes(env: &TempSpace) -> slate_core::spaces::Space {
    env.spaces().default_space().clone()
}

#[test]
fn a_new_page_is_made_with_its_folders_and_reads_back() {
    let env = env();

    let written = notes(&env)
        .create_page("plans/idea.md", "# Idea\n", Author::User)
        .unwrap();

    assert!(written.created());
    assert_eq!(written.path(), "plans/idea.md");
    assert_eq!(env.contents("plans/idea.md"), "# Idea\n");
}

#[test]
fn a_new_page_never_writes_over_one_that_is_there() {
    let env = env();
    env.put("a.md", "# Mine\n");

    let err = notes(&env)
        .create_page("a.md", "", Author::User)
        .unwrap_err();

    assert!(matches!(err, PageError::PageExists { .. }), "{err}");
    assert_eq!(
        err.to_string(),
        "there is already a Page `a.md` in Space `notes`"
    );
    assert_eq!(env.contents("a.md"), "# Mine\n");
}

#[test]
fn moving_a_page_renames_its_file_keeping_its_text_and_uid() {
    let env = env();
    let text = "---\nuid: k3f9x2qa\n---\n# A\n";
    env.put("a.md", text);

    let written = notes(&env)
        .move_page("a.md", "plans/done/b.md", Author::User)
        .unwrap();

    assert_eq!(written.path(), "plans/done/b.md");
    assert_eq!(written.text(), text);
    assert_eq!(env.contents("plans/done/b.md"), text);
    assert!(!env.dir().join("a.md").exists());
    assert_eq!(
        notes(&env).read("k3f9x2qa").unwrap().path(),
        "plans/done/b.md"
    );
}

#[test]
fn moving_onto_a_page_that_is_there_or_from_one_that_isnt_changes_nothing() {
    let env = env();
    env.put("a.md", "# A\n");
    env.put("b.md", "# B\n");

    let onto = notes(&env)
        .move_page("a.md", "b.md", Author::User)
        .unwrap_err();
    let missing = notes(&env)
        .move_page("gone.md", "c.md", Author::User)
        .unwrap_err();

    assert!(matches!(onto, PageError::PageExists { .. }), "{onto}");
    assert!(matches!(missing, PageError::NotFound { .. }), "{missing}");
    assert_eq!(env.contents("a.md"), "# A\n");
    assert_eq!(env.contents("b.md"), "# B\n");
    assert!(!env.dir().join("c.md").exists());
}

#[test]
fn deleting_a_page_removes_its_file_only() {
    let env = env();
    env.put("plans/a.md", "# A\n");
    env.put("plans/b.md", "# B\n");

    notes(&env).delete_page("plans/a.md").unwrap();

    assert_eq!(notes(&env).pages().unwrap(), ["plans/b.md"]);
    let err = notes(&env).delete_page("plans/a.md").unwrap_err();
    assert!(matches!(err, PageError::NotFound { .. }), "{err}");
}

#[test]
fn a_new_folder_lists_among_the_spaces_folders_even_while_empty() {
    let env = env();
    env.put("plans/v1/plan.md", "# Plan\n");
    env.put(".git/HEAD", "ref\n");

    notes(&env).create_folder("inbox/later").unwrap();

    assert_eq!(
        notes(&env).folders().unwrap(),
        ["inbox", "inbox/later", "plans", "plans/v1"]
    );
    let again = notes(&env).create_folder("plans").unwrap_err();
    assert!(matches!(again, PageError::FolderExists { .. }), "{again}");
}

#[cfg(unix)]
#[test]
fn paths_outside_the_space_are_refused_and_nothing_is_touched() {
    let env = env();
    env.put("a.md", "# A\n");
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), env.dir().join("out")).unwrap();
    let space = notes(&env);

    for path in [
        "../escape.md",
        "/tmp/escape.md",
        "out/escape.md",
        ".hidden/x.md",
    ] {
        assert!(
            space.create_page(path, "x", Author::User).is_err(),
            "create {path}"
        );
        assert!(
            space.move_page("a.md", path, Author::User).is_err(),
            "move to {path}"
        );
        assert!(space.delete_page(path).is_err(), "delete {path}");
    }
    for folder in [
        "../escape",
        "/tmp/escape",
        "out/escape",
        ".hidden",
        "",
        "a/../b",
    ] {
        let err = space.create_folder(folder).unwrap_err();
        assert!(
            matches!(
                err,
                PageError::BadPath { .. } | PageError::OutsideSpace { .. }
            ),
            "{folder}: {err}"
        );
    }
    assert_eq!(env.contents("a.md"), "# A\n");
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn two_creates_of_one_page_at_once_make_it_once_and_never_write_over() {
    let env = env();
    let space = notes(&env);
    for i in 0..100 {
        let path = format!("race/p{i}.md");
        let (a, b) = std::thread::scope(|s| {
            let one = s.spawn(|| space.create_page(&path, "one\n", Author::User));
            let two = s.spawn(|| space.create_page(&path, "two\n", Author::User));
            (one.join().unwrap(), two.join().unwrap())
        });
        let made: Vec<&str> = [&a, &b]
            .iter()
            .filter_map(|r| r.as_ref().ok().map(|w| w.text()))
            .collect();
        assert_eq!(made.len(), 1, "{path}: {a:?} {b:?}");
        assert_eq!(env.contents(&path), made[0]);
    }
}

#[test]
fn two_moves_onto_one_path_at_once_move_one_and_lose_nothing() {
    let env = env();
    let space = notes(&env);
    for i in 0..100 {
        let (from_a, from_b, to) = (
            format!("a{i}.md"),
            format!("b{i}.md"),
            format!("to/t{i}.md"),
        );
        env.put(&from_a, "a\n");
        env.put(&from_b, "b\n");
        let (a, b) = std::thread::scope(|s| {
            let one = s.spawn(|| space.move_page(&from_a, &to, Author::User));
            let two = s.spawn(|| space.move_page(&from_b, &to, Author::User));
            (one.join().unwrap(), two.join().unwrap())
        });
        assert_eq!(
            [a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count(),
            1,
            "{to}: {a:?} {b:?}"
        );
        let left = if a.is_ok() { &from_b } else { &from_a };
        assert!(env.dir().join(left).exists(), "{left} was lost");
    }
}
