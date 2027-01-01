//! Pages through slate-core's public API: read, write and edit by path, in
//! Spaces that live in temp dirs.

mod support;

use slate_core::pages::{Author, PagePath};
use support::{TempSpace, block, page_of};

/// Two Spaces in temp dirs: `notes` (the default) and `work`.
fn env() -> TempSpace {
    TempSpace::with(&["notes", "work"])
}

#[test]
fn reads_a_page_by_path_in_a_named_space_or_the_default() {
    let env = env();
    let ticket = block("frontmatter-ticket", "Input");
    env.put_in("work", "plans/TICK-002.md", &ticket);
    env.put_in("notes", "scratch.md", "# Scratch\n");
    let spaces = env.spaces();

    let page = spaces
        .get(Some("work"))
        .unwrap()
        .read("plans/TICK-002.md")
        .unwrap();
    assert_eq!(page.text(), ticket);
    assert_eq!(page.name(), "plans/TICK-002");
    assert_eq!(page.document().get("id"), Some("TICK-002"));

    let page = spaces.get(None).unwrap().read("scratch.md").unwrap();
    assert_eq!(page.text(), "# Scratch\n");
}

#[test]
fn an_unknown_space_is_an_error_listing_the_spaces() {
    let env = env();

    let err = env.spaces().get(Some("wrok")).unwrap_err();

    assert_eq!(
        err.to_string(),
        "no Space named `wrok`; the Spaces are: notes, work"
    );
}

#[test]
fn reading_a_missing_page_says_which_page_and_space() {
    let env = env();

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
    let env = env();
    let spaces = env.spaces();
    let work = spaces.get(Some("work")).unwrap();

    let written = work
        .write(
            "plans/v1/plan.md",
            "# Plan\n",
            Author::Agent("claude-code".into()),
        )
        .unwrap();

    assert_eq!(env.contents_in("work", "plans/v1/plan.md"), "# Plan\n");
    assert_eq!(written.space(), "work");
    assert_eq!(written.path(), "plans/v1/plan.md");
    assert_eq!(written.by(), &Author::Agent("claude-code".into()));
    assert!(written.created());
}

#[test]
fn writing_an_existing_page_replaces_its_text() {
    let env = env();
    env.put_in("notes", "idea.md", "old\n");
    let spaces = env.spaces();

    let written = spaces
        .get(None)
        .unwrap()
        .write("idea.md", "new\n", Author::User)
        .unwrap();

    assert_eq!(env.contents_in("notes", "idea.md"), "new\n");
    assert_eq!(written.by(), &Author::User);
    assert!(!written.created());
}

#[test]
fn writing_to_a_bad_path_writes_nothing() {
    let env = env();
    let spaces = env.spaces();

    let err = spaces
        .get(None)
        .unwrap()
        .write("../escape.md", "x", Author::Slate)
        .unwrap_err();

    assert!(err.to_string().contains("`..`"), "{err}");
    assert!(!env.root().join("escape.md").exists());
}

#[test]
fn edit_replaces_text_found_exactly_once_and_leaves_the_rest_byte_identical() {
    let env = env();
    let ticket = block("frontmatter-ticket", "Input");
    env.put_in("work", "TICK-002.md", &ticket);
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
        env.contents_in("work", "TICK-002.md"),
        ticket.replace(
            "# TICK-002: Pages",
            "# TICK-002: Pages\n\nRead, write, edit."
        )
    );
    assert!(env.contents_in("work", "TICK-002.md").starts_with(
        "---\ntype: ticket\nproject: slate\nplan: 2026-12-24-v1\nid: TICK-002\nspec: SPEC-001\n\
         blocked_by: [TICK-001]\nbranch: main\nstatus: todo\ncreated: 2026-12-24\n---\n"
    ));
    assert_eq!(written.by(), &Author::Agent("claude-code".into()));
    assert!(!written.created());
}

#[test]
fn edit_fails_and_changes_nothing_when_the_old_text_is_not_found_exactly_once() {
    let env = env();
    env.put_in("notes", "list.md", "- a\n- b\n- a\n");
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
    assert_eq!(env.contents_in("notes", "list.md"), "- a\n- b\n- a\n");
}

#[test]
fn edit_of_a_missing_page_says_so() {
    let env = env();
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
    let env = env();
    env.put_in("notes", "win.md", "# Win\r\n\r\none\r\ntwo\r\n");
    let spaces = env.spaces();

    spaces
        .get(None)
        .unwrap()
        .edit("win.md", "one\ntwo", "one\nand a half\ntwo", Author::User)
        .unwrap();

    assert_eq!(
        env.contents_in("notes", "win.md"),
        "# Win\r\n\r\none\r\nand a half\r\ntwo\r\n"
    );
}

#[test]
fn overlapping_matches_count_as_more_than_once() {
    let env = env();
    env.put_in("notes", "ha.md", "hahaha\n");
    let spaces = env.spaces();

    let err = spaces
        .get(None)
        .unwrap()
        .edit("ha.md", "haha", "ho", Author::User)
        .unwrap_err();

    assert!(err.to_string().contains("2 times"), "{err}");
}

#[test]
fn writing_in_a_space_whose_folder_is_missing_is_an_error_and_creates_nothing() {
    let env = env();
    std::fs::remove_dir(env.dir_of("work")).unwrap();
    let spaces = env.spaces();

    let err = spaces
        .get(Some("work"))
        .unwrap()
        .write("plans/plan.md", "# Plan\n", Author::User)
        .unwrap_err();

    assert_eq!(
        err.to_string(),
        format!(
            "Space `work` folder `{}` doesn't exist",
            env.dir_of("work").display()
        )
    );
    assert!(!env.dir_of("work").exists());
}

/// `notes/ext` → `<root>/outside` and `notes/link.md` → `<root>/outside/secret.md`.
#[cfg(unix)]
fn symlinks_out(env: &TempSpace) -> std::path::PathBuf {
    let outside = env.root().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.md"), "secret\n").unwrap();
    std::os::unix::fs::symlink(&outside, env.dir_of("notes").join("ext")).unwrap();
    std::os::unix::fs::symlink(
        outside.join("secret.md"),
        env.dir_of("notes").join("link.md"),
    )
    .unwrap();
    outside
}

#[cfg(unix)]
#[test]
fn a_symlinked_folder_out_of_the_space_is_neither_read_nor_written() {
    let env = env();
    let outside = symlinks_out(&env);
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let write = notes
        .write("ext/evil.md", "evil\n", Author::Agent("claude-code".into()))
        .unwrap_err();
    let deeper = notes
        .write("ext/new/evil.md", "evil\n", Author::User)
        .unwrap_err();
    let read = notes.read("ext/secret.md").unwrap_err();

    assert_eq!(
        write.to_string(),
        "`ext/evil.md` leads outside Space `notes` (through a symlink); \
         slate only reads and writes inside the Space folder"
    );
    assert!(deeper.to_string().contains("leads outside"), "{deeper}");
    assert_eq!(
        read.to_string(),
        "`ext/secret.md` leads outside Space `notes` (through a symlink); \
         slate only reads and writes inside the Space folder"
    );
    assert!(!outside.join("evil.md").exists());
    assert!(!outside.join("new").exists());
}

#[cfg(unix)]
#[test]
fn a_symlinked_file_out_of_the_space_is_neither_read_nor_written() {
    let env = env();
    let outside = symlinks_out(&env);
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    let read = notes.read("link.md").unwrap_err();
    let write = notes.write("link.md", "evil\n", Author::User).unwrap_err();
    let edit = notes
        .edit("link.md", "secret", "evil", Author::User)
        .unwrap_err();

    for err in [read, write, edit] {
        assert_eq!(
            err.to_string(),
            "`link.md` leads outside Space `notes` (through a symlink); \
             slate only reads and writes inside the Space folder"
        );
    }
    assert_eq!(
        std::fs::read_to_string(outside.join("secret.md")).unwrap(),
        "secret\n"
    );
}

#[cfg(unix)]
#[test]
fn a_symlink_that_stays_inside_the_space_reads_and_writes() {
    let env = env();
    env.put_in("notes", "real/idea.md", "# Idea\n");
    std::os::unix::fs::symlink(
        env.dir_of("notes").join("real"),
        env.dir_of("notes").join("alias"),
    )
    .unwrap();
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    assert_eq!(notes.read("alias/idea.md").unwrap().text(), "# Idea\n");
    notes.write("alias/new.md", "new\n", Author::User).unwrap();

    assert_eq!(env.contents_in("notes", "real/new.md"), "new\n");
}

#[test]
fn writing_over_a_page_that_is_not_utf8_replaces_it() {
    let env = env();
    std::fs::write(env.dir_of("notes").join("bin.md"), [0xff, 0xfe, 0x00]).unwrap();
    let spaces = env.spaces();

    spaces
        .get(None)
        .unwrap()
        .write("bin.md", "# Text now\n", Author::User)
        .unwrap();

    assert_eq!(env.contents_in("notes", "bin.md"), "# Text now\n");
}

#[test]
fn pages_lists_every_page_path_in_the_space_sorted_skipping_hidden_and_non_markdown() {
    let env = env();
    env.put("zebra.md", "z");
    env.put("plans/v1/plan.md", "p");
    env.put("plans/TICK-002.md", "t");
    env.put("README.txt", "not a page");
    env.put(".git/config.md", "hidden");
    env.put("plans/.draft.md", "hidden");
    env.put_in("work", "other.md", "another Space");

    let pages = env.spaces().default_space().pages().unwrap();

    assert_eq!(pages, ["plans/TICK-002.md", "plans/v1/plan.md", "zebra.md"]);
}

#[test]
fn pages_of_a_space_whose_folder_is_missing_is_an_error() {
    let env = env();
    std::fs::remove_dir_all(env.dir()).unwrap();

    let err = env
        .spaces()
        .default_space()
        .pages()
        .unwrap_err()
        .to_string();

    assert!(err.contains("doesn't exist"), "{err}");
}

#[test]
fn a_write_based_on_the_text_on_disk_replaces_the_page() {
    let env = env();
    env.put("a.md", "# A\n");
    let space = env.spaces().get(None).unwrap().clone();

    let written = space
        .write_over("a.md", "# A\n", "# A, edited\n", Author::User)
        .unwrap();

    assert_eq!(written.text(), "# A, edited\n");
    assert_eq!(env.contents("a.md"), "# A, edited\n");
}

#[test]
fn a_write_based_on_text_the_disk_no_longer_has_is_refused_with_the_disks_text() {
    let env = env();
    env.put("a.md", "# A, by Claude\n");
    let space = env.spaces().get(None).unwrap().clone();

    let err = space
        .write_over("a.md", "# A\n", "# A, mine\n", Author::User)
        .unwrap_err();

    assert_eq!(
        err.to_string(),
        "`a.md` in Space `notes` changed on disk since it was read; nothing was written"
    );
    match err {
        slate_core::pages::PageError::ChangedOnDisk { disk, .. } => {
            assert_eq!(disk, "# A, by Claude\n");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(env.contents("a.md"), "# A, by Claude\n");
}

#[test]
fn a_write_based_on_a_page_since_deleted_writes_it_again() {
    let env = env();
    let space = env.spaces().get(None).unwrap().clone();

    space
        .write_over("gone.md", "# Gone\n", "# Back\n", Author::User)
        .unwrap();

    assert_eq!(env.contents("gone.md"), "# Back\n");
}

#[test]
fn a_write_says_what_the_page_read_before() {
    let env = env();
    let space = env.spaces().get(None).unwrap().clone();

    let made = space.write("a.md", "# A\n", Author::User).unwrap();
    let again = space.write("a.md", "# B\n", Author::User).unwrap();
    let edited = space.edit("a.md", "B", "C", Author::User).unwrap();

    assert_eq!(made.before(), None);
    assert_eq!(again.before(), Some("# A\n"));
    assert_eq!(edited.before(), Some("# B\n"));
}

#[test]
fn edits_at_once_all_land() {
    let env = env();
    let lines: String = (0..8).map(|n| format!("line {n}.\n")).collect();
    env.put("a.md", &lines);
    let space = env.spaces().get(None).unwrap().clone();

    std::thread::scope(|scope| {
        for n in 0..8 {
            let space = &space;
            scope.spawn(move || {
                let (old, new) = (format!("line {n}."), format!("line {n}, edited."));
                // Each try that fails is one another edit won.
                while let Err(e) = space.edit("a.md", &old, &new, Author::User) {
                    assert!(e.to_string().contains("changed on disk"), "{e}");
                }
            });
        }
    });

    let edited: String = (0..8).map(|n| format!("line {n}, edited.\n")).collect();
    assert_eq!(env.contents("a.md"), edited);
}

#[test]
fn of_writes_at_once_from_one_base_only_one_lands() {
    let env = env();
    env.put("a.md", "# A\n");
    let space = env.spaces().get(None).unwrap().clone();

    let landed: Vec<String> = std::thread::scope(|scope| {
        let writes: Vec<_> = (0..8)
            .map(|n| {
                let space = &space;
                let text = format!("# A, by {n}\n");
                scope.spawn(move || {
                    let done = space.write_over("a.md", "# A\n", &text, Author::User);
                    done.ok().map(|w| w.text().to_string())
                })
            })
            .collect();
        writes
            .into_iter()
            .filter_map(|w| w.join().unwrap())
            .collect()
    });

    assert_eq!(landed, [env.contents("a.md")]);
}

#[cfg(unix)]
#[test]
fn a_save_in_a_folder_that_cant_be_synced_still_lands() {
    use std::os::unix::fs::PermissionsExt;
    let env = env();
    env.put("odd/a.md", "# A\n");
    let space = env.spaces().get(None).unwrap().clone();
    let odd = env.dir().join("odd");
    let allow = |mode| std::fs::set_permissions(&odd, PermissionsExt::from_mode(mode)).unwrap();
    // Files can be made in it, but it can't be opened, so nor synced.
    allow(0o300);

    let saved = space.write_over("odd/a.md", "# A\n", "# A, mine\n", Author::User);
    let made = space.create_page("odd/b.md", "# B\n", Author::User);

    allow(0o700);
    saved.unwrap();
    made.unwrap();
    assert_eq!(env.contents("odd/a.md"), "# A, mine\n");
    assert_eq!(env.contents("odd/b.md"), "# B\n");
}

#[test]
fn a_refused_write_leaves_nothing_behind() {
    let env = env();
    env.put("a.md", "# A, theirs\n");
    let space = env.spaces().get(None).unwrap().clone();

    space
        .write_over("a.md", "# A\n", "# A, mine\n", Author::User)
        .unwrap_err();

    let files: Vec<_> = std::fs::read_dir(env.dir())
        .unwrap()
        .map(|f| f.unwrap().file_name())
        .collect();
    assert_eq!(files, ["a.md"]);
}
