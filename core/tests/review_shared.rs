//! Reviews shared by a Space's computers: what is reviewed on one is on all
//! of them. Two real clones of a bare repository, each a Space with a data
//! folder of its own.

mod support;

use std::path::Path;
use std::time::Duration;

use slate_core::history::{AutoCommit, By};
use slate_core::review::{Review, ReviewState, Uncommitted};
use slate_core::spaces::Space;
use support::TempSpace;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;

fn now() -> i64 {
    slate_core::history::now().as_secs() as i64
}

fn git(dir: &Path, args: &[&str]) -> String {
    git_at(dir, now(), args)
}

/// Runs git in `dir`, its commits dated `time`.
fn git_at(dir: &Path, time: i64, args: &[&str]) -> String {
    let date = format!("@{time} +0000");
    let out = std::process::Command::new("git")
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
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
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Computers, each the Space of its name, syncing through one repository.
struct Net {
    env: TempSpace,
    url: String,
}

/// `a`, where the Space began two hours ago with `pages`.
fn began_on_a(pages: &[(&str, &str)]) -> Net {
    let env = TempSpace::with(&["a", "b", "c"]);
    for name in ["b", "c"] {
        std::fs::remove_dir(env.dir_of(name)).unwrap();
    }
    let url = env.root().join("remote.git").display().to_string();
    git(
        env.root(),
        &["init", "--quiet", "--bare", "-b", "main", &url],
    );
    git(&env.dir(), &["init", "--quiet", "-b", "main"]);
    git(&env.dir(), &["remote", "add", "origin", &url]);
    for (page, text) in pages {
        env.put(page, text);
    }
    git(&env.dir(), &["add", "-A"]);
    let start = ["commit", "--quiet", "--allow-empty", "-m", "slate: start"];
    git_at(&env.dir(), now() - 2 * HOUR, &start);
    let net = Net { env, url };
    net.sync("a");
    net
}

/// `a` and `b`, the Space on both and `a`'s list complete.
fn two(pages: &[(&str, &str)]) -> Net {
    let net = began_on_a(pages);
    net.share("a");
    net.sync("a");
    net.clone_to("b");
    net
}

impl Net {
    fn space(&self, name: &str) -> Space {
        self.env.spaces().get(Some(name)).unwrap().clone()
    }

    fn clone_to(&self, name: &str) {
        Space::clone_into(&self.env.dir_of(name), &self.url).unwrap();
    }

    fn sync(&self, name: &str) {
        self.space(name).sync().unwrap();
    }

    fn review<T>(&self, name: &str, f: impl FnOnce(&Review) -> T) -> T {
        let space = self.space(name);
        f(&Review::of(&self.env.config(), &space).unwrap())
    }

    /// Writes the lists of `name` and commits them, as the app does.
    fn share(&self, name: &str) -> Vec<String> {
        let mut auto = AutoCommit::default();
        self.review(name, |r| {
            r.share().unwrap();
            for list in r.lists_to_commit().unwrap() {
                auto.note(&self.space(name), &list, By::You, Duration::ZERO);
            }
        });
        let subject = |f: slate_core::history::Flushed| Some(f.result.unwrap()?.subject);
        auto.flush().into_iter().filter_map(subject).collect()
    }

    fn accept(&self, name: &str, page: &str) {
        self.accept_at(name, page, now());
    }

    fn accept_at(&self, name: &str, page: &str, at: i64) {
        self.review(name, |r| r.accept_file(page, at, &[]).unwrap());
        self.share(name);
    }

    /// What `name` lists: each Page, its state and its counts.
    fn listed(&self, name: &str) -> Vec<(String, ReviewState, usize, usize)> {
        let mut list = self.review(name, |r| r.list(now() + 5, &[]));
        list.sort_by(|a, b| a.path.cmp(&b.path));
        list.into_iter()
            .map(|e| (e.path, e.state, e.added, e.removed))
            .collect()
    }

    fn pending(&self, name: &str) -> Vec<String> {
        self.listed(name)
            .into_iter()
            .filter(|(_, state, ..)| *state == ReviewState::Pending)
            .map(|(path, ..)| path)
            .collect()
    }

    /// `who` writes `text` to `page` on `name`, committed at `at`.
    fn writes_at(&self, name: &str, who: By, page: &str, text: &str, at: i64) {
        self.env.put_in(name, page, text);
        let subject = format!("{}: 1 page", who.prefix());
        let dir = self.env.dir_of(name);
        git(&dir, &["add", "--", page]);
        git_at(&dir, at, &["commit", "--quiet", "-m", &subject]);
    }

    fn claude_writes(&self, name: &str, page: &str, text: &str) {
        self.writes_at(name, By::Claude, page, text, now() - HOUR);
    }
}

fn state(path: &str, state: ReviewState, added: usize) -> (String, ReviewState, usize, usize) {
    (path.to_string(), state, added, 0)
}

/// Every list in the Space `name`, by its path.
fn lists(net: &Net, name: &str) -> Vec<(String, String)> {
    let dir = net.env.dir_of(name);
    let files = git(&dir, &["ls-files", "--cached", "--others", "-z", "--", "."]);
    let mut lists: Vec<(String, String)> = files
        .split('\0')
        .filter(|f| f.contains(".slate/reviewed/"))
        .map(|f| (f.to_string(), std::fs::read_to_string(dir.join(f)).unwrap()))
        .collect();
    lists.sort();
    lists
}

#[test]
fn accepted_on_one_computer_is_reviewed_on_the_other() {
    let net = two(&[("plan.md", "One.\n"), ("projects/app/t.md", "One.\n")]);
    net.claude_writes("a", "plan.md", "One.\nTwo.\n");
    net.claude_writes("a", "projects/app/t.md", "One.\nTwo.\n");
    net.sync("a");
    net.sync("b");
    assert_eq!(net.pending("b"), ["plan.md", "projects/app/t.md"]);

    net.accept("a", "plan.md");
    net.accept("a", "projects/app/t.md");
    net.sync("a");
    net.sync("b");

    assert_eq!(
        net.listed("b"),
        [
            state("plan.md", ReviewState::Accepted, 1),
            state("projects/app/t.md", ReviewState::Accepted, 1),
        ]
    );
}

#[test]
fn unreviewed_on_one_is_pending_on_the_other_and_on_a_new_one() {
    let net = two(&[("plan.md", "One.\n"), ("notes.md", "One.\n")]);
    net.claude_writes("a", "plan.md", "One.\nTwo.\n");
    net.claude_writes("a", "notes.md", "One.\nTwo.\n");
    net.accept("a", "notes.md");
    net.sync("a");
    net.sync("b");
    net.clone_to("c");

    for name in ["a", "b", "c"] {
        assert_eq!(net.pending(name), ["plan.md"], "on {name}");
    }
}

#[test]
fn a_change_after_the_review_is_pending_on_both_showing_only_what_is_new() {
    let net = two(&[("plan.md", "One.\n")]);
    net.claude_writes("a", "plan.md", "One.\nTwo.\n");
    net.accept("a", "plan.md");
    net.sync("a");
    net.sync("b");
    net.claude_writes("b", "plan.md", "One.\nTwo.\nThree.\n");
    net.sync("b");
    net.sync("a");

    for name in ["a", "b"] {
        assert_eq!(
            net.listed(name),
            [state("plan.md", ReviewState::Pending, 1)],
            "on {name}"
        );
        let diff = net.review(name, |r| r.diff("plan.md", now(), &[]).unwrap());
        assert_eq!(diff.base, "One.\nTwo.\n");
        assert_eq!(diff.base_label, "last reviewed");
    }
}

#[test]
fn both_review_different_pages_and_sync_without_a_conflict() {
    let net = two(&[("one.md", "1\n"), ("two.md", "1\n")]);
    net.claude_writes("a", "one.md", "1\n2\n");
    net.claude_writes("a", "two.md", "1\n2\n");
    net.sync("a");
    net.sync("b");

    net.accept("a", "one.md");
    net.accept("b", "two.md");
    for name in ["a", "b", "a"] {
        net.sync(name);
    }

    for name in ["a", "b"] {
        assert_eq!(net.pending(name), Vec::<String>::new(), "on {name}");
        assert_eq!(lists(&net, name).len(), 2, "a file for each computer");
    }
}

#[test]
fn both_review_the_same_page_and_the_newest_counts() {
    let net = two(&[("one.md", "1\n")]);
    net.claude_writes("a", "one.md", "1\n2\n");
    net.sync("a");
    net.sync("b");
    net.accept_at("a", "one.md", now() - 10);
    net.accept_at("b", "one.md", now());
    for name in ["a", "b", "a"] {
        net.sync(name);
    }
    assert_eq!(net.pending("a"), Vec::<String>::new());
    assert_eq!(net.pending("b"), Vec::<String>::new());

    net.claude_writes("a", "one.md", "1\n2\n3\n");
    net.accept("a", "one.md");
    net.sync("a");
    net.sync("b");

    assert_eq!(net.pending("b"), Vec::<String>::new());
}

#[test]
fn a_change_from_before_a_review_that_a_sync_brings_after_it_is_pending() {
    let net = two(&[("plan.md", "One.\n\nEnd.\n")]);
    // Committed on `a` before `b`'s review, not synced yet.
    net.writes_at(
        "a",
        By::Claude,
        "plan.md",
        "Zero.\nOne.\n\nEnd.\n",
        now() - HOUR,
    );
    net.claude_writes("b", "plan.md", "One.\n\nEnd.\nMore.\n");
    net.accept("b", "plan.md");
    assert_eq!(net.pending("b"), Vec::<String>::new());
    for name in ["a", "b", "a"] {
        net.sync(name);
    }

    for name in ["a", "b"] {
        assert_eq!(
            net.listed(name),
            [state("plan.md", ReviewState::Pending, 1)],
            "on {name}"
        );
    }
    // And can be accepted, a hunk at a time.
    let left = net.review("b", |r| r.accept_hunk("plan.md", 0, now(), &[]).unwrap());
    assert_eq!(left.entry.state, ReviewState::Accepted);
}

#[test]
fn hunks_accepted_one_by_one_stay_accepted_whatever_the_changes_date() {
    let net = two(&[("plan.md", "1\n\n2\n\n3\n")]);
    net.claude_writes("b", "plan.md", "1\n\n2\n\n3\nb\n");
    net.accept("b", "plan.md");
    net.writes_at(
        "a",
        By::Claude,
        "plan.md",
        "a\n1\n\n2, a\n\n3\n",
        now() - HOUR,
    );
    net.sync("b");
    // The same lines aren't touched, so git puts them together.
    net.sync("a");
    net.sync("b");
    assert_eq!(net.pending("b"), ["plan.md"]);

    let hunks = |d: &slate_core::review::ReviewDiff| d.hunks.len();
    let first = net.review("b", |r| r.accept_hunk("plan.md", 0, now(), &[]).unwrap());
    assert_eq!(hunks(&first), 1, "the other is left");
    net.share("b");
    assert_eq!(
        net.review("b", |r| hunks(&r.diff("plan.md", now(), &[]).unwrap())),
        1
    );
    net.review("b", |r| r.accept_hunk("plan.md", 0, now(), &[]).unwrap());

    assert_eq!(net.pending("b"), Vec::<String>::new());
}

#[test]
fn windows_line_endings_are_the_same_text() {
    let net = two(&[("plan.md", "One.\n")]);
    net.claude_writes("a", "plan.md", "One.\nTwo.\n");
    net.sync("a");
    net.sync("b");
    // As the user's own Windows git checks it out.
    net.env.put_in("b", "plan.md", "One.\r\nTwo.\r\n");
    net.accept("b", "plan.md");
    net.sync("b");
    net.sync("a");

    assert_eq!(net.pending("a"), Vec::<String>::new());
    assert_eq!(net.pending("b"), Vec::<String>::new());
}

#[test]
fn your_own_later_edits_dont_bring_a_reviewed_page_back() {
    let net = two(&[("plan.md", "One.\n")]);
    net.claude_writes("a", "plan.md", "One.\nTwo.\n");
    net.accept("a", "plan.md");
    net.writes_at(
        "a",
        By::You,
        "plan.md",
        "One.\nTwo.\nMine.\n",
        now() + MINUTE,
    );
    net.sync("a");
    net.sync("b");
    assert_eq!(net.pending("a"), Vec::<String>::new());
    assert_eq!(net.pending("b"), Vec::<String>::new());

    // `b`'s watcher saw the sync write it, and says so until it looks.
    let synced = [Uncommitted {
        path: "plan.md".to_string(),
        by: By::Outside,
        time: now() + 2,
    }];
    let list = net.review("b", |r| r.list(now() + 5, &synced));
    assert_eq!(list[0].state, ReviewState::Accepted);
    assert_eq!(list[0].who, "Claude");
}

#[test]
fn a_change_reviewed_before_its_commit_is_not_pending_after_it() {
    let net = two(&[("plan.md", "One.\n")]);
    net.env.put("plan.md", "One.\nTwo.\n");
    let at = now() - 5 * MINUTE;
    let changed = [Uncommitted {
        path: "plan.md".to_string(),
        by: By::Claude,
        time: at,
    }];
    net.review("a", |r| r.accept_file("plan.md", at, &changed).unwrap());
    net.writes_at("a", By::Claude, "plan.md", "One.\nTwo.\n", at + MINUTE);
    let mine = "One.\nTwo.\nMine.\n";
    net.writes_at("a", By::You, "plan.md", mine, at + 2 * MINUTE);
    net.share("a");
    net.sync("a");
    net.sync("b");

    assert_eq!(net.pending("a"), Vec::<String>::new());
    assert_eq!(net.pending("b"), Vec::<String>::new());
}

#[test]
fn a_change_not_committed_here_is_pending_whatever_another_computer_reviewed_since() {
    let net = two(&[("plan.md", "One.\n")]);
    net.claude_writes("a", "plan.md", "One.\nTwo.\n");
    net.sync("a");
    net.sync("b");
    net.env.put_in("b", "plan.md", "One.\nTwo.\nHere.\n");
    let here = [Uncommitted {
        path: "plan.md".to_string(),
        by: By::Claude,
        time: now() - MINUTE,
    }];
    net.accept("a", "plan.md");
    net.sync("a");
    net.sync("b");

    let list = net.review("b", |r| r.list(now() + 5, &here));

    assert_eq!((list[0].state, list[0].added), (ReviewState::Pending, 1));
}

#[test]
fn reverted_on_one_is_reviewed_on_the_other() {
    let net = two(&[("plan.md", "One.\n")]);
    net.claude_writes("a", "plan.md", "One.\nTwo.\n");
    net.review("a", |r| {
        r.revert_file("plan.md", "One.\nTwo.\n", now(), &[])
            .unwrap()
    });
    net.writes_at("a", By::You, "plan.md", "One.\n", now());
    net.share("a");
    net.sync("a");
    net.sync("b");
    assert_eq!(net.pending("b"), Vec::<String>::new());

    net.claude_writes("b", "plan.md", "One.\nThree.\n");
    let diff = net.review("b", |r| r.diff("plan.md", now(), &[]).unwrap());
    assert_eq!(diff.base, "One.\n");
}

#[test]
fn a_page_only_partly_reviewed_stays_on_this_computer() {
    let net = two(&[("plan.md", "1\n2\n3\n")]);
    net.claude_writes("a", "plan.md", "one\n2\nthree\n");
    net.review("a", |r| r.accept_hunk("plan.md", 0, now(), &[]).unwrap());
    net.share("a");
    net.sync("a");
    net.sync("b");

    let left = |name: &str| net.review(name, |r| r.diff("plan.md", now(), &[]).unwrap().hunks);
    assert_eq!(left("a").len(), 1);
    assert_eq!(left("b").len(), 2);
}

#[test]
fn a_private_projects_list_stays_in_its_own_repository() {
    let net = two(&[("plan.md", "One.\n"), ("projects/diary/d.md", "One.\n")]);
    net.space("a").make_private("diary").unwrap();
    net.env.put("projects/diary/d.md", "One.\nTwo.\n");
    let page = ["projects/diary/d.md".to_string()];
    net.space("a").commit_pages(&page, By::Claude).unwrap();
    assert_eq!(net.pending("a"), page);

    net.accept("a", "projects/diary/d.md");
    net.sync("a");
    net.sync("b");

    assert_eq!(net.pending("a"), Vec::<String>::new());
    let diary = net.env.dir().join("projects/diary");
    let theirs = git(&diary, &["log", "--format=%s", "--", ".slate"]);
    assert_eq!(theirs.trim(), "slate: reviewed 1 page");
    let listed = git(&net.env.dir(), &["ls-files", "--", ".slate", "projects"]);
    assert!(!listed.contains("diary"), "{listed}");
    assert!(!net.env.dir_of("b").join("projects/diary").exists());
}

#[test]
fn a_line_whose_text_or_commit_isnt_here_is_ignored() {
    let net = two(&[("plan.md", "One.\n")]);
    net.claude_writes("a", "plan.md", "One.\nTwo.\n");
    net.sync("a");
    net.sync("b");
    let blob = git(&net.env.dir(), &["rev-parse", "HEAD:plan.md"]);
    let gone = "0123456789abcdef0123456789abcdef01234567";
    let dir = net.env.dir_of("b").join(".slate/reviewed");
    let list = |blob: &str, seen: &str| {
        let line = format!("{blob} {seen} {} plan.md", now());
        std::fs::write(dir.join("other"), format!("slate-reviewed 1\n{line}\n")).unwrap();
    };

    list(gone, "-");
    assert_eq!(net.pending("b"), ["plan.md"]);
    list(blob.trim(), gone);
    assert_eq!(net.pending("b"), ["plan.md"]);
    list("--help", "-");
    assert_eq!(net.pending("b"), ["plan.md"]);
    list(blob.trim(), "-");
    assert_eq!(net.pending("b"), Vec::<String>::new());
}

#[test]
fn a_line_from_a_clock_that_is_ahead_doesnt_outlive_a_newer_review() {
    let net = two(&[("plan.md", "One.\n")]);
    net.claude_writes("a", "plan.md", "One.\nTwo.\n");
    net.accept_at("a", "plan.md", now() + 100 * HOUR);
    net.sync("a");
    net.sync("b");
    net.claude_writes("b", "plan.md", "One.\nTwo.\nThree.\n");
    assert_eq!(net.pending("b"), ["plan.md"]);

    net.accept("b", "plan.md");
    net.sync("b");
    net.sync("a");

    assert_eq!(net.pending("b"), Vec::<String>::new());
    assert_eq!(net.pending("a"), Vec::<String>::new());
}

#[test]
fn a_change_to_the_status_alone_isnt_pending_on_either() {
    let page = "---\ntype: ticket\nstatus: todo\n---\n# T\n";
    let net = two(&[("t.md", page)]);
    let edited = format!("{page}More.\n");
    net.claude_writes("a", "t.md", &edited);
    net.accept("a", "t.md");
    net.sync("a");
    net.sync("b");

    net.claude_writes("b", "t.md", &edited.replace("todo", "done"));
    net.sync("b");
    net.sync("a");

    assert_eq!(net.pending("a"), Vec::<String>::new());
    assert_eq!(net.pending("b"), Vec::<String>::new());
}

/// Two changed Pages on `a`, one reviewed by a slate that had no lists, and
/// `b` cloned before there were any.
fn reviewed_by_an_older_slate() -> Net {
    let net = began_on_a(&[("old.md", "One.\n"), ("new.md", "One.\n")]);
    net.claude_writes("a", "old.md", "One.\nTwo.\n");
    net.claude_writes("a", "new.md", "One.\nTwo.\n");
    net.sync("a");
    let store = net.review("a", |r| r.file().to_path_buf());
    std::fs::create_dir_all(store.parent().unwrap()).unwrap();
    let at = now() - 10 * MINUTE;
    let record = format!(
        r#"{{"base":"One.\nTwo.\n","reviewed_at":{at},"round":{},"accepted":true,"reverted":false,"added":1,"removed":0}}"#,
        now() - HOUR
    );
    let gone = record.replace("Two", "Gone");
    std::fs::write(
        &store,
        format!(r#"{{"pages":{{"old.md":{record},"gone.md":{gone}}}}}"#),
    )
    .unwrap();
    net.clone_to("b");
    net
}

#[test]
fn where_the_space_began_older_reviews_are_listed_once() {
    let net = reviewed_by_an_older_slate();
    assert_eq!(net.pending("a"), ["new.md"]);
    assert_eq!(net.listed("b"), [], "no list is complete yet");

    assert_eq!(net.share("a"), ["slate: reviewed 1 page"]);
    assert_eq!(net.share("a"), Vec::<String>::new());
    net.sync("a");
    net.sync("b");
    net.clone_to("c");

    let lists = lists(&net, "b");
    assert_eq!(lists.len(), 1);
    let lines: Vec<&str> = lists[0].1.lines().collect();
    assert_eq!(lines[0], "slate-reviewed 1 complete");
    assert_eq!(lines.len(), 2, "a Page that is gone isn't listed");
    assert!(lines[1].contains(" - ") && lines[1].ends_with(" old.md"));
    for name in ["a", "b", "c"] {
        assert_eq!(net.pending(name), ["new.md"], "on {name}");
    }
}

#[test]
fn with_nothing_reviewed_yet_the_list_still_says_it_is_complete() {
    let net = began_on_a(&[("plan.md", "One.\n")]);
    net.claude_writes("a", "plan.md", "One.\nTwo.\n");

    let made = net.share("a");
    net.sync("a");
    net.clone_to("b");

    assert_eq!(made, ["slate: reviewed pages are listed from here on"]);
    assert_eq!(lists(&net, "b")[0].1, "slate-reviewed 1 complete\n");
    assert_eq!(net.pending("b"), ["plan.md"]);
}

#[test]
fn a_clone_keeps_its_older_reviews_to_itself_and_isnt_complete() {
    let net = began_on_a(&[("one.md", "One.\n"), ("two.md", "One.\n")]);
    net.claude_writes("a", "one.md", "One.\nTwo.\n");
    net.sync("a");
    net.clone_to("b");
    // An older slate's Accept all, on the clone.
    let store = net.review("b", |r| r.file().to_path_buf());
    let at = now() + 1;
    std::fs::write(
        &store,
        format!(
            r#"{{"pages":{{"one.md":{{"base":"One.\nTwo.\n","reviewed_at":{at},"round":{at},"accepted":true,"reverted":false,"added":1,"removed":0}}}}}}"#
        ),
    )
    .unwrap();

    assert_eq!(net.share("b"), Vec::<String>::new());
    assert_eq!(lists(&net, "b"), []);

    // What it reviews from here on is listed, but not as all there is.
    net.claude_writes("b", "two.md", "One.\nTwo.\n");
    net.accept_at("b", "two.md", now() + 2);
    net.sync("b");
    let its = lists(&net, "b");
    assert_eq!(its.len(), 1);
    assert_eq!(its[0].1.lines().next(), Some("slate-reviewed 1"));
    assert!(!its[0].1.contains("one.md"));
    net.clone_to("c");
    assert_eq!(net.listed("c"), [], "nobody says what wasn't reviewed");

    // Until the computer it began on says.
    net.sync("a");
    net.share("a");
    net.sync("a");
    net.sync("c");
    assert_eq!(net.pending("a"), ["one.md"]);
    assert_eq!(net.pending("c"), ["one.md"]);
}

#[test]
fn a_computer_that_follows_a_complete_list_is_complete_itself() {
    let net = two(&[("one.md", "1\n"), ("two.md", "1\n")]);
    net.claude_writes("a", "one.md", "1\n2\n");
    net.claude_writes("a", "two.md", "1\n2\n");
    net.sync("a");
    net.sync("b");
    assert_eq!(net.share("b"), Vec::<String>::new(), "nothing to say yet");

    net.accept("b", "one.md");

    let complete = |text: &str| text.starts_with("slate-reviewed 1 complete\n");
    assert_eq!(lists(&net, "b").len(), 2);
    assert!(lists(&net, "b").iter().all(|(_, text)| complete(text)));
}

#[test]
fn two_accepts_make_one_commit_apart_from_the_pages() {
    let net = two(&[("one.md", "1\n"), ("two.md", "1\n"), ("mine.md", "1\n")]);
    net.claude_writes("a", "one.md", "1\n2\n");
    net.claude_writes("a", "two.md", "1\n2\n");
    let space = net.space("a");
    let mut auto = AutoCommit::new(Duration::from_secs(60));
    net.env.put("mine.md", "1\n2\n");
    auto.note(&space, "mine.md", By::You, Duration::from_secs(1));
    for (at, page) in [(1, "one.md"), (5, "two.md")] {
        net.review("a", |r| {
            r.accept_file(page, now(), &[]).unwrap();
            r.share().unwrap();
            for list in r.lists_to_commit().unwrap() {
                auto.note(&space, &list, By::You, Duration::from_secs(at));
            }
        });
    }
    let state = space.git_state().unwrap();
    assert_eq!(state.uncommitted, 1, "the list isn't an uncommitted Page");
    assert!(auto.due(Duration::from_secs(60)).is_empty());

    let made: Vec<String> = auto
        .due(Duration::from_secs(66))
        .into_iter()
        .map(|f| f.result.unwrap().unwrap().subject)
        .collect();

    assert_eq!(made, ["slate: 1 page", "slate: reviewed 2 pages"]);
    let history = space.space_history(10).unwrap();
    assert!(
        history
            .iter()
            .all(|e| !e.commit.subject.contains("reviewed")),
        "no commit of Pages"
    );
    assert_eq!(net.pending("a"), Vec::<String>::new());
}

#[test]
fn a_space_with_no_remote_has_no_lists() {
    let env = TempSpace::with(&["a"]);
    git(&env.dir(), &["init", "--quiet", "-b", "main"]);
    env.put("plan.md", "One.\n");
    let space = env.spaces().default_space().clone();
    space
        .commit_pages(&["plan.md".to_string()], By::Claude)
        .unwrap();
    let config = env.config();
    let review = Review::of(&config, &space).unwrap();
    review.accept_file("plan.md", now(), &[]).unwrap();

    review.share().unwrap();

    assert!(!env.dir().join(".slate").exists());
    assert_eq!(review.lists_to_commit().unwrap(), Vec::<String>::new());
    // Nor one that isn't a repository.
    std::fs::remove_dir_all(env.dir().join(".git")).unwrap();
    review.share().unwrap();
    assert!(!env.dir().join(".slate").exists());
}

#[test]
fn a_space_in_a_bigger_repository_commits_only_its_own_list() {
    let env = TempSpace::with(&["repo"]);
    let url = env.root().join("remote.git").display().to_string();
    git(
        env.root(),
        &["init", "--quiet", "--bare", "-b", "main", &url],
    );
    git(&env.dir(), &["init", "--quiet", "-b", "main"]);
    git(&env.dir(), &["remote", "add", "origin", &url]);
    std::fs::create_dir(env.dir().join("notes")).unwrap();
    env.config()
        .add_space("notes", &env.dir().join("notes"))
        .unwrap();
    let space = env.spaces().get(Some("notes")).unwrap().clone();
    env.put("notes/plan.md", "One.\n");
    space
        .commit_pages(&["plan.md".to_string()], By::Claude)
        .unwrap();
    env.put("code.rs", "fn main() {}\n");
    git(&env.dir(), &["add", "code.rs"]);
    let config = env.config();
    let review = Review::of(&config, &space).unwrap();
    review.accept_file("plan.md", now(), &[]).unwrap();
    review.share().unwrap();

    let mut auto = AutoCommit::default();
    for list in review.lists_to_commit().unwrap() {
        auto.note(&space, &list, By::You, Duration::ZERO);
    }
    auto.flush().remove(0).result.unwrap().unwrap();

    let files = git(&env.dir(), &["show", "--format=%s", "--name-only", "HEAD"]);
    let files: Vec<&str> = files.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(files[0], "slate: reviewed 1 page");
    assert_eq!(files.len(), 2);
    assert!(files[1].starts_with("notes/.slate/reviewed/"));
    assert_eq!(review.list(now(), &[])[0].state, ReviewState::Accepted);
}

#[test]
fn the_lists_are_named_at_random_and_shown_nowhere() {
    let net = two(&[("plan.md", "One.\n"), ("projects/app/t.md", "One.\n")]);
    net.claude_writes("a", "projects/app/t.md", "One.\nTwo.\n");
    net.accept("a", "projects/app/t.md");

    let lists = lists(&net, "a");
    let names: Vec<&str> = lists
        .iter()
        .filter_map(|(p, _)| p.rsplit('/').next())
        .collect();
    assert_eq!(names.len(), 2);
    assert_eq!(names[0], names[1]);
    assert_eq!(names[0].len(), 16);
    assert!(names[0].bytes().all(|b| b.is_ascii_alphanumeric()));
    let space = net.space("a");
    assert_eq!(space.pages().unwrap(), ["plan.md", "projects/app/t.md"]);
    assert_eq!(space.folders().unwrap(), ["projects", "projects/app"]);
    assert!(space.read(&lists[0].0).is_err());
    // A project whose Pages went elsewhere isn't kept by its list.
    std::fs::remove_file(net.env.dir().join("projects/app/t.md")).unwrap();
    assert_eq!(space.folders().unwrap(), ["projects"]);
}

#[test]
fn the_formats_example_reads_as_reviewed() {
    let net = two(&[]);
    let page = support::page_of("reviewed-list");
    net.writes_at(
        "a",
        By::Claude,
        &page,
        "# Notes\n\nOne.\n",
        1767225600 - HOUR,
    );
    let at = 1767225600 + HOUR;
    let state = |net: &Net| net.review("a", |r| r.list(at, &[])[0].state);
    assert_eq!(state(&net), ReviewState::Pending);

    let list = net.env.dir().join("projects/app/.slate/reviewed/other");
    std::fs::create_dir_all(list.parent().unwrap()).unwrap();
    std::fs::write(&list, support::block("reviewed-list", "Input")).unwrap();

    assert_eq!(state(&net), ReviewState::Accepted);
}

#[test]
fn a_ticket_accepted_on_one_computer_holds_nothing_on_the_other() {
    let ticket = "projects/app/plans/p/tickets/TICK-001.md";
    let text = "---\ntype: ticket\nstatus: todo\n---\n# T\n";
    let net = two(&[(ticket, text)]);
    net.claude_writes("a", ticket, &format!("{text}More.\n"));
    net.sync("a");
    net.sync("b");
    let held = |name: &str| net.space(name).review_gate(&net.env.config(), now(), &[]);
    assert!(held("b").contains(ticket));

    net.accept("a", ticket);
    net.sync("a");
    net.sync("b");

    assert!(held("b").is_empty());
}

/// Git quotes such a path unless told not to, and it was in neither list.
#[test]
fn a_page_named_in_any_language_is_listed_and_shared() {
    let net = two(&[("Café/计划.md", "One.\n")]);
    net.claude_writes("a", "Café/计划.md", "One.\nTwo.\n");
    net.sync("a");
    net.sync("b");

    assert_eq!(net.pending("b"), ["Café/计划.md"]);
    let history = net.space("b").space_history(1).unwrap();
    assert_eq!(history[0].pages, ["Café/计划.md"]);

    net.accept("a", "Café/计划.md");
    net.sync("a");
    net.sync("b");
    assert!(net.pending("b").is_empty());
}
