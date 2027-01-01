//! Starting a run on the computer it was sent to: the prompt that names no
//! path, and `start`, which waits for the ticket and says where things are.

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use slate_core::history::By;
use slate_core::repo_status::Flow;
use slate_core::spaces::Space;
use slate_core::start_run::{StartRun, StartRunError, Started};
use support::TempSpace;

const TICKET: &str = "projects/shop/plans/pay/tickets/TICK-021-t.md";
const LINK: &str = "slate://page/k3f9x2qa";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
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

fn ticket(front: &str) -> String {
    format!("---\ntype: ticket\nid: TICK-021\nuid: k3f9x2qa\n{front}---\n# TICK-021: Pay\n")
}

/// `laptop`, and `server`, a clone where slate syncs with no app, both
/// without the ticket yet. The server has slate's skills.
fn computers(sync_without_app: bool) -> (TempSpace, Space) {
    let env = TempSpace::with(&["laptop", "server"]);
    let url = env.root().join("remote.git").display().to_string();
    git(
        env.root(),
        &["init", "--quiet", "--bare", "-b", "main", &url],
    );
    env.put(
        "_config.md",
        "| Project | Slug | Repo path | Base branch | Flow |\n| --- | --- | --- | --- | --- |\n| Shop | shop | ~/git/personal/shop | develop | trunk |\n",
    );
    git(&env.dir(), &["init", "--quiet", "-b", "main"]);
    git(&env.dir(), &["remote", "add", "origin", &url]);
    let laptop = env.spaces().get(Some("laptop")).unwrap().clone();
    laptop
        .commit_pages(&["_config.md".to_string()], By::You)
        .unwrap();
    laptop.sync().unwrap();
    std::fs::remove_dir(env.dir_of("server")).unwrap();
    git(env.root(), &["clone", "--quiet", &url, "server"]);
    // What this test asks is asked on the server, which has only its Space.
    let folder = env.dir_of("server").display().to_string();
    let folder = folder.replace('\\', "\\\\");
    std::fs::write(
        env.config_dir().join("config.toml"),
        format!(
            "[history]\nauto_sync_spaces = [\"server\"]\nsync_without_app = {sync_without_app}\n\n[[space]]\nname = \"server\"\npath = \"{folder}\"\n"
        ),
    )
    .unwrap();
    let skill = support::data_root(&env.home()).join(".plugin/skills/build");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "# Build\n").unwrap();
    (env, laptop)
}

/// The laptop's ticket with `front`, sent. The commit.
fn send(env: &TempSpace, laptop: &Space, front: &str) -> String {
    env.put(TICKET, &ticket(front));
    let commit = laptop
        .commit_pages(&[TICKET.to_string()], By::You)
        .unwrap()
        .unwrap();
    laptop.sync().unwrap();
    commit.hash
}

fn build(commit: Option<&str>, claim: Option<&str>) -> StartRun {
    StartRun {
        page: LINK.into(),
        step: "build".into(),
        commit: commit.map(str::to_string),
        claim: claim.map(str::to_string),
    }
}

fn start(env: &TempSpace, run: &StartRun, wait: Duration) -> Result<Started, StartRunError> {
    run.start(&env.config(), wait, || false)
}

const LONG: Duration = Duration::from_secs(30);
const SHORT: Duration = Duration::from_millis(1500);

#[test]
fn the_prompt_names_no_path_of_the_computer_it_was_made_on() {
    assert_eq!(
        build(Some("a1b2c3d4"), Some("x7k2m9pq")).prompt(),
        "You are starting a slate step. First call slate's tool `start_run` with\n\
         {\"page\":\"slate://page/k3f9x2qa\",\"step\":\"build\",\"commit\":\"a1b2c3d4\",\"claim\":\"x7k2m9pq\"}.\n\
         Then read the skill file it names and follow it with the argument it gives.\n\
         If you have no such tool, or it returns an error, change nothing: reply with the error and stop."
    );
    assert!(
        build(None, None)
            .prompt()
            .contains("{\"page\":\"slate://page/k3f9x2qa\",\"step\":\"build\"}.")
    );
}

#[test]
fn it_fetches_the_ticket_and_says_where_things_are_here() {
    let (env, laptop) = computers(true);
    let commit = send(
        &env,
        &laptop,
        "status: doing\nbuilding: Laptop of T x7k2m9pq\n",
    );

    let started = start(&env, &build(Some(&commit), Some("x7k2m9pq")), LONG).unwrap();

    let server = env.dir_of("server");
    assert_eq!(
        started,
        Started {
            space: "server".into(),
            folder: server.clone(),
            path: TICKET.into(),
            skill: support::data_root(&env.home()).join(".plugin/skills/build/SKILL.md"),
            argument: server.join(TICKET),
            project: Some("shop".into()),
            repo: None,
            base_branch: Some("develop".into()),
            flow: Some(Flow::Trunk),
            version: env!("CARGO_PKG_VERSION"),
        }
    );
    assert_eq!(git(&server, &["status", "--porcelain"]), "", "read only");
}

#[test]
fn the_repo_is_where_this_computer_has_it_not_where_the_map_says() {
    let (env, laptop) = computers(true);
    send(&env, &laptop, "status: todo\n");
    let repo = |env: &TempSpace| start(env, &build(None, None), LONG).unwrap().repo;
    let mapped = env.home().join("git/personal/shop");
    std::fs::create_dir_all(&mapped).unwrap();
    assert_eq!(repo(&env), Some(mapped));

    let here = env.home().join("git/shop");
    std::fs::create_dir_all(&here).unwrap();
    let config = env.config_dir().join("config.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    std::fs::write(&config, text + "\n[space.repos]\nshop = \"~/git/shop\"\n").unwrap();
    assert_eq!(repo(&env), Some(here));
}

#[test]
fn a_ticket_with_no_project_of_its_own_has_its_plans() {
    let (env, laptop) = computers(true);
    let ticket_path = "plans/pay/tickets/TICK-021-t.md";
    env.put(
        "plans/pay/plan.md",
        "---\ntype: plan\nproject: shop\n---\n# Pay\n",
    );
    env.put(ticket_path, &ticket("status: todo\n"));
    laptop
        .commit_pages(
            &["plans/pay/plan.md".to_string(), ticket_path.to_string()],
            By::You,
        )
        .unwrap();
    laptop.sync().unwrap();

    let started = start(&env, &build(None, None), LONG).unwrap();

    assert_eq!(started.project.as_deref(), Some("shop"));
    assert_eq!(started.base_branch.as_deref(), Some("develop"));
}

#[test]
fn with_no_commit_named_it_still_looks_for_the_newest_once() {
    let (env, laptop) = computers(true);
    send(&env, &laptop, "status: todo\n");
    start(&env, &build(None, None), LONG).unwrap();
    send(&env, &laptop, "status: doing\nbuilding: Laptop abc\n");

    start(&env, &build(None, Some("abc")), LONG).unwrap();
}

#[test]
fn a_ticket_that_arrives_late_is_waited_for() {
    let (env, laptop) = computers(true);
    env.put(TICKET, &ticket("status: todo\n"));
    let commit = laptop
        .commit_pages(&[TICKET.to_string()], By::You)
        .unwrap()
        .unwrap();
    let late = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(1));
        laptop.sync().unwrap();
    });

    let started = start(&env, &build(Some(&commit.hash), None), LONG).unwrap();

    late.join().unwrap();
    assert_eq!(started.path, TICKET);
}

#[test]
fn one_that_never_arrives_is_given_up_changing_nothing() {
    let (env, laptop) = computers(true);
    send(&env, &laptop, "status: todo\n");
    let never = "0123456789012345678901234567890123456789";

    let err = start(&env, &build(Some(never), None), SHORT)
        .unwrap_err()
        .to_string();

    assert_eq!(
        err,
        "The newest notes haven't arrived: `server` on this computer doesn't have commit 0123456. \
         Change nothing: reply with this error and stop."
    );
}

#[test]
fn a_remote_that_cant_be_reached_is_said() {
    let (env, _laptop) = computers(true);
    std::fs::rename(env.root().join("remote.git"), env.root().join("away.git")).unwrap();

    let err = start(&env, &build(Some("0123456"), None), SHORT)
        .unwrap_err()
        .to_string();

    assert!(
        err.starts_with(
            "No Space on this computer has the Page slate://page/k3f9x2qa (Spaces here: server)."
        ),
        "{err}"
    );
    assert!(
        err.contains("The last sync said: git fetch --quiet failed"),
        "{err}"
    );
    assert!(err.ends_with("Change nothing: reply with this error and stop."));
}

#[test]
fn where_the_app_syncs_no_remote_is_asked_and_the_app_is_waited_for() {
    let (env, laptop) = computers(false);
    let commit = send(&env, &laptop, "status: todo\n");
    let server = env.spaces().get(Some("server")).unwrap().clone();

    let err = start(&env, &build(Some(&commit), None), SHORT)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("slate doesn't sync by itself here: open slate and sync the Space."),
        "{err}"
    );
    assert!(!env.dir_of("server").join(".git/FETCH_HEAD").exists());

    let app = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(1));
        server.sync().unwrap();
    });
    start(&env, &build(Some(&commit), None), LONG).unwrap();
    app.join().unwrap();
}

#[test]
fn another_runs_claim_or_none_refuses_at_once() {
    let (env, laptop) = computers(true);
    let commit = send(&env, &laptop, "status: doing\nbuilding: Desk other123\n");
    let begun = Instant::now();

    let other = start(&env, &build(Some(&commit), Some("mine1234")), LONG).unwrap_err();
    let commit = send(&env, &laptop, "status: todo\nbuilding: Desk mine1234\n");
    let gone = start(&env, &build(Some(&commit), Some("mine1234")), LONG).unwrap_err();

    assert!(begun.elapsed() < LONG);
    assert!(
        other.to_string().starts_with(&format!(
            "{TICKET} is being built by another run now, on Desk."
        )),
        "{other}"
    );
    // A claim counts only while the ticket is Doing.
    assert!(
        gone.to_string()
            .starts_with(&format!("{TICKET} is no longer claimed for this run.")),
        "{gone}"
    );
}

#[test]
fn what_isnt_a_step_a_commit_or_a_page_is_refused() {
    let (env, laptop) = computers(true);
    let commit = send(&env, &laptop, "status: todo\n");
    let refused = |run: StartRun| start(&env, &run, LONG).unwrap_err().to_string();

    let step = refused(StartRun {
        step: "deploy".into(),
        ..build(None, None)
    });
    let hash = refused(StartRun {
        commit: Some("--all".into()),
        ..build(None, None)
    });

    assert!(step.starts_with("There is no step `deploy`: "), "{step}");
    // The Page isn't here before the first sync, so that comes first.
    assert!(hash.starts_with("`--all` isn't a commit hash."), "{hash}");
    std::fs::remove_dir_all(support::data_root(&env.home()).join(".plugin")).unwrap();
    let skill = refused(build(Some(&commit), None));
    assert!(
        skill.starts_with("slate's `build` skill isn't on this computer: run `slate connect`"),
        "{skill}"
    );
}

#[test]
fn a_wait_ends_when_nobody_waits_any_more() {
    let (env, laptop) = computers(true);
    send(&env, &laptop, "status: todo\n");
    let begun = Instant::now();

    build(Some("0123456"), None)
        .start(&env.config(), LONG, || true)
        .unwrap_err();

    assert!(begun.elapsed() < Duration::from_secs(10));
}
