//! Private projects: a project folder kept on one computer, out of all the
//! Space syncs, with its history still there. Real git, a bare repository
//! as the remote, and clones as other computers.

mod support;

use slate_core::history::{By, ProjectPrivacy};
use slate_core::pages::Author;
use slate_core::review::{Review, ReviewState};
use support::TempSpace;

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        // As slate clones: a Windows git would write the Pages as CRLF.
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

const DIARY: &str = "projects/diary/plans/a/plan.md";

/// Two computers, `one` and `two`, synced through `<root>/remote.git`,
/// with a page outside any project and two projects.
fn computers() -> TempSpace {
    let env = TempSpace::with(&["one", "two"]);
    let remote = env.root().join("remote.git");
    let url = remote.to_str().unwrap();
    git(
        env.root(),
        &["init", "--quiet", "--bare", "-b", "main", url],
    );
    env.put("a.md", "# A\n");
    env.put(DIARY, "# Diary\n");
    env.put("projects/work/README.md", "# work\n");
    git(&env.dir(), &["init", "--quiet", "-b", "main"]);
    git(&env.dir(), &["remote", "add", "origin", url]);
    commit(&env, "one", &["a.md", DIARY, "projects/work/README.md"]);
    sync(&env, "one");
    std::fs::remove_dir(env.dir_of("two")).unwrap();
    git(env.root(), &["clone", "--quiet", url, "two"]);
    env
}

fn commit(env: &TempSpace, space: &str, paths: &[&str]) {
    let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
    let spaces = env.spaces();
    let space = spaces.get(Some(space)).unwrap();
    space.commit_pages(&paths, By::You).unwrap();
}

fn sync(env: &TempSpace, space: &str) {
    env.spaces().get(Some(space)).unwrap().sync().unwrap();
}

/// Everything any commit on the remote holds of the diary.
fn on_remote(env: &TempSpace, text: &str) -> bool {
    let remote = env.root().join("remote.git");
    !git(&remote, &["log", "--all", "--format=%h", "-S", text]).is_empty()
}

#[test]
fn a_private_project_never_reaches_the_remote_again_and_keeps_its_history() {
    let env = computers();
    let spaces = env.spaces();
    let one = spaces.get(Some("one")).unwrap();
    let privacy = |private, synced| ProjectPrivacy {
        name: "diary".into(),
        private,
        synced,
    };
    assert_eq!(one.project_privacy().unwrap()[0], privacy(false, true));

    one.make_private("diary").unwrap();

    assert_eq!(one.project_privacy().unwrap()[0], privacy(true, false));
    assert_eq!(one.private_folders(), ["projects/diary"]);
    assert_eq!(env.contents(DIARY), "# Diary\n", "the files stay");

    // Edits are committed, in a repository the sync doesn't touch.
    env.put(DIARY, "# Diary\nMy secret.\n");
    env.put("a.md", "# A\nPublic.\n");
    let state = one.git_state().unwrap();
    let pages: Vec<&str> = state.pages.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(pages, ["a.md", DIARY]);
    commit(&env, "one", &["a.md", DIARY]);
    assert_eq!(one.git_state().unwrap().uncommitted, 0);
    sync(&env, "one");
    assert!(on_remote(&env, "Public."));
    assert!(!on_remote(&env, "My secret."));

    // Its history goes on from what it was.
    let history = one.page_history(DIARY, 10).unwrap();
    let subjects: Vec<&str> = history.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(
        subjects,
        [
            "slate: 1 page",
            "slate: private from here on",
            "slate: diary is private to one computer from here on",
            "slate: 3 pages",
        ]
    );
    let diff = one.commit_diff(DIARY, &history[0].hash).unwrap();
    assert_eq!(diff.before, "# Diary\n");
    let listed = one.space_history(10).unwrap();
    assert!(listed.iter().any(|e| e.pages == [DIARY]), "{listed:?}");
    // From before it was private, too.
    let (written, _) = one.restore_page(DIARY, &history[3].hash).unwrap();
    assert_eq!(written.path(), DIARY);
    assert_eq!(env.contents(DIARY), "# Diary\n");
    assert_eq!(one.git_state().unwrap().uncommitted, 0);
}

#[test]
fn the_other_computer_loses_the_folder_and_nothing_else() {
    let env = computers();
    let spaces = env.spaces();

    spaces
        .get(Some("one"))
        .unwrap()
        .make_private("diary")
        .unwrap();
    sync(&env, "one");
    sync(&env, "two");

    assert!(!env.dir_of("two").join(DIARY).exists());
    assert_eq!(
        env.contents_in("two", "projects/work/README.md"),
        "# work\n"
    );
}

#[test]
fn a_project_never_synced_is_not_even_named() {
    let env = computers();
    let spaces = env.spaces();
    let one = spaces.get(Some("one")).unwrap();
    env.put("projects/secret-plan/README.md", "# s\n");

    one.make_private("secret-plan").unwrap();
    commit(&env, "one", &["projects/secret-plan/README.md"]);
    env.put("a.md", "# A2\n");
    commit(&env, "one", &["a.md"]);
    sync(&env, "one");

    let remote = env.root().join("remote.git");
    let all = git(&remote, &["log", "--all", "--name-only", "--format=%B"]);
    assert!(!all.contains("secret-plan"), "{all}");
}

#[test]
fn what_someone_else_stages_stays_staged_and_out_of_the_commit() {
    let env = computers();
    let spaces = env.spaces();
    env.put("a.md", "# Staged\n");
    git(&env.dir(), &["add", "a.md"]);

    spaces
        .get(Some("one"))
        .unwrap()
        .make_private("diary")
        .unwrap();

    assert_eq!(git(&env.dir(), &["show", "HEAD:a.md"]), "# A");
    assert_eq!(
        git(&env.dir(), &["diff", "--cached", "--name-only"]),
        "a.md"
    );
}

#[test]
fn the_same_page_from_another_computer_never_writes_over_a_private_one() {
    let env = computers();
    let spaces = env.spaces();
    let one = spaces.get(Some("one")).unwrap();
    one.make_private("diary").unwrap();
    env.put(DIARY, "# Mine\n");
    commit(&env, "one", &[DIARY]);
    sync(&env, "one");
    sync(&env, "two");
    env.put_in("two", DIARY, "# Theirs\n");
    commit(&env, "two", &[DIARY]);
    sync(&env, "two");

    one.sync().unwrap_err();

    assert_eq!(env.contents(DIARY), "# Mine\n");
}

#[test]
fn shared_again_it_syncs_as_it_is_now_and_private_again_finds_its_history() {
    let env = computers();
    let spaces = env.spaces();
    let one = spaces.get(Some("one")).unwrap();
    one.make_private("diary").unwrap();
    env.put(DIARY, "# Draft\n");
    commit(&env, "one", &[DIARY]);
    env.put(DIARY, "# Final\n");

    one.make_shared("diary").unwrap();
    sync(&env, "one");
    sync(&env, "two");

    assert!(one.private_folders().is_empty());
    assert_eq!(env.contents_in("two", DIARY), "# Final\n");
    assert!(!on_remote(&env, "Draft"), "only as it is now");
    one.make_private("diary").unwrap();
    let texts: Vec<String> = one
        .page_history(DIARY, 10)
        .unwrap()
        .iter()
        .map(|c| one.commit_diff(DIARY, &c.hash).unwrap().after)
        .collect();
    assert!(texts.contains(&"# Draft\n".to_string()), "{texts:?}");
}

#[test]
fn agents_changes_in_a_private_project_wait_in_review() {
    let env = computers();
    let spaces = env.spaces();
    let one = spaces.get(Some("one")).unwrap();
    one.make_private("diary").unwrap();
    let by = Author::Agent("claude-code".into());
    one.write(DIARY, "# Diary\nBy Claude.\n", by).unwrap();
    one.commit_pages(&[DIARY.to_string()], By::Claude).unwrap();
    let config = env.config();
    let review = Review::of(&config, one).unwrap();
    let now = jiff::Timestamp::now().as_second() + 1;

    let list = review.list(now, &[]);

    assert_eq!(list.len(), 1);
    assert_eq!(
        (list[0].path.as_str(), list[0].state),
        (DIARY, ReviewState::Pending)
    );
    let diff = review.diff(DIARY, now, &[]).unwrap();
    assert_eq!((diff.base.as_str(), diff.hunks.len()), ("# Diary\n", 1));
}

#[test]
fn only_a_project_of_a_repository_can_be_private() {
    let env = TempSpace::new();
    env.put("projects/x/README.md", "# x\n");
    let spaces = env.spaces();
    let space = spaces.default_space();
    let err = space.make_private("x").unwrap_err().to_string();
    assert!(err.contains("isn't in a git repository"), "{err}");
    space.create().unwrap();
    for name in ["nope", "../x", ".git", ""] {
        let err = space.make_private(name).unwrap_err().to_string();
        assert!(err.starts_with("there is no project"), "{err}");
    }
}
