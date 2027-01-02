//! What an agent makes in one call: a plan's tickets ("Making a plan's
//! tickets" in `docs/space-format/plans.md`) and a grill round from its
//! questions ("Making a round from its questions" in `grill-rounds.md`).

mod support;

use jiff::civil::Date;
use slate_core::grill::{QuestionState, parse_round};
use slate_core::pages::Author;
use slate_core::plans::{MadeRound, MadeTickets, NewQuestion, NewRound, NewTicket};
use slate_core::spaces::Space;
use support::{TempSpace, example};

fn today() -> Date {
    "2026-01-16".parse().unwrap()
}

fn space(env: &TempSpace) -> Space {
    env.spaces().get(None).unwrap().clone()
}

/// The path a block's label names last: "After (…), `<path>`".
fn path_in(label: &str) -> String {
    label.rsplit('`').nth(1).unwrap().to_string()
}

/// Writes each `Page `<path>`` block of example `id` into the Space.
fn put_pages(env: &TempSpace, id: &str) {
    for b in example(id).iter().filter(|b| b.label.starts_with("Page ")) {
        env.put(&path_in(&b.label), &b.text);
    }
}

/// Every Page the example shows afterwards reads as shown.
fn assert_after(env: &TempSpace, id: &str, pages: usize) {
    let blocks = example(id);
    let after: Vec<_> = blocks
        .iter()
        .filter(|b| b.text.starts_with("---"))
        .collect();
    let after: Vec<_> = after
        .iter()
        .filter(|b| !b.label.starts_with("Page "))
        .collect();
    assert_eq!(after.len(), pages);
    for b in after {
        let path = path_in(&b.label);
        assert_eq!(env.contents(&path), b.text, "{path}");
    }
}

fn ticket(title: &str, blocked_by: &[&str]) -> NewTicket {
    NewTicket {
        title: title.to_string(),
        what: "it works.".to_string(),
        criteria: vec!["It works.".to_string()],
        blocked_by: blocked_by.iter().map(|b| b.to_string()).collect(),
        ..NewTicket::default()
    }
}

fn make(env: &TempSpace, plan: &str, tickets: &[NewTicket]) -> Result<MadeTickets, String> {
    space(env)
        .create_tickets(plan, None, tickets, Author::User, today())
        .map_err(|e| e.to_string())
}

#[test]
fn plan_make_tickets() {
    let env = TempSpace::new();
    put_pages(&env, "plan-make-tickets");

    let made = make(
        &env,
        "2026-01-14-auth",
        &[
            NewTicket {
                title: "Login form".into(),
                what: "you sign in with a name and a password.".into(),
                criteria: vec![
                    "A wrong password says so.".into(),
                    "- [ ] `make check` green.".into(),
                ],
                blocked_by: vec!["TICK-001".into()],
                ..NewTicket::default()
            },
            NewTicket {
                title: "Stay signed in".into(),
                topic: Some("sessions".into()),
                what: "you are still signed in tomorrow.".into(),
                criteria: vec!["Closing the app keeps you signed in.".into()],
                blocked_by: vec!["1".into()],
                ..NewTicket::default()
            },
        ],
    )
    .unwrap();

    assert_after(&env, "plan-make-tickets", 4);
    let ids: Vec<&str> = made.tickets.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["TICK-002", "TICK-003"]);
    assert_eq!(made.tickets[1].branch, "feat/auth-03-sessions");
    assert_eq!(
        made.listed_on,
        "projects/aeris/plans/2026-01-14-auth/spec/SPEC-001-auth.md"
    );
    assert_eq!(made.written.len(), 4);
}

#[test]
fn without_a_spec_the_tickets_are_listed_on_the_plan() {
    let env = TempSpace::new();
    env.put(
        "p/v1/plan.md",
        "---\r\ntype: plan\r\nticket: ENG-142\r\nstage: grilled\r\n---\r\n# V1\r\n\r\n\
         ## Tickets\r\n\r\n- old\r\n\r\n## Later\r\n",
    );
    let mut fix = ticket("Crash", &[]);
    fix.branch_type = Some("fix".into());

    let made = make(&env, "p/v1/plan.md", &[fix]).unwrap();

    assert_eq!(made.tickets[0].branch, "fix/ENG-142-01-crash");
    assert_eq!(
        env.contents("p/v1/plan.md"),
        "---\r\ntype: plan\r\nticket: ENG-142\r\nstage: specced\r\n---\r\n# V1\r\n\r\n\
         ## Tickets\r\n\r\n- old\r\n- [[p/v1/tickets/TICK-001-crash]] — `fix/ENG-142-01-crash`\r\n\r\n## Later\r\n"
    );
    assert_eq!(
        env.contents("p/v1/tickets/TICK-001-crash.md"),
        "---\ntype: ticket\nplan: v1\nid: TICK-001\nblocked_by: []\n\
         branch: fix/ENG-142-01-crash\nstatus: todo\ncreated: 2026-01-16\n---\n\
         # TICK-001: Crash\n\n**What to build:** it works.\n\n\
         **Blocked by:** None (can start immediately).\n\n\
         **Branch:** `fix/ENG-142-01-crash`\n\n- [ ] It works.\n"
    );
}

#[test]
fn a_tickets_section_at_the_end_of_the_page_or_empty_is_added_to() {
    for (before, after) in [
        ("# V\n\n## Tickets\n", "# V\n\n## Tickets\n\n- X\n"),
        (
            "# V\n\n## Tickets\n\n- old",
            "# V\n\n## Tickets\n\n- old\n- X\n",
        ),
        ("# V", "# V\n\n## Tickets\n\n- X\n"),
        (
            "# V\n\n```\n## Tickets\n```\n",
            "# V\n\n```\n## Tickets\n```\n\n## Tickets\n\n- X\n",
        ),
    ] {
        let env = TempSpace::new();
        env.put("v/plan.md", &format!("---\nstage: specced\n---\n{before}"));

        make(&env, "v", &[ticket("A", &[])]).unwrap();

        let line = "[[v/tickets/TICK-001-a]] — `feat/v-01-a`";
        assert_eq!(
            env.contents("v/plan.md"),
            format!("---\nstage: specced\n---\n{}", after.replace('X', line))
        );
    }
}

#[test]
fn nothing_is_written_when_a_ticket_is_wrong() {
    let bad_type = NewTicket {
        branch_type: Some("docs".into()),
        ..ticket("A", &[])
    };
    let no_criteria = NewTicket {
        criteria: vec![" ".into()],
        ..ticket("A", &[])
    };
    for (tickets, problem) in [
        (vec![], "no tickets given"),
        (
            vec![ticket("A", &["2"]), ticket("B", &[])],
            "ticket 1: blocked by ticket 2, which comes after it; put blockers first; nothing was written",
        ),
        (
            vec![ticket("A", &[]), ticket("B", &["2"])],
            "ticket 2: it is blocked by itself; nothing was written",
        ),
        (
            vec![ticket("A", &["TICK-009"])],
            "ticket 1: blocked by `TICK-009`, which the plan doesn't have; nothing was written",
        ),
        (
            vec![ticket("A", &["7"])],
            "ticket 1: blocked by 7, but this call has tickets 1 to 1; \
             for one the plan already has, give its id; nothing was written",
        ),
        (
            vec![ticket("A", &[]), no_criteria],
            "ticket 2: no acceptance criteria; nothing was written",
        ),
        (
            vec![bad_type],
            "ticket 1: `docs` isn't a branch type: feat, fix, chore; nothing was written",
        ),
    ] {
        let env = TempSpace::new();
        env.put("v/plan.md", "# V\n");

        let err = make(&env, "v", &tickets).unwrap_err();

        assert_eq!(err, problem);
        assert_eq!(env.contents("v/plan.md"), "# V\n");
        assert_eq!(space(&env).pages().unwrap(), ["v/plan.md"]);
    }
}

#[test]
fn a_plan_with_several_specs_needs_one_named() {
    let env = TempSpace::new();
    env.put("v/plan.md", "# V\n");
    env.put("v/spec/SPEC-001-a.md", "# A\n");
    env.put(
        "v/spec/SPEC-002-b.md",
        "---\ntype: spec\nid: SPEC-002\n---\n# B\n",
    );
    let notes = space(&env);
    let with = |spec: Option<&str>| {
        notes
            .create_tickets("v", spec, &[ticket("A", &[])], Author::User, today())
            .map_err(|e| e.to_string())
    };

    assert_eq!(
        with(None).unwrap_err(),
        "the plan has several specs (SPEC-001, SPEC-002); give `spec`"
    );
    assert_eq!(
        with(Some("SPEC-003")).unwrap_err(),
        "the plan has no spec `SPEC-003`; it has SPEC-001, SPEC-002"
    );
    assert_eq!(
        with(Some("spec-002")).unwrap().listed_on,
        "v/spec/SPEC-002-b.md"
    );
}

#[test]
fn a_plan_is_found_by_name_path_or_uid_and_an_ambiguous_name_is_refused() {
    let env = TempSpace::new();
    env.put("a/auth/plan.md", "---\nuid: k3f9x2qa\n---\n# A\n");
    env.put("b/auth/plan.md", "# B\n");
    let notes = space(&env);

    for address in [
        "a/auth",
        "a/auth/",
        "a/auth/plan",
        "a/auth/plan.md",
        "k3f9x2qa",
    ] {
        assert_eq!(notes.find_plan(address).unwrap().folder, "a/auth");
    }
    assert_eq!(
        notes.find_plan("auth").unwrap_err().to_string(),
        "`auth` is the name of several plans (a/auth, b/auth); give the path of one"
    );
    assert_eq!(
        notes.find_plan("nope").unwrap_err().to_string(),
        "no plan `nope`; give its folder's name, or its path"
    );
}

fn ask(env: &TempSpace, round: NewRound) -> Result<MadeRound, String> {
    space(env)
        .create_grill_round(&round, Author::User)
        .map_err(|e| e.to_string())
}

fn question(text: &str) -> NewQuestion {
    NewQuestion {
        question: text.to_string(),
        ..NewQuestion::default()
    }
}

#[test]
fn grill_round_make() {
    let env = TempSpace::new();
    put_pages(&env, "grill-round-make");

    let made = ask(
        &env,
        NewRound {
            about: "2026-01-14-auth".into(),
            questions: vec![
                NewQuestion {
                    suggestion: Some("SQLite —\nzero ops".into()),
                    ..question("**Q1 — Which database?**")
                },
                NewQuestion {
                    suggestion: Some("server-side".into()),
                    options: vec!["JWT".into(), "server-side".into()],
                    why: Some("it decides whether a session can be ended".into()),
                    ..question("Sessions: stateless JWT or server-side?")
                },
            ],
            ..NewRound::default()
        },
    )
    .unwrap();

    assert_eq!(made.round, 1);
    assert_after(&env, "grill-round-make", 1);
    let round = parse_round(made.written.text()).unwrap();
    assert_eq!(round.questions.len(), 2);
    assert!(
        round
            .questions
            .iter()
            .all(|q| q.state == QuestionState::Open)
    );
}

#[test]
fn grill_round_make_page() {
    let env = TempSpace::new();
    put_pages(&env, "grill-round-make-page");

    ask(
        &env,
        NewRound {
            about: "inbox/2026-12-25-idea".into(),
            skill: Some("triage".into()),
            questions: vec![question("Is it still wanted?")],
            ..NewRound::default()
        },
    )
    .unwrap();

    assert_after(&env, "grill-round-make-page", 1);
}

#[test]
fn a_round_about_a_plans_spec_goes_with_the_plans_rounds() {
    let env = TempSpace::new();
    env.put("v/plan.md", "# V\n");
    env.put("v/spec/SPEC-001.md", "# S\n");
    env.put("v/grill/round-04.md", "---\ntype: grill-round\n---\n");

    let made = ask(
        &env,
        NewRound {
            about: "v/spec/SPEC-001".into(),
            skill: Some("tickets".into()),
            title: Some("the split".into()),
            intro: Some("1. Login\n2. Sessions".into()),
            questions: vec![question("Right size?")],
        },
    )
    .unwrap();

    assert_eq!(made.written.path(), "v/grill/round-05.md");
    assert_eq!(
        made.written.text(),
        "---\ntype: grill-round\nplan: v\nround: 5\npage: v/spec/SPEC-001.md\n\
         skill: tickets\nstatus: awaiting-you\n---\n# Grill — round 5 (the split)\n\n\
         Answer here: tick to accept the suggestion, or type your own on the\n\
         `answer:` line first, then tick.\n\n1. Login\n2. Sessions\n\n\
         * [ ] **Q1 — Right size?**\n  * answer:\n"
    );
}

#[test]
fn a_round_slate_couldnt_read_back_or_send_on_is_refused() {
    let env = TempSpace::new();
    env.put("v/plan.md", "# V\n");
    env.put("inbox/idea.md", "# Idea\n");
    let base = NewRound {
        about: "v".into(),
        questions: vec![question("Ok?")],
        ..NewRound::default()
    };
    for (round, problem) in [
        (
            NewRound {
                questions: vec![],
                ..base.clone()
            },
            "no questions given",
        ),
        (
            NewRound {
                questions: vec![question("A?"), question(" ")],
                ..base.clone()
            },
            "question 2 is empty",
        ),
        (
            NewRound {
                intro: Some("* [ ] do it".into()),
                ..base.clone()
            },
            "the intro has a task line, which would read as a question; ask it as one",
        ),
        (
            NewRound {
                about: "inbox/idea.md".into(),
                ..base.clone()
            },
            "`inbox/idea.md` isn't a plan, so give `skill`: the one its answers go back to",
        ),
        (
            NewRound {
                skill: Some("a\nb: c".into()),
                ..base.clone()
            },
            "`a\nb: c` isn't a skill's name, e.g. `triage`",
        ),
        (
            NewRound {
                about: "nope".into(),
                ..base.clone()
            },
            "no plan `nope`; give its folder's name, or its path",
        ),
    ] {
        assert_eq!(ask(&env, round).unwrap_err(), problem);
    }
    assert!(
        !space(&env)
            .pages()
            .unwrap()
            .iter()
            .any(|p| p.contains("grill"))
    );
}
