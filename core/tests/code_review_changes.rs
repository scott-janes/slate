//! Requesting changes to a build's code ("Request changes" in
//! `docs/space-format/code-reviews.md`), on temp Spaces.

mod support;

use slate_core::agents::{AgentKind, AgentsSettings, prompt_for};
use slate_core::claude::{ForClaude, SwCommand};
use slate_core::code_review::{Asked, Requested, ReviewEdit, ReviewRange};
use slate_core::pages::Author;
use slate_core::spaces::Space;
use support::{TempSpace, block, page_of};

const TICKET: &str = "projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md";
const SMALL: &str = "projects/aeris/plans/2026-01-15-typo/plan.md";
const BASE: &str = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const HEAD: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
const EXAMPLE: &str = "code-review-changes";

/// The format doc's ticket, waiting for its code review.
fn space() -> TempSpace {
    let env = TempSpace::new();
    env.put(
        "_config.md",
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/aeris | aeris | on |\n",
    );
    env.put(
        "projects/aeris/plans/2026-01-14-auth/plan.md",
        "---\ntype: plan\nstatus: doing\nstage: specced\n---\n# Auth\n",
    );
    env.put(TICKET, &block(EXAMPLE, "Before (the ticket"));
    env
}

fn notes(env: &TempSpace) -> Space {
    env.spaces().default_space().clone()
}

fn asked(head: &str, note: &str) -> Asked {
    Asked {
        range: ReviewRange {
            base: Some(BASE.to_string()),
            head: head.to_string(),
        },
        note: note.to_string(),
    }
}

fn request(env: &TempSpace, path: &str, asked: &Asked) -> Result<Requested, String> {
    notes(env)
        .request_changes(
            path,
            asked,
            Author::User,
            "2026-01-16".parse().unwrap(),
            None,
        )
        .map_err(|e| e.to_string())
}

/// A review's Page with `comments`.
fn review(comments: &str) -> String {
    format!("---\ntype: code-review\npage: {TICKET}\nviewed: []\n---\n\n## Comments\n\n{comments}")
}

#[test]
fn request_changes_writes_the_note_the_head_and_doing_and_nothing_else() {
    let env = space();
    let page = page_of(EXAMPLE);
    env.put(&page, &block(EXAMPLE, "Before (the review"));
    let note = " Close to done.\r\nPlease add a test for a lost network.\n";

    let done = request(&env, TICKET, &asked(HEAD, note)).unwrap();

    assert_eq!(env.contents(&page), block(EXAMPLE, "After (the review"));
    assert_eq!(env.contents(TICKET), block(EXAMPLE, "After (the ticket"));
    assert_eq!(done.review.unwrap().path(), page);
    assert_eq!(done.page.unwrap().path(), TICKET);
    assert!(notes(&env).code_reviews().unwrap().is_empty());
}

#[test]
fn a_first_note_makes_the_reviews_page_and_sent_again_it_isnt_added_twice() {
    let env = space();
    env.put(
        SMALL,
        &format!("---\ntype: plan\nsize: small\nstatus: awaiting-you\nreview_base: {BASE}\nreview_head: {HEAD}\n---\n# Fix the typo\n"),
    );
    let small = env.contents(SMALL);
    let send = || {
        let path = request(&env, SMALL, &asked(HEAD, "Shorter")).unwrap();
        path.review.map(|w| w.path().to_string())
    };

    let page = "projects/aeris/plans/2026-01-15-typo/reviews/2026-01-16-plan-code.md";
    assert_eq!(send().as_deref(), Some(page));
    let text = env.contents(page);
    assert!(text.contains(&format!("\nhead: {HEAD}\n")), "{text}");
    assert!(text.ends_with(&format!("## Comments\n\n- [ ] Shorter\n  at: {HEAD}\n")));
    assert!(env.contents(SMALL).contains("\nstatus: doing\n"));

    // The plan's own write had failed: the user sends it again.
    env.put(SMALL, &small);
    assert_eq!(send(), None);
    assert_eq!(env.contents(page), text);
    assert!(env.contents(SMALL).contains("\nstatus: doing\n"));
}

#[test]
fn what_is_sent_is_what_the_user_said_last() {
    let env = space();
    let page = page_of(EXAMPLE);
    let nothing = "nothing to send: say what to change first, in a comment or in the note";
    let refused = |comments: &str| {
        env.put(&page, &review(comments));
        let error = request(&env, TICKET, &asked(HEAD, " \n")).unwrap_err();
        assert_eq!(env.contents(&page), review(comments));
        assert_eq!(env.contents(TICKET), block(EXAMPLE, "Before (the ticket"));
        error
    };

    assert_eq!(refused(""), nothing);
    assert_eq!(refused("- [x] Fixed\n"), nothing);
    // The agent asked: that waits for the user.
    assert_eq!(refused("- [ ] Why?\n  - claude: Do you mind?\n"), nothing);

    for sent in [
        "- [ ] NBD: shorter?\n",
        "- [ ] Why?\n  - claude: Do you mind?\n  - you: Yes\n",
    ] {
        env.put(TICKET, &block(EXAMPLE, "Before (the ticket"));
        env.put(&page, &review(sent));
        request(&env, TICKET, &asked(HEAD, "")).unwrap();
        assert!(env.contents(&page).ends_with(sent));
    }
}

#[test]
fn only_the_commits_that_were_shown_are_sent_back() {
    let env = space();
    let error = request(&env, TICKET, &asked(BASE, "Shorter")).unwrap_err();
    assert_eq!(
        error,
        "not sent: the build has made new commits since you opened this review. Here they are"
    );
    assert_eq!(env.contents(TICKET), block(EXAMPLE, "Before (the ticket"));

    env.put(TICKET, &block(EXAMPLE, "After (the ticket"));
    let error = request(&env, TICKET, &asked(HEAD, "Shorter")).unwrap_err();
    assert_eq!(error, format!("`{TICKET}` isn't waiting for a code review"));
}

#[test]
fn what_would_be_sent_is_known_before_anything_is_written() {
    let env = space();
    let home = env.home();
    let today = "2026-01-16".parse().unwrap();
    let changes = || {
        notes(&env)
            .changes(TICKET, &asked(HEAD, "Shorter"), &home, today)
            .map_err(|e| e.to_string())
    };
    assert_eq!(
        changes().unwrap_err(),
        "the repo of project `aeris` isn't on this computer: set it in Settings → Agents"
    );

    std::fs::create_dir_all(home.join("git/aeris")).unwrap();
    let found = changes().unwrap();
    assert_eq!(found.review, page_of(EXAMPLE));
    assert_eq!(found.repo, home.join("git/aeris"));
    assert!(!env.dir().join(&found.review).exists());
    assert_eq!(env.contents(TICKET), block(EXAMPLE, "Before (the ticket"));
    // The Page an earlier edit made keeps its date.
    let earlier = found.review.replace("2026-01-16", "2026-01-15");
    env.put(&earlier, &review(""));
    assert_eq!(changes().unwrap().review, earlier);
    notes(&env)
        .edit_code_review(
            TICKET,
            &ReviewEdit::Viewed {
                path: "a.rs".to_string(),
                viewed: true,
                at: HEAD.to_string(),
            },
            Author::User,
            today,
        )
        .unwrap();
    assert_eq!(changes().unwrap().review, earlier);
}

#[test]
fn the_prompt_names_the_ticket_and_the_reviews_page() {
    let next = ForClaude {
        command: SwCommand::Build,
        file: "/my notes/tickets/TICK-003.md".into(),
        review: Some("/my notes/reviews/tick-003-code.md".into()),
        tour: Default::default(),
    };
    let prompt = |agent| {
        let skills = std::path::Path::new("/skills");
        prompt_for(
            agent,
            &next,
            &AgentsSettings::default(),
            skills,
            Some(skills),
        )
        .unwrap()
        .replace('\\', "/")
    };
    assert_eq!(
        prompt(AgentKind::Claude),
        "/sw:build \"/my notes/tickets/TICK-003.md\" review \"/my notes/reviews/tick-003-code.md\""
    );
    let read = "Read the skill at /skills/build/SKILL.md and follow it, with the arguments \"/my notes/tickets/TICK-003.md\" review \"/my notes/reviews/tick-003-code.md\".";
    assert_eq!(prompt(AgentKind::OpenCode), read);
    assert_eq!(prompt(AgentKind::T3), read);
}
