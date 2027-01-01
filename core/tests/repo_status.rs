//! A ticket's repo status ("A ticket's repo status" in
//! `docs/space-format/pipeline.md`): real git in temp repositories, `gh` answered by
//! a fake at the command runner, so no test talks to GitHub.

mod support;

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

use slate_core::repo_status::{Checks, Flow, PrState, project_row};
use slate_core::runner::{CommandRunner, Ran, SystemRunner};
use support::{TempSpace, block};

/// Runs git for real; answers `gh` from `gh` (args joined by spaces → what
/// it prints, or exit 1 when not there) and records every gh call.
#[derive(Default)]
struct FakeGh {
    gh: HashMap<String, String>,
    calls: Mutex<Vec<String>>,
}

impl CommandRunner for FakeGh {
    fn run(&self, program: &str, args: &[&str], cwd: &Path) -> Result<Ran, String> {
        if program == "gh" {
            let call = args.join(" ");
            self.calls.lock().unwrap().push(call.clone());
            return Ok(match self.gh.get(&call) {
                Some(out) => Ran {
                    code: 0,
                    stdout: out.clone(),
                    stderr: String::new(),
                },
                None => Ran {
                    code: 1,
                    stdout: String::new(),
                    stderr: "no pull requests found".into(),
                },
            });
        }
        SystemRunner::default().run(program, args, cwd)
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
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

fn commit(dir: &Path, file: &str, subject: &str) {
    std::fs::write(dir.join(file), subject).unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "--quiet", "-m", subject]);
}

/// A Space whose `_config.md` maps project `app` to `~/git/app` (a fresh
/// repo on `main`) with `base` and `flow`, and the ticket `ticket` (its
/// frontmatter lines) at `projects/app/plans/p/tickets/TICK-001-a.md`.
fn setup(base: &str, flow: &str, ticket: &str) -> (TempSpace, std::path::PathBuf) {
    let env = TempSpace::new();
    let repo = env.home().join("git/app");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    commit(&repo, "readme", "Start");
    env.put(
        "_config.md",
        &format!(
            "# Project map\n\n| Repo path | Slug | Base branch | Flow | Notes |\n|---|---|---|---|---|\n| ~/git/app | app | {base} | {flow} | |\n"
        ),
    );
    env.put(
        "projects/app/plans/p/plan.md",
        "---\ntype: plan\n---\n# P\n",
    );
    env.put(
        "projects/app/plans/p/tickets/TICK-001-a.md",
        &format!("---\ntype: ticket\nid: TICK-001\n{ticket}---\n# TICK-001: A\n"),
    );
    (env, repo)
}

const TICKET: &str = "projects/app/plans/p/tickets/TICK-001-a.md";

#[test]
fn project_map_flow() {
    let map = block("project-map-flow", "Input");
    let slate = project_row(&map, "slate").unwrap();
    assert_eq!(slate.repo, "~/git/slate");
    assert_eq!(slate.base.as_deref(), Some("main"));
    assert_eq!(slate.flow, Flow::Trunk);
    let aeris = project_row(&map, "aeris").unwrap();
    assert_eq!(aeris.base, None);
    assert_eq!(aeris.flow, Flow::Stacked);
    assert!(project_row(&map, "other").is_none());
}

#[test]
fn project_map_code_review() {
    let map = block("project-map-code-review", "Input");
    let read = |map: &str, slug: &str| {
        let row = project_row(map, slug).unwrap();
        (row.review_gate, row.code_review)
    };
    assert_eq!(read(&map, "slate"), (false, true));
    assert_eq!(read(&map, "aeris"), (true, false));
    assert_eq!(read(&map, "budget"), (true, false));

    // Whichever of the two comes first, and with either one alone.
    let before = "| Repo path | Slug | Code review | Review gate |\n|---|---|---|---|\n| ~/a | a | on | off |\n| ~/b | b | off | on |\n";
    assert_eq!(read(before, "a"), (false, true));
    assert_eq!(read(before, "b"), (true, false));
    let alone = "| Repo path | Slug | `Code Review` |\n|---|---|---|\n| ~/a | a | `ON` |\n| ~/b | b | off |\n";
    assert_eq!(read(alone, "a"), (true, true));
    assert_eq!(read(alone, "b"), (true, false));
    let gate = "| Repo path | Slug | Review |\n|---|---|---|\n| ~/a | a | off |\n";
    assert_eq!(read(gate, "a"), (false, false));
}

#[test]
fn the_project_map_is_the_first_table_with_repo_and_slug_columns() {
    let map = "# Owners\n\n| Who | Owns |\n|---|---|\n| me | slate |\n\n# Project map\n\n\
| Repo path | Slug | Base branch | Flow |\n|---|---|---|---|\n| ~/git/slate | `slate` | main | trunk |\n";

    let slate = project_row(map, "slate").unwrap();

    assert_eq!(slate.repo, "~/git/slate");
    assert_eq!(slate.flow, Flow::Trunk);
}

#[test]
fn a_trunk_ticket_shows_its_commits_on_main_by_their_prefix_and_gh_is_never_asked() {
    let (env, repo) = setup("main", "trunk", "branch: main\n");
    commit(&repo, "a", "TICK-001: schema");
    commit(&repo, "b", "TICK-002: other");
    commit(&repo, "c", "Fix the TICK-001: thing");
    commit(&repo, "d", "TICK-001: more");
    commit(&repo, "e", "TICK-0011: not this one");
    std::fs::write(repo.join("scratch"), "x").unwrap();
    let space = env.spaces().default_space().clone();
    let gh = FakeGh::default();

    let s = space
        .repo_status(TICKET, &env.home(), &gh)
        .unwrap()
        .unwrap();
    assert_eq!(s.flow, Flow::Trunk);
    assert_eq!(s.base, "main");
    assert_eq!(s.branch.as_deref(), Some("main"));
    assert!(s.checked_out);
    assert_eq!(s.dirty, 1);
    let subjects: Vec<&str> = s.commits.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(subjects, ["TICK-001: more", "TICK-001: schema"]);
    assert_eq!(s.last_commit.as_ref().unwrap().subject, "TICK-001: more");
    assert_eq!(s.last_commit.as_ref().unwrap().short.len(), 7);
    assert!(s.pr.is_none());
    assert!(gh.calls.lock().unwrap().is_empty());
}

const PR_FIELDS: &str = "pr view feat/a --json number,state,url,isDraft,statusCheckRollup";

#[test]
fn a_stacked_ticket_shows_its_branch_ahead_behind_dirty_last_commit_and_its_pr() {
    let (env, repo) = setup("main", "stacked", "branch: feat/a\n");
    git(&repo, &["checkout", "--quiet", "-b", "feat/a"]);
    commit(&repo, "a", "TICK-001: one");
    commit(&repo, "b", "TICK-001: two");
    git(&repo, &["checkout", "--quiet", "main"]);
    commit(&repo, "c", "On main");
    git(&repo, &["checkout", "--quiet", "feat/a"]);
    std::fs::write(repo.join("a"), "changed").unwrap();
    let space = env.spaces().default_space().clone();
    let gh = FakeGh {
        gh: HashMap::from([(
            PR_FIELDS.to_string(),
            r#"{"number":12,"state":"OPEN","url":"https://github.com/o/app/pull/12","isDraft":false,
               "statusCheckRollup":[{"__typename":"CheckRun","status":"COMPLETED","conclusion":"SUCCESS"},
                                    {"__typename":"CheckRun","status":"COMPLETED","conclusion":"FAILURE"},
                                    {"__typename":"StatusContext","state":"PENDING"}]}"#
                .to_string(),
        )]),
        ..FakeGh::default()
    };

    let s = space
        .repo_status(TICKET, &env.home(), &gh)
        .unwrap()
        .unwrap();
    assert_eq!(s.flow, Flow::Stacked);
    assert_eq!(s.branch.as_deref(), Some("feat/a"));
    assert!(s.exists);
    assert!(s.checked_out);
    assert_eq!((s.ahead, s.behind, s.dirty), (2, 1, 1));
    assert_eq!(s.last_commit.as_ref().unwrap().subject, "TICK-001: two");
    let pr = s.pr.unwrap();
    assert_eq!(pr.number, 12);
    assert_eq!(pr.state, PrState::Open);
    assert_eq!(pr.url, "https://github.com/o/app/pull/12");
    assert_eq!(pr.checks, Checks::Failing);
    assert_eq!(*gh.calls.lock().unwrap(), [PR_FIELDS]);

    // Another branch checked out: its files aren't this ticket's.
    git(&repo, &["checkout", "--quiet", "-f", "main"]);
    std::fs::write(repo.join("scratch"), "x").unwrap();
    let s = space
        .repo_status(TICKET, &env.home(), &gh)
        .unwrap()
        .unwrap();
    assert!(!s.checked_out);
    assert_eq!(s.dirty, 0);
}

#[test]
fn pr_states_and_checks_read_from_gh() {
    let cases = [
        (
            r#"{"number":3,"state":"OPEN","url":"u","isDraft":true,"statusCheckRollup":[]}"#,
            PrState::Draft,
            Checks::None,
        ),
        (
            r#"{"number":3,"state":"MERGED","url":"u","isDraft":false,"statusCheckRollup":[{"status":"COMPLETED","conclusion":"SUCCESS"},{"status":"COMPLETED","conclusion":"SKIPPED"},{"state":"SUCCESS"}]}"#,
            PrState::Merged,
            Checks::Passing,
        ),
        (
            r#"{"number":3,"state":"CLOSED","url":"u","isDraft":false,"statusCheckRollup":[{"status":"IN_PROGRESS","conclusion":""},{"status":"COMPLETED","conclusion":"SUCCESS"}]}"#,
            PrState::Closed,
            Checks::Pending,
        ),
    ];
    for (json, state, checks) in cases {
        let (env, repo) = setup("main", "", "branch: feat/a\n");
        git(&repo, &["branch", "feat/a"]);
        let space = env.spaces().default_space().clone();
        let gh = FakeGh {
            gh: HashMap::from([(PR_FIELDS.to_string(), json.to_string())]),
            ..FakeGh::default()
        };
        let pr = space
            .repo_status(TICKET, &env.home(), &gh)
            .unwrap()
            .unwrap()
            .pr
            .unwrap();
        assert_eq!((pr.state, pr.checks), (state, checks), "{json}");
    }
}

#[test]
fn a_branch_without_a_pr_or_not_made_yet_and_gh_missing_are_no_pr() {
    let (env, repo) = setup("", "", "branch: feat/a\n");
    let space = env.spaces().default_space().clone();
    let gh = FakeGh::default();

    // Not made yet: no git counts and gh isn't asked.
    let s = space
        .repo_status(TICKET, &env.home(), &gh)
        .unwrap()
        .unwrap();
    assert_eq!(s.base, "main");
    assert!(!s.exists);
    assert_eq!((s.ahead, s.behind), (0, 0));
    assert!(s.last_commit.is_none());
    assert!(gh.calls.lock().unwrap().is_empty());

    // Made, but gh finds no PR.
    git(&repo, &["branch", "feat/a"]);
    let s = space
        .repo_status(TICKET, &env.home(), &gh)
        .unwrap()
        .unwrap();
    assert!(s.exists);
    assert!(s.pr.is_none());
    assert_eq!(gh.calls.lock().unwrap().len(), 1);

    // gh not installed.
    struct NoGh;
    impl CommandRunner for NoGh {
        fn run(&self, program: &str, args: &[&str], cwd: &Path) -> Result<Ran, String> {
            if program == "gh" {
                return Err("`gh` isn't installed".into());
            }
            SystemRunner::default().run(program, args, cwd)
        }
    }
    let s = space
        .repo_status(TICKET, &env.home(), &NoGh)
        .unwrap()
        .unwrap();
    assert!(s.pr.is_none());
}

#[test]
fn no_repo_status_without_a_project_row_a_repo_folder_or_for_a_page_that_isnt_a_ticket() {
    let (env, _repo) = setup("main", "trunk", "");
    let space = env.spaces().default_space().clone();
    let gh = FakeGh::default();

    assert!(
        space
            .repo_status("projects/app/plans/p/plan.md", &env.home(), &gh)
            .unwrap()
            .is_none()
    );

    env.put(
        "projects/other/plans/p/tickets/TICK-001-a.md",
        "---\ntype: ticket\n---\n# A\n",
    );
    assert!(
        space
            .repo_status(
                "projects/other/plans/p/tickets/TICK-001-a.md",
                &env.home(),
                &gh
            )
            .unwrap()
            .is_none()
    );

    std::fs::remove_dir_all(env.home().join("git/app")).unwrap();
    assert!(
        space
            .repo_status(TICKET, &env.home(), &gh)
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_repo_folder_that_isnt_a_repository_is_an_error() {
    let (env, repo) = setup("main", "trunk", "");
    std::fs::remove_dir_all(repo.join(".git")).unwrap();
    let space = env.spaces().default_space().clone();
    let err = space
        .repo_status(TICKET, &env.home(), &FakeGh::default())
        .unwrap_err();
    assert!(err.to_string().contains("git"), "{err}");
}
