//! What a claim must never do, whatever happens beside it: lose or change a
//! text, stop a Space syncing, hold a ticket for nobody, or let two
//! computers have it.

use super::*;

fn set(space: &Space, path: &str, column: Column) {
    let to = PageEdit {
        column: Some(column),
        ..PageEdit::default()
    };
    space.set_page(path, &to, Author::User, day()).unwrap();
}

fn move_to_done(space: &Space, path: &str) {
    let done = PageEdit {
        done: Some(true),
        ..PageEdit::default()
    };
    space.set_page(path, &done, Author::User, day()).unwrap();
}

/// The Page as the remote has it.
fn on_the_server(two: &Two, path: &str) -> String {
    let remote = two.env.root().join("remote.git");
    git(&remote, &["show", &format!("main:{path}")])
}

/// A script git runs in `repo`.
#[cfg(unix)]
fn hook(repo: &Path, name: &str, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let file = repo.join(".git/hooks").join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
const COMMIT: &str =
    "git -c user.name=T -c user.email=t@example.com commit --quiet --no-verify -a -m meanwhile";

/// Settling a claim takes several gits; auto-commit may commit a Page
/// between two of them.
#[cfg(unix)]
#[test]
fn a_commit_made_while_a_claim_is_settled_isnt_taken_back() {
    let two = two();
    set(&two.laptop, T1, Column::AwaitingYou);
    commit(&two.laptop, T1);
    made(claim(&two.desk, T1, Past::Nothing));
    // Git runs this while it tries the merge, which then is a conflict.
    let driver = two.laptop.path().join(".git/meanwhile.sh");
    std::fs::write(
        &driver,
        format!("[ -e .git/ran ] && exit 1\n: > .git/ran\necho Typed. >> {T2}\n{COMMIT}\nexit 1\n"),
    )
    .unwrap();
    let run = "sh .git/meanwhile.sh %O %A %B";
    git(
        two.laptop.path(),
        &["config", "merge.meanwhile.driver", run],
    );
    std::fs::write(
        two.laptop.path().join(".git/info/attributes"),
        "TICK-001-t.md merge=meanwhile\n",
    )
    .unwrap();

    let _ = two.laptop.sync();
    assert!(two.laptop.path().join(".git/ran").exists());
    two.laptop.sync().unwrap();

    assert!(read(&two.laptop, T2).ends_with("Typed.\n"));
    assert!(on_the_server(&two, T2).ends_with("Typed.\n"));
    assert!(read(&two.laptop, T1).contains("status: awaiting-you\n"));
}

/// Auto-commit may commit the ticket the moment the branch has the claim:
/// with the claim not on the file yet, that commit would take it back.
#[cfg(unix)]
#[test]
fn a_ticket_committed_while_its_claim_is_taken_in_keeps_it() {
    let two = two();
    write(
        &two.laptop,
        T1,
        &ticket(1).replace("And how.", "And how: so."),
    );
    hook(two.laptop.path(), "post-merge", COMMIT);

    let made = made(claim(&two.laptop, T1, Past::Nothing));

    let committed = git(two.laptop.path(), &["show", &format!("HEAD:{T1}")]);
    assert!(committed.contains("And how: so."));
    assert!(
        committed.contains(&format!("building: {}\n", made.claim)),
        "{committed}"
    );
    two.laptop.sync().unwrap();
    two.desk.sync().unwrap();
    assert_eq!(claim_on(&two.desk, T1), Some(made.claim));
}

/// You typed, and it was committed, while the claim went out.
#[cfg(unix)]
#[test]
fn a_commit_made_while_the_claim_goes_out_never_leaves_two_histories() {
    for inside in ["", "notes"] {
        let two = two_at(inside, &[]);
        let repo = two.env.dir_of("laptop");
        let prefix = if inside.is_empty() { "" } else { "notes/" };
        hook(
            &repo,
            "pre-push",
            &format!(
                "[ -e .git/ran ] && exit 0\n: > .git/ran\necho Typed. >> {prefix}{T1}\n{COMMIT}"
            ),
        );

        let claimed = claim(&two.laptop, T1, Past::Nothing).unwrap();

        assert_eq!(
            matches!(claimed, Claimed::Made(_)),
            inside.is_empty(),
            "{claimed:?}"
        );
        two.laptop.sync().unwrap();
        assert_eq!(two.laptop.ahead_behind().unwrap(), (0, 0));
        assert_eq!(
            read(&two.laptop, T1).ends_with("Typed.\n"),
            inside.is_empty()
        );
    }
}

#[test]
fn a_ticket_done_here_holds_the_next_one_up_no_longer() {
    for committed in [true, false] {
        let two = two();
        made(claim(&two.laptop, T1, Past::Nothing));
        move_to_done(&two.laptop, T1);
        if committed {
            commit(&two.laptop, T1);
        }

        made(claim(&two.laptop, T2, Past::Nothing));

        // ... and one opened again is built again.
        two.laptop.sync().unwrap();
        if committed {
            set(&two.laptop, T2, Column::Todo);
            set(&two.laptop, T1, Column::Todo);
            commit(&two.laptop, T2);
            made(claim(&two.laptop, T1, Past::Nothing));
        }
    }
}

#[test]
fn a_ticket_removed_on_one_computer_and_claimed_on_another_stops_no_sync() {
    for claimed_first in [true, false] {
        let two = two();
        let claims = || made(claim(&two.desk, T1, Past::Nothing));
        if claimed_first {
            claims();
        }
        std::fs::remove_file(two.laptop.path().join(T1)).unwrap();
        commit(&two.laptop, T1);
        write(&two.laptop, T2, &ticket(2).replace("And how.", "Mine."));
        commit(&two.laptop, T2);
        if !claimed_first {
            let text = read(&two.desk, T1);
            let doing = claims();
            assert_ne!(text, read(&two.desk, T1));
            two.desk
                .unclaim(&doing, Duration::from_secs(30))
                .unwrap()
                .unwrap();
            claims();
        }

        two.laptop.sync().unwrap();
        two.desk.sync().unwrap();

        for space in [&two.laptop, &two.desk] {
            assert!(!space.path().join(T1).exists());
            assert!(read(space, T2).contains("Mine."));
        }
    }
}

#[test]
fn a_ticket_removed_here_and_written_on_there_is_the_users() {
    let two = two();
    write(&two.desk, T1, &ticket(1).replace("And how.", "Theirs."));
    commit(&two.desk, T1);
    made(claim(&two.desk, T1, Past::Nothing));
    std::fs::remove_file(two.laptop.path().join(T1)).unwrap();
    commit(&two.laptop, T1);

    let err = two.laptop.sync().unwrap_err().to_string();

    assert!(err.contains(T1), "{err}");
    assert!(on_the_server(&two, T1).contains("Theirs."));
    assert_eq!(git(two.laptop.path(), &["status", "--porcelain"]), "");
}

#[test]
fn a_ticket_renamed_and_moved_on_while_claimed_stops_no_sync() {
    let two = two();
    let renamed = "plans/pay/tickets/TICK-001-checkout.md";
    set(&two.laptop, T1, Column::AwaitingYou);
    let from = two.laptop.path().join(T1);
    std::fs::rename(from, two.laptop.path().join(renamed)).unwrap();
    two.laptop
        .commit_pages(&[T1.to_string(), renamed.to_string()], By::You)
        .unwrap();
    made(claim(&two.desk, T1, Past::Nothing));

    two.laptop.sync().unwrap();
    two.desk.sync().unwrap();

    for space in [&two.laptop, &two.desk] {
        let text = read(space, renamed);
        assert!(text.contains("status: awaiting-you\n"), "{text}");
        assert!(!text.contains("building:"), "{text}");
        assert!(!space.path().join(T1).exists());
    }
}

#[test]
fn a_page_that_isnt_all_text_is_never_settled() {
    let two = two();
    set(&two.laptop, T1, Column::AwaitingYou);
    let mut bytes = std::fs::read(two.laptop.path().join(T1)).unwrap();
    bytes.extend(b"caf\xe9\n");
    std::fs::write(two.laptop.path().join(T1), &bytes).unwrap();
    commit(&two.laptop, T1);
    made(claim(&two.desk, T1, Past::Nothing));

    two.laptop.sync().unwrap_err();

    assert_eq!(
        std::fs::read(two.laptop.path().join(T1)).unwrap(),
        bytes,
        "as it was"
    );
}

#[test]
fn two_computers_of_the_same_name_arent_one() {
    let two = two();
    let desk = space_on(&two.env, "desk", two.desk.path(), "Laptop");
    let small = "plans/small/plan.md";
    std::fs::create_dir_all(desk.path().join("plans/small")).unwrap();
    write(
        &desk,
        small,
        "---\ntype: plan\nstatus: todo\nstage: grilled\n---\n# Small\n",
    );
    commit(&desk, small);
    made(claim(&desk, small, Past::Nothing));

    let refused = claim(&two.laptop, small, Past::Nothing).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "Small is already being built on another computer called Laptop"
    );
    two.laptop.sync().unwrap();
    assert!(two.laptop.guard_of(small, &[]).is_some());
    assert_eq!(desk.guard_of(small, &[]), None);
    made(claim(&two.laptop, small, Past::Anything));
    assert_eq!(two.laptop.guard_of(small, &[]), None);
}

/// A lock left on the server refuses each push as another push would.
#[test]
fn a_server_that_takes_nothing_holds_no_build_up() {
    let two = two();
    let lock = two.env.root().join("remote.git/refs/heads/main.lock");
    std::fs::write(lock, "").unwrap();

    let claimed = claim(&two.laptop, T1, Past::Nothing);

    assert_eq!(
        claimed,
        Ok(Claimed::Unchecked(
            "Couldn't check your other computers: the server didn't take the claim".into()
        ))
    );
    assert_eq!(read(&two.laptop, T1), ticket(1));
}

/// Typing with auto-commit, syncs on both computers and claims, all at once.
#[test]
fn nothing_typed_is_lost_or_doubled_beside_claims_and_syncs() {
    // More of them: `SLATE_STRESS_LINES=500 cargo test -p slate-core --test claim nothing_typed`.
    let lines = std::env::var("SLATE_STRESS_LINES").ok();
    let lines: usize = lines.map_or(25, |n| n.parse().unwrap());
    let two = two();
    let over = std::sync::atomic::AtomicBool::new(false);
    let done = || over.load(std::sync::atomic::Ordering::Relaxed);
    std::thread::scope(|s| {
        s.spawn(|| {
            for n in 0..lines {
                loop {
                    let text = read(&two.laptop, T1);
                    let more = format!("{text}Typed {n}.\n");
                    let by = Author::User;
                    if two.laptop.write_over(T1, &text, &more, by).is_ok() {
                        break;
                    }
                }
                if n % 2 == 0 {
                    let _ = two.laptop.commit_pages(&[T1.to_string()], By::You);
                }
            }
            over.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        s.spawn(|| {
            while !done() {
                let _ = two.laptop.sync();
            }
        });
        s.spawn(|| {
            for n in 0.. {
                if done() {
                    break;
                }
                write(&two.desk, T2, &format!("{}Theirs {n}.\n", ticket(2)));
                let _ = two.desk.commit_pages(&[T2.to_string()], By::You);
                let _ = two.desk.sync();
            }
        });
        while !done() {
            if let Ok(Claimed::Made(made)) = claim(&two.laptop, T1, Past::Anything) {
                let _ = two.laptop.unclaim(&made, Duration::from_secs(30));
            }
        }
    });
    let _ = two.laptop.commit_pages(&[T1.to_string()], By::You);
    two.desk.sync().unwrap();
    two.laptop.sync().unwrap();
    two.desk.sync().unwrap();

    let text = read(&two.laptop, T1);
    for n in 0..lines {
        let line = format!("Typed {n}.\n");
        assert_eq!(text.matches(&line).count(), 1, "{line}{text}");
    }
    assert!(!text.contains("<<<<<<<"), "{text}");
    assert_eq!(read(&two.desk, T1), text);
    assert_eq!(two.laptop.ahead_behind().unwrap(), (0, 0));
    assert!(!two.laptop.path().join(".git/MERGE_HEAD").exists());
}
