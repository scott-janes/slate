//! Two computers, one ticket: the claim (`building:`) that one of them wins
//! on the remote, taken in here without ever leaving a Space in conflict.

#[path = "../support/mod.rs"]
mod support;

mod faults;

use std::path::Path;
use std::time::Duration;

use jiff::civil::Date;
use slate_core::claim::{Claim, Claimed, Made, Past, Refused, computer_name};
use slate_core::format::Document;
use slate_core::history::By;
use slate_core::page_cards::{Column, PageCard, PageEdit};
use slate_core::pages::Author;
use slate_core::settings::History;
use slate_core::spaces::Space;
use support::{TempSpace, block};

const PLAN: &str = "plans/pay/plan.md";
const T1: &str = "plans/pay/tickets/TICK-001-t.md";
const T2: &str = "plans/pay/tickets/TICK-002-t.md";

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

fn day() -> Date {
    "2026-01-16".parse().unwrap()
}

fn ticket(n: u32) -> String {
    format!(
        "---\ntype: ticket\nid: TICK-00{n}\nstatus: todo\n---\n# TICK-00{n}: T{n}\n\nWhat to do.\n\nAnd how.\n"
    )
}

/// The Spaces `laptop` and `desk` on two computers called Laptop and Desk
/// (each with a config of its own), at `inside` in clones of one remote:
/// a plan with two free tickets.
struct Two {
    env: TempSpace,
    laptop: Space,
    desk: Space,
}

fn two() -> Two {
    // As slate clones: git for Windows is set to write CRLF.
    two_at("", &["-c", "core.autocrlf=false"])
}

fn two_at(inside: &str, desk_clone: &[&str]) -> Two {
    let env = TempSpace::with(&["laptop", "desk"]);
    let url = env.root().join("remote.git").display().to_string();
    git(
        env.root(),
        &["init", "--quiet", "--bare", "-b", "main", &url],
    );
    let at = |name: &str| env.dir_of(name).join(inside);
    git(&env.dir(), &["init", "--quiet", "-b", "main"]);
    git(&env.dir(), &["remote", "add", "origin", &url]);
    let put = |path: &str, text: &str| {
        let file = at("laptop").join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    put(
        PLAN,
        "---\ntype: plan\nstatus: todo\nstage: specced\n---\n# Pay\n",
    );
    put(T1, &ticket(1));
    put(T2, &ticket(2));
    git(&env.dir(), &["add", "-A"]);
    git(&env.dir(), &["commit", "--quiet", "-m", "start"]);
    git(&env.dir(), &["push", "--quiet", "-u", "origin", "main"]);
    std::fs::remove_dir(env.dir_of("desk")).unwrap();
    let clone = [desk_clone, &["clone", "--quiet", &url, "desk"]].concat();
    let out = std::process::Command::new("git")
        .args(clone)
        .current_dir(env.root())
        .output()
        .unwrap();
    assert!(out.status.success());
    let (laptop, desk) = (
        space_on(&env, "laptop", &at("laptop"), "Laptop"),
        space_on(&env, "desk", &at("desk"), "Desk"),
    );
    Two { env, laptop, desk }
}

/// The Space `name` in `folder`, on a computer called `computer`.
fn space_on(env: &TempSpace, name: &str, folder: &Path, computer: &str) -> Space {
    let dir = env.root().join(format!("config-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let folder = folder.display().to_string().replace('\\', "\\\\");
    std::fs::write(
        dir.join("config.toml"),
        format!("[agents]\ncomputer = \"{computer}\"\n\n[[space]]\nname = \"{name}\"\npath = \"{folder}\"\n"),
    )
    .unwrap();
    let config = slate_core::spaces::SpacesConfig::new(dir, env.home());
    config.load().unwrap().default_space().clone()
}

fn synced() -> History {
    History {
        auto_sync_spaces: vec!["laptop".into(), "desk".into()],
        ..History::default()
    }
}

fn claim(space: &Space, path: &str, past: Past) -> Result<Claimed, Refused> {
    space.claim(path, past, &synced(), day(), Duration::from_secs(30))
}

fn made(claimed: Result<Claimed, Refused>) -> Made {
    match claimed {
        Ok(Claimed::Made(made)) => *made,
        other => panic!("not made: {other:?}"),
    }
}

fn read(space: &Space, path: &str) -> String {
    std::fs::read_to_string(space.path().join(path)).unwrap()
}

fn write(space: &Space, path: &str, text: &str) {
    std::fs::write(space.path().join(path), text).unwrap();
}

fn commit(space: &Space, path: &str) {
    space
        .commit_pages(&[path.to_string()], By::You)
        .unwrap()
        .unwrap();
}

fn claim_on(space: &Space, path: &str) -> Option<Claim> {
    Claim::of(path, &Document::parse(read(space, path)))
}

#[test]
fn a_ticket_is_claimed_for_all_as_the_format_says() {
    let two = two();
    let before = block("claim-made", "Before");
    write(&two.laptop, T1, &before);
    commit(&two.laptop, T1);

    let made = made(claim(&two.laptop, T1, Past::Nothing));

    let after = block("claim-made", "After").replace("k3f9x2qa", &made.claim.id);
    assert_eq!(read(&two.laptop, T1), after);
    assert_eq!(made.written.as_ref().unwrap().text(), after);
    assert_eq!(two.laptop.ahead_behind().unwrap(), (0, 0));
    assert_eq!(git(two.laptop.path(), &["status", "--porcelain"]), "");
    assert_eq!(
        git(two.laptop.path(), &["log", "-1", "--format=%H %s"]).trim(),
        format!("{} slate: TICK-001 is being built on Laptop", made.commit)
    );
    two.desk.sync().unwrap();
    assert_eq!(claim_on(&two.desk, T1), Some(made.claim));
}

#[test]
fn of_two_computers_racing_for_one_ticket_one_gets_it() {
    for _ in 0..3 {
        let two = two();
        let (a, b) = std::thread::scope(|s| {
            let a = s.spawn(|| claim(&two.laptop, T1, Past::Nothing));
            let b = s.spawn(|| claim(&two.desk, T1, Past::Nothing));
            (a.join().unwrap(), b.join().unwrap())
        });

        let (won, lost, winner, loser, name) = match (&a, &b) {
            (Ok(Claimed::Made(m)), Err(e)) => (m, e, &two.laptop, &two.desk, "Laptop"),
            (Err(e), Ok(Claimed::Made(m))) => (m, e, &two.desk, &two.laptop, "Desk"),
            other => panic!("one, not {other:?}"),
        };
        assert_eq!(
            lost.to_string(),
            format!("TICK-001 is already being built on {name}")
        );
        winner.sync().unwrap();
        loser.sync().unwrap();
        assert_eq!(claim_on(loser, T1), Some(won.claim.clone()));
        assert_eq!(loser.ahead_behind().unwrap(), (0, 0));
    }
}

#[test]
fn of_two_tickets_of_a_plan_one_starts_unless_each_has_its_worktree() {
    let two = two();
    let (a, b) = std::thread::scope(|s| {
        let a = s.spawn(|| claim(&two.laptop, T1, Past::Nothing));
        let b = s.spawn(|| claim(&two.desk, T2, Past::Nothing));
        (a.join().unwrap(), b.join().unwrap())
    });
    let (desk_lost, refused) = match (a, b) {
        (Ok(Claimed::Made(_)), Err(e)) => (true, e.to_string()),
        (Err(e), Ok(Claimed::Made(_))) => (false, e.to_string()),
        other => panic!("one, not {other:?}"),
    };
    let (space, path) = if desk_lost {
        assert_eq!(refused, "TICK-001 is being built on Laptop");
        (&two.desk, T2)
    } else {
        assert_eq!(refused, "TICK-002 is being built on Desk");
        (&two.laptop, T1)
    };

    made(claim(space, path, Past::Others));
}

#[test]
fn changes_to_a_built_ticket_go_past_the_plans_others_but_not_another_computer() {
    let two = two();
    let built = ticket(2).replace(
        "status: todo",
        "status: awaiting-you\nblocked_by: [TICK-001]",
    );
    write(&two.laptop, T2, &built);
    commit(&two.laptop, T2);
    two.laptop.sync().unwrap();
    made(claim(&two.laptop, T1, Past::Nothing));
    two.desk.sync().unwrap();

    // What it depends on is being changed again.
    claim(&two.desk, T2, Past::Others).unwrap_err();
    made(claim(&two.desk, T2, Past::Plan));

    assert_eq!(
        claim(&two.laptop, T2, Past::Plan).unwrap_err().to_string(),
        "TICK-002 is already being built on Desk"
    );
}

#[test]
fn build_anyway_replaces_another_computers_claim() {
    let two = two();
    let first = made(claim(&two.desk, T1, Past::Nothing));

    let refused = claim(&two.laptop, T1, Past::Others).unwrap_err();
    let second = made(claim(&two.laptop, T1, Past::Anything));

    assert_eq!(
        refused.to_string(),
        "TICK-001 is already being built on Desk"
    );
    two.desk.sync().unwrap();
    assert_eq!(claim_on(&two.desk, T1), Some(second.claim));
    // The first run's end takes nothing from the second.
    assert_eq!(
        two.desk.unclaim(&first, Duration::from_secs(30)).unwrap(),
        None
    );
    assert!(claim_on(&two.desk, T1).is_some());
}

#[test]
fn a_run_that_didnt_start_gives_the_ticket_back() {
    let two = two();
    let made = made(claim(&two.laptop, T1, Past::Nothing));

    let written = two
        .laptop
        .unclaim(&made, Duration::from_secs(30))
        .unwrap()
        .unwrap();

    assert_eq!(written.text(), ticket(1));
    assert_eq!(read(&two.laptop, T1), ticket(1));
    two.desk.sync().unwrap();
    assert_eq!(read(&two.desk, T1), ticket(1));
}

#[test]
fn giving_it_back_keeps_what_was_written_meanwhile_and_works_offline() {
    let two = two();
    let made = made(claim(&two.laptop, T1, Past::Nothing));
    let more = read(&two.laptop, T1).replace("And how.", "And how: so.");
    write(&two.laptop, T1, &more);
    let away = two.env.root().join("away.git");
    std::fs::rename(two.env.root().join("remote.git"), &away).unwrap();

    two.laptop
        .unclaim(&made, Duration::from_secs(5))
        .unwrap()
        .unwrap();

    let given_back = ticket(1).replace("And how.", "And how: so.");
    assert_eq!(read(&two.laptop, T1), given_back);
    std::fs::rename(&away, two.env.root().join("remote.git")).unwrap();
    commit(&two.laptop, T1);
    two.laptop.sync().unwrap();
    two.desk.sync().unwrap();
    assert_eq!(read(&two.desk, T1), given_back);
}

#[test]
fn offline_a_run_starts_unclaimed_and_the_next_sync_is_no_conflict() {
    let two = two();
    let away = two.env.root().join("away.git");
    std::fs::rename(two.env.root().join("remote.git"), &away).unwrap();
    let offline = claim(&two.laptop, T1, Past::Nothing).unwrap();
    let Claimed::Unchecked(why) = offline else {
        panic!("{offline:?}")
    };
    assert!(
        why.starts_with("Couldn't check your other computers"),
        "{why}"
    );
    assert_eq!(read(&two.laptop, T1), ticket(1), "nothing changed");
    // Its agent moves the ticket and writes on it, while Desk claims it.
    let doing = PageEdit {
        column: Some(Column::Doing),
        ..PageEdit::default()
    };
    let yesterday = "2026-01-15".parse().unwrap();
    two.laptop
        .set_page(T1, &doing, Author::User, yesterday)
        .unwrap();
    let more = read(&two.laptop, T1).replace("And how.", "And how: so.");
    write(&two.laptop, T1, &more);
    commit(&two.laptop, T1);
    std::fs::rename(&away, two.env.root().join("remote.git")).unwrap();
    let desk = made(claim(&two.desk, T1, Past::Nothing));

    two.laptop.sync().unwrap();

    assert_eq!(claim_on(&two.laptop, T1), Some(desk.claim));
    assert!(read(&two.laptop, T1).contains("And how: so."));
    two.desk.sync().unwrap();
    assert_eq!(read(&two.desk, T1), read(&two.laptop, T1));
}

#[test]
fn a_ticket_that_moved_on_wins_over_a_claim() {
    let two = two();
    let done = PageEdit {
        column: Some(Column::AwaitingYou),
        ..PageEdit::default()
    };
    two.laptop.set_page(T1, &done, Author::User, day()).unwrap();
    commit(&two.laptop, T1);
    made(claim(&two.desk, T1, Past::Nothing));

    two.laptop.sync().unwrap();

    let text = read(&two.laptop, T1);
    assert!(text.contains("status: awaiting-you\n"), "{text}");
    assert!(!text.contains("building:"), "{text}");
}

#[test]
fn a_conflict_no_claim_is_in_is_still_the_users() {
    let two = two();
    for (space, column) in [
        (&two.desk, Column::Blocked),
        (&two.laptop, Column::AwaitingYou),
    ] {
        let to = PageEdit {
            column: Some(column),
            ..PageEdit::default()
        };
        space.set_page(T1, &to, Author::User, day()).unwrap();
        commit(space, T1);
    }
    two.desk.sync().unwrap();
    let err = two.laptop.sync().unwrap_err().to_string();
    assert!(
        err.contains("changed in the same place here and on another computer"),
        "{err}"
    );
}

#[test]
fn what_isnt_committed_here_stays_so_and_no_sync_is_held_up() {
    let two = two();
    // With auto-commit off this may stay so for days. It is right beside
    // the lines a claim changes.
    let mine = ticket(1)
        .replace("status: todo\n", "status: todo\npriority: 1\n")
        .replace("And how.", "And how: so.");
    write(&two.laptop, T1, &mine);
    write(&two.laptop, "loose.md", "# Loose\n");

    let made = made(claim(&two.laptop, T1, Past::Nothing));

    let text = read(&two.laptop, T1);
    assert!(text.contains("priority: 1\n") && text.contains("And how: so."));
    assert_eq!(claim_on(&two.laptop, T1), Some(made.claim.clone()));
    assert_eq!(
        git(
            two.laptop.path(),
            &["status", "--porcelain", "--untracked-files=all"]
        ),
        format!(" M {T1}\n?? loose.md\n")
    );
    write(&two.desk, T2, &ticket(2).replace("And how.", "Or not."));
    commit(&two.desk, T2);
    two.desk.sync().unwrap();
    two.laptop.sync().unwrap();
    assert!(read(&two.laptop, T2).contains("Or not."));
    // The server has the claim and not the edit.
    assert!(!read(&two.desk, T1).contains("priority"));

    let back = two
        .laptop
        .unclaim(&made, Duration::from_secs(30))
        .unwrap()
        .unwrap();
    assert_eq!(Document::parse(back.text()).value("status"), Some("todo"));
    assert!(back.text().contains("priority: 1\n") && back.text().contains("And how: so."));
}

#[test]
fn a_staged_edit_isnt_touched() {
    let two = two();
    write(&two.laptop, T1, &ticket(1).replace("And how.", "Staged."));
    git(two.laptop.path(), &["add", "--", T1]);

    let claimed = claim(&two.laptop, T1, Past::Nothing).unwrap();

    let Claimed::Unchecked(why) = claimed else {
        panic!("{claimed:?}")
    };
    assert!(why.contains("you have staged a change"), "{why}");
    assert!(git(two.laptop.path(), &["diff", "--cached"]).contains("Staged."));
}

#[test]
fn commits_here_and_there_since_the_last_sync_go_first() {
    let two = two();
    write(&two.desk, T2, &ticket(2).replace("And how.", "Or not."));
    commit(&two.desk, T2);
    two.desk.sync().unwrap();
    write(&two.laptop, T1, &ticket(1).replace("And how.", "Mine."));
    commit(&two.laptop, T1);

    made(claim(&two.laptop, T1, Past::Nothing));

    two.desk.sync().unwrap();
    assert!(read(&two.desk, T1).contains("Mine."));
    assert!(claim_on(&two.desk, T1).is_some());
    assert!(read(&two.laptop, T2).contains("Or not."));
}

#[test]
fn in_a_bigger_repository_no_claim_is_made() {
    let two = two_at("notes", &[]);
    let before = git(two.laptop.path(), &["rev-parse", "HEAD", "@{upstream}"]);

    let claimed = claim(&two.laptop, T1, Past::Nothing).unwrap();

    assert_eq!(
        claimed,
        Claimed::Unchecked(
            "Couldn't check your other computers: this Space is in a bigger repository, which slate doesn't merge".into()
        )
    );
    assert_eq!(read(&two.laptop, T1), ticket(1));
    assert_eq!(
        git(two.laptop.path(), &["rev-parse", "HEAD", "@{upstream}"]),
        before
    );
}

#[test]
fn a_checkout_with_windows_line_endings_keeps_them() {
    let two = two_at("", &["-c", "core.autocrlf=true"]);
    git(two.desk.path(), &["config", "core.autocrlf", "true"]);
    assert!(
        read(&two.desk, T1).contains("\r\n") || cfg!(windows) || {
            // The clone's own setting decides how it was checked out.
            write(&two.desk, T1, &ticket(1).replace('\n', "\r\n"));
            true
        }
    );

    let made = made(claim(&two.desk, T1, Past::Nothing));

    let there = git(
        &two.env.root().join("remote.git"),
        &["show", &format!("main:{T1}")],
    );
    assert!(!there.contains('\r'), "{there:?}");
    assert_eq!(claim_on(&two.desk, T1), Some(made.claim));
    two.desk.sync().unwrap();
    assert_eq!(two.desk.ahead_behind().unwrap(), (0, 0));
}

#[test]
fn a_ticket_done_elsewhere_isnt_built_again() {
    let two = two();
    let done = PageEdit {
        done: Some(true),
        ..PageEdit::default()
    };
    two.desk.set_page(T1, &done, Author::User, day()).unwrap();
    commit(&two.desk, T1);
    two.desk.sync().unwrap();

    let refused = claim(&two.laptop, T1, Past::Nothing).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "TICK-001 is Done already, on another computer"
    );
}

#[test]
fn a_space_slate_doesnt_sync_and_a_private_project_are_left_alone() {
    let two = two();
    let none = two.laptop.claim(
        T1,
        Past::Nothing,
        &History::default(),
        day(),
        Duration::ZERO,
    );
    assert_eq!(none, Ok(Claimed::NotShared));
    let private = "projects/own/ticket.md";
    std::fs::create_dir_all(two.laptop.path().join("projects/own")).unwrap();
    write(&two.laptop, private, &ticket(3));
    two.laptop.make_private("own").unwrap();
    assert_eq!(
        claim(&two.laptop, private, Past::Nothing),
        Ok(Claimed::NotShared)
    );
    git(two.laptop.path(), &["remote", "remove", "origin"]);
    assert_eq!(
        claim(&two.laptop, T1, Past::Nothing),
        Ok(Claimed::NotShared)
    );
    assert_eq!(read(&two.laptop, T1), ticket(1));
}

#[test]
fn a_remote_that_never_answers_holds_a_run_up_no_longer_than_its_limit() {
    let two = two();
    // Another sync has the turn and doesn't end.
    let lock = std::fs::File::create(two.laptop.path().join(".git/slate-sync.lock")).unwrap();
    lock.lock().unwrap();
    let start = std::time::Instant::now();

    let claimed = two
        .laptop
        .claim(T1, Past::Nothing, &synced(), day(), Duration::from_secs(1));

    assert_eq!(
        claimed,
        Ok(Claimed::Unchecked(
            "Couldn't check your other computers.".into()
        ))
    );
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_claim_counts_only_while_doing_and_goes_with_any_move() {
    let stale = block("claim-stale", "Page");
    let card = PageCard::read("s", T1, &stale).unwrap();
    assert_eq!(card.building, None);

    let two = two();
    write(&two.laptop, T1, &block("claim-made", "After"));
    let card = PageCard::read("s", T1, &read(&two.laptop, T1)).unwrap();
    assert_eq!(card.builder(), Some("Laptop"));
    let keeps = PageEdit {
        column: Some(Column::Doing),
        priority: Some(1),
        ..PageEdit::default()
    };
    two.laptop
        .set_page(T1, &keeps, Author::User, day())
        .unwrap();
    assert!(read(&two.laptop, T1).contains("building: Laptop k3f9x2qa\n"));
    let review = PageEdit {
        column: Some(Column::AwaitingYou),
        ..PageEdit::default()
    };
    two.laptop
        .set_page(T1, &review, Author::User, day())
        .unwrap();
    assert!(!read(&two.laptop, T1).contains("building:"));
    // Left by a hand edit, it isn't there again with the next move to Doing.
    write(&two.laptop, T1, &stale);
    let doing = PageEdit {
        column: Some(Column::Doing),
        ..PageEdit::default()
    };
    two.laptop
        .set_page(T1, &doing, Author::User, day())
        .unwrap();
    assert!(!read(&two.laptop, T1).contains("building:"));
}

#[test]
fn a_computers_name_is_one_plain_line() {
    assert_eq!(computer_name("  Desk  "), "Desk");
    assert_eq!(computer_name("Sam's Mac: \"big\"\n#1"), "Sams Mac big 1");
    assert_eq!(computer_name("- [x] {a}"), "x a");
    assert_eq!(computer_name("Büro-PC_2.lan"), "Büro-PC_2.lan");
    assert_eq!(computer_name(&"a".repeat(100)).len(), 40);
    let system = computer_name(" ");
    assert!(!system.is_empty() && !system.contains('\n'));
    let line = format!("---\nstatus: doing\nbuilding: {system} abc\n---\n");
    let claim = Claim::of("a.md", &Document::parse(line)).unwrap();
    assert_eq!((claim.computer, claim.id), (system, "abc".into()));
}

#[test]
fn the_plan_of_a_ticket_built_elsewhere_says_where() {
    let two = two();
    made(claim(&two.desk, T1, Past::Nothing));
    two.laptop.sync().unwrap();
    let reason = |space: &Space, path: &str| space.guard_of(path, &[]).unwrap().refusal();

    assert_eq!(
        reason(&two.laptop, T1),
        "TICK-001 is already being built on Desk: Build anyway builds it here instead"
    );
    assert_eq!(reason(&two.laptop, T2), "TICK-001 is being built on Desk");
    assert_eq!(
        reason(&two.desk, T2),
        "TICK-001 is building in this checkout"
    );
    assert_eq!(
        serde_json::to_value(two.laptop.guard_of(T1, &[]).unwrap()).unwrap(),
        serde_json::json!({ "kind": "in-progress", "id": "TICK-001", "computer": "Desk", "reason": null })
    );
}

#[test]
fn a_plan_with_no_tickets_is_claimed_itself() {
    let two = two();
    let small = "plans/small/plan.md";
    std::fs::create_dir_all(two.desk.path().join("plans/small")).unwrap();
    let text = "---\ntype: plan\nstatus: todo\nstage: grilled\nsize: small\n---\n# Small\n";
    write(&two.desk, small, text);
    commit(&two.desk, small);

    made(claim(&two.desk, small, Past::Nothing));
    two.laptop.sync().unwrap();

    assert_eq!(
        claim(&two.laptop, small, Past::Nothing)
            .unwrap_err()
            .to_string(),
        "Small is already being built on Desk"
    );
    assert!(two.laptop.guard_of(small, &[]).is_some());
    // On the computer that builds it, Run goes on with it as before.
    assert_eq!(two.desk.guard_of(small, &[]), None);
    made(claim(&two.desk, small, Past::Nothing));
}
