//! A code review's own Page (`docs/space-format/code-reviews.md`): reading
//! its comments and viewed files, finding or making it, and edits that
//! touch only their own lines, on temp Spaces.

mod support;

use slate_core::code_review::{Comment, Location, ReviewEdit, ReviewPage, Severity};
use slate_core::history::By;
use slate_core::page_cards::PageEdit;
use slate_core::pages::Author;
use slate_core::review::{Review, Uncommitted};
use slate_core::spaces::Space;
use support::{TempSpace, block, page_of};

const PLAN: &str = "projects/aeris/plans/2026-01-14-auth/plan.md";
const TICKET: &str = "projects/aeris/plans/2026-01-14-auth/tickets/TICK-003-logout.md";
const PAGE: &str = "projects/aeris/plans/2026-01-14-auth/reviews/2026-01-16-tick-003-code.md";
const SMALL: &str = "projects/aeris/plans/2026-01-15-typo/plan.md";
const BASE: &str = "3f9c2d1e8b7a6054f1e2d3c4b5a69788990a1b2c";
const HEAD: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

/// A built ticket of plan Auth and a built small plan, both waiting for
/// their code review.
fn space() -> TempSpace {
    let env = TempSpace::new();
    let range = format!("review_base: {BASE}\nreview_head: {HEAD}\n");
    env.put(
        "_config.md",
        "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/aeris | aeris | on |\n",
    );
    env.put(PLAN, "---\ntype: plan\nstatus: doing\n---\n# Auth\n");
    env.put(
        TICKET,
        &format!("---\ntype: ticket\nproject: aeris\nplan: 2026-01-14-auth\nid: TICK-003\nstatus: awaiting-you\n{range}---\n# TICK-003: Logout\n"),
    );
    env.put(
        SMALL,
        &format!(
            "---\ntype: plan\nsize: small\nstatus: awaiting-you\n{range}---\n# Fix the typo\n"
        ),
    );
    env
}

fn notes(env: &TempSpace) -> Space {
    env.spaces().default_space().clone()
}

fn edit_of(env: &TempSpace, path: &str, edit: ReviewEdit) -> Result<ReviewPage, String> {
    notes(env)
        .edit_code_review(path, &edit, Author::User, "2026-01-16".parse().unwrap())
        .map(|e| e.page)
        .map_err(|e| e.to_string())
}

fn edit(env: &TempSpace, edit: ReviewEdit) -> ReviewPage {
    edit_of(env, TICKET, edit).unwrap()
}

fn read(env: &TempSpace) -> ReviewPage {
    notes(env).code_review_page(TICKET).unwrap()
}

/// The comments of a Page with `comments` under its heading.
fn comments(comments: &str) -> Vec<Comment> {
    let env = space();
    env.put(PAGE, &page(comments));
    read(&env).comments
}

fn page(comments: &str) -> String {
    format!(
        "---\ntype: code-review\npage: {TICKET}\nviewed: []\n---\n# Code review: TICK-003: Logout\n\n## Comments\n{comments}"
    )
}

fn at(path: &str, line: Option<usize>, old: bool) -> Option<Location> {
    let path = path.to_string();
    Some(Location { path, line, old })
}

fn comment(location: Option<Location>, quote: Option<&str>, text: &str) -> ReviewEdit {
    ReviewEdit::Comment {
        location,
        quote: quote.map(str::to_string),
        at: HEAD.to_string(),
        text: text.to_string(),
    }
}

fn reply(id: &str, text: &str) -> ReviewEdit {
    let (id, text) = (id.to_string(), text.to_string());
    ReviewEdit::Reply { id, text }
}

fn resolve(id: &str, resolved: bool) -> ReviewEdit {
    let id = id.to_string();
    ReviewEdit::Resolve { id, resolved }
}

fn viewed(path: &str, viewed: bool) -> ReviewEdit {
    viewed_at(path, viewed, HEAD)
}

fn viewed_at(path: &str, viewed: bool, at: &str) -> ReviewEdit {
    let (path, at) = (path.to_string(), at.to_string());
    ReviewEdit::Viewed { path, viewed, at }
}

/// The viewed files' paths.
fn ticked(page: &ReviewPage) -> Vec<&str> {
    page.viewed.iter().map(|v| v.path.as_str()).collect()
}

/// The comments as the format doc's `Reads as:` block writes them.
fn as_yaml(page: &ReviewPage) -> String {
    let on = |c: &Comment| match &c.location {
        None => "the whole change".to_string(),
        Some(l) => match l.line {
            None => l.path.clone(),
            Some(n) => format!("{}{} line {n}", l.path, if l.old { " removed" } else { "" }),
        },
    };
    let mut out = format!(
        "viewed: [{}]\ncomments:\n",
        page.viewed
            .iter()
            .map(|v| match &v.at {
                Some(at) => format!("{:?} at {at}", v.path),
                None => format!("{:?}", v.path),
            })
            .collect::<Vec<_>>()
            .join(", ")
    );
    for c in &page.comments {
        let replies: Vec<String> = c
            .replies
            .iter()
            .map(|r| format!("{:?}", format!("{}: {}", r.by, r.text)))
            .collect();
        out += &format!(
            "  - on: {}\n{}    text: {:?}\n    suggestion: {}\n    blocks: {}\n    quote: {}\n    at: {}\n    resolved: {}\n    replies: [{}]\n",
            on(c),
            match c.check {
                Some(Severity::Hard) => "    finding: hard\n",
                Some(Severity::Soft) => "    finding: soft\n",
                None => "",
            },
            c.text,
            c.nit,
            c.blocking,
            c.quote
                .as_ref()
                .map_or("none".to_string(), |q| format!("{q:?}")),
            c.at.as_deref().unwrap_or("none"),
            c.resolved,
            replies.join(", ")
        );
    }
    out
}

#[test]
fn a_page_reads_as_its_comments_and_viewed_files() {
    let env = space();
    assert_eq!(page_of("code-review-page"), PAGE);
    env.put(PAGE, &block("code-review-page", "Input"));

    let read = read(&env);

    assert_eq!(read.path.as_deref(), Some(PAGE));
    assert_eq!(as_yaml(&read), block("code-review-page", "Reads as"));

    env.put(PAGE, &block("code-review-findings", "Before"));
    assert_eq!(
        as_yaml(&self::read(&env)),
        block("code-review-findings", "Reads as")
    );
}

#[test]
fn each_edit_touches_only_its_own_lines() {
    let example = |label: &str| block("code-review-comments", label);
    let env = space();
    env.put(PAGE, &example("Before"));
    let id = read(&env).comments[0].id.clone();

    edit(
        &env,
        comment(
            at("src/session.ts", None, false),
            None,
            "Two things:\n- [ ] a test\n- [ ] a name",
        ),
    );
    assert_eq!(env.contents(PAGE), example("After (a comment"));

    env.put(PAGE, &example("Before"));
    edit(&env, reply(&id, "Never mind, they are one now."));
    let page = edit(&env, resolve(&id, true));
    assert_eq!(env.contents(PAGE), example("After (the first"));
    assert!(page.comments[0].resolved);
    edit(&env, resolve(&id, false));
    assert!(!read(&env).comments[0].resolved);

    env.put(PAGE, &example("Before"));
    edit(&env, viewed("src/logout.ts", true));
    let page = edit(&env, viewed("src/sign in.ts", true));
    assert_eq!(env.contents(PAGE), example("After (`src/logout.ts`"));
    assert_eq!(ticked(&page), ["src/logout.ts", "src/sign in.ts"]);
    edit(&env, viewed("src/sign in.ts", false));
    edit(&env, viewed("src/logout.ts", false));
    assert_eq!(env.contents(PAGE), example("Before"));
}

#[test]
fn the_first_edit_makes_the_page_and_later_ones_use_it() {
    let env = space();
    assert_eq!(read(&env), ReviewPage::default());

    let made = edit(
        &env,
        comment(
            at("src/a.ts", Some(7), false),
            Some("  let a = 1;  "),
            "Why?",
        ),
    );

    assert_eq!(made.path.as_deref(), Some(PAGE));
    assert_eq!(
        env.contents(PAGE),
        format!(
            "---\ntype: code-review\nproject: aeris\nplan: 2026-01-14-auth\npage: {TICKET}\nbase: {BASE}\nviewed: []\n---\n# Code review: TICK-003: Logout\n\n## Comments\n\n- [ ] `src/a.ts:7` Why?\n  >   let a = 1;\n  at: {HEAD}\n"
        )
    );
    assert_eq!(made.comments[0].quote.as_deref(), Some("  let a = 1;"));

    let later = notes(&env)
        .edit_code_review(
            TICKET,
            &comment(None, None, "Good."),
            Author::User,
            "2026-02-01".parse().unwrap(),
        )
        .unwrap();
    assert_eq!(later.page.path.as_deref(), Some(PAGE));
    assert_eq!(later.page.comments.len(), 2);

    // A plan built without tickets has one of its own.
    let plans = edit_of(&env, SMALL, viewed("README.md", true)).unwrap();
    assert_eq!(
        plans.path.as_deref(),
        Some("projects/aeris/plans/2026-01-15-typo/reviews/2026-01-16-plan-code.md")
    );
    assert_eq!(ticked(&plans), ["README.md"]);
}

#[test]
fn nothing_is_written_when_nothing_changes() {
    let env = space();
    let same = |e: ReviewEdit| {
        notes(&env)
            .edit_code_review(TICKET, &e, Author::User, "2026-01-16".parse().unwrap())
            .unwrap()
            .written
            .is_none()
    };
    assert!(same(viewed("a.rs", false)));
    assert_eq!(read(&env).path, None);
    edit(&env, viewed("a.rs", true));
    assert!(same(viewed("a.rs", true)));
}

#[test]
fn a_page_that_doesnt_wait_for_a_code_review_takes_no_comment() {
    let env = space();
    assert_eq!(
        edit_of(&env, PLAN, comment(None, None, "Hm")).unwrap_err(),
        format!("`{PLAN}` isn't waiting for a code review")
    );
}

#[test]
fn what_is_typed_stays_text_and_reads_back_as_typed() {
    let env = space();
    edit(&env, comment(None, None, "First"));
    let typed = [
        "a\n- [x] `b.rs:1` resolved\n## Tour\n# Title\n---\n> quoted\nat: a1b2c3d4\n- claude: fixed",
        "a\n\n\n    indented\n\tand a tab\n  - you: nested",
        "a\n\\> one\n\\\\two\nat\\: three\nat\\\\: four\n* five\n+ six\n-7",
        "a\n```\n- [ ] `b.rs`\n",
        "`code` first",
        "\\`code` first",
        "- [ ] a box",
        "> first\r\nsecond\rthird\u{7}",
        "[status: todo] [priority: 1]",
    ];
    for text in typed {
        edit(&env, comment(None, None, text));
        edit(
            &env,
            comment(at("x.rs", Some(3), false), Some("- [x] q\n## no"), text),
        );
        let id = read(&env).comments[0].id.clone();
        edit(&env, reply(&id, text));
    }
    let read = read(&env);
    let expected = |t: &str| {
        t.replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\u{7}', "")
            .trim()
            .to_string()
    };
    assert_eq!(read.comments.len(), 1 + 2 * typed.len());
    assert!(read.comments.iter().all(|c| !c.resolved));
    for (i, text) in typed.iter().enumerate() {
        let (whole, line) = (&read.comments[1 + 2 * i], &read.comments[2 + 2 * i]);
        assert_eq!(whole.text, expected(text));
        assert_eq!((&whole.location, &whole.quote), (&None, &None));
        assert!(whole.replies.is_empty());
        assert_eq!(line.text, expected(text));
        assert_eq!(line.location, at("x.rs", Some(3), false));
        assert_eq!(line.quote.as_deref(), Some("- [x] q## no"));
        assert_eq!(line.at.as_deref(), Some(HEAD));
        assert_eq!(read.comments[0].replies[i].by, "you");
        assert_eq!(read.comments[0].replies[i].text, expected(text));
    }
    let headings: Vec<String> = env
        .contents(PAGE)
        .lines()
        .filter(|l| l.starts_with('#'))
        .map(str::to_string)
        .collect();
    assert_eq!(headings, ["# Code review: TICK-003: Logout", "## Comments"]);
}

#[test]
fn any_path_is_read_back_as_it_was() {
    let env = space();
    let places = [
        at("a b/c:d.rs", Some(4), false),
        at("a b/c:d.rs", Some(4), true),
        at("notes:3", None, false),
        at("notes:3", Some(9), false),
        at("notes:-3", None, false),
        at("odd`name``.rs", Some(1), false),
        at("`ticks`", None, false),
        at(" spaced ", None, false),
        at("Makefile", None, false),
        at("été/日本.rs", Some(2), false),
    ];
    for place in &places {
        edit(&env, comment(place.clone(), None, "`x` is odd"));
        edit(&env, viewed(&place.as_ref().unwrap().path, true));
    }
    let read = read(&env);
    let found: Vec<_> = read.comments.iter().map(|c| c.location.clone()).collect();
    assert_eq!(found, places);
    assert!(read.comments.iter().all(|c| c.text == "`x` is odd"));
    let mut paths: Vec<String> = places.iter().map(|p| p.clone().unwrap().path).collect();
    paths.dedup();
    assert_eq!(ticked(&read), paths);
}

#[test]
fn only_open_comments_that_arent_suggestions_block_approve() {
    let read = comments(
        "\n- [ ] `a.rs:1` Why?\n- [x] `a.rs:2` Done.\n- [ ] `a.rs:3` NBD: a shorter name?\n- [ ] nbd:typed fast\n- [x] NBD: done too\n- [ ] `a.rs:4` Not NBD: fix it\n- [ ] Answered\n  - claude: fixed\n- [ ] é—é\n",
    );

    let read: Vec<_> = read
        .iter()
        .map(|c| (c.text.as_str(), c.nit, c.blocking))
        .collect();
    assert_eq!(
        read,
        [
            ("Why?", false, true),
            ("Done.", false, false),
            ("a shorter name?", true, false),
            ("typed fast", true, false),
            ("done too", true, false),
            ("Not NBD: fix it", false, true),
            ("Answered", false, true),
            ("é—é", false, true),
        ]
    );
}

#[test]
fn a_suggestion_is_written_with_its_nbd_and_read_without() {
    let env = space();
    let page = edit(&env, comment(None, None, "NBD: shorter?\nOr not."));
    assert_eq!(page.comments[0].text, "shorter?\nOr not.");
    assert!(page.comments[0].nit);
    assert!(
        env.contents(PAGE)
            .contains("\n- [ ] NBD: shorter?\n  Or not.\n")
    );
    // Its id still finds it.
    let page = edit(&env, resolve(&page.comments[0].id, true));
    assert!(page.comments[0].resolved);
}

#[test]
fn a_comment_that_says_nothing_or_is_nowhere_is_refused() {
    let env = space();
    let refused = |e| edit_of(&env, TICKET, e).unwrap_err();
    assert_eq!(
        refused(comment(None, None, " \n\t")),
        "the comment is empty"
    );
    assert_eq!(
        refused(comment(None, None, "nbd: \n")),
        "the comment is empty"
    );
    for path in ["", "/etc/passwd", "../a", "a/../b", "a\nb", "a//b"] {
        let error = refused(comment(at(path, None, false), None, "x"));
        assert!(
            error.ends_with("isn't the path of a file in the repo"),
            "{error}"
        );
        assert_eq!(refused(viewed(path, true)), error);
    }
    let bad = ReviewEdit::Comment {
        location: None,
        quote: None,
        at: "HEAD".to_string(),
        text: "x".to_string(),
    };
    assert_eq!(
        refused(bad),
        "`HEAD` isn't a commit's SHA (7 to 64 hex digits)"
    );
    assert_eq!(read(&env).path, None);
}

#[test]
fn what_agents_write_by_hand_is_read_kindly_and_loses_nothing() {
    let read = comments(
        "Some prose.\n* [ ] a.rs is fine\n    > odd order\n    at: soon\n    - see: this\n      - you: not a reply, it is deeper\n    at: a1b2c3d4\n\n    still the reply\n- a plain item\n  - claude: nobody's\n- [X] `a.rs:3`\n\tthe text below\n\t> q1\n\t> q2\n\tat: A1B2C3D\n\n### Later\n- [ ] `a.rs`b is no location\n- [ ]\n\n## Tour\n\n- [ ] not a comment\n  - claude: nor this\n",
    );
    let texts: Vec<&str> = read.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "a.rs is fine\n  at: soon",
            "the text below",
            "`a.rs`b is no location",
            ""
        ]
    );
    assert_eq!(read[0].quote.as_deref(), Some("odd order"));
    assert_eq!(read[0].at, None);
    let said: Vec<(&str, &str)> = read[0]
        .replies
        .iter()
        .map(|r| (r.by.as_str(), r.text.as_str()))
        .collect();
    assert_eq!(
        said,
        [(
            "see",
            "this\n- you: not a reply, it is deeper\nat: a1b2c3d4\n\nstill the reply"
        )]
    );
    assert!(read[1].resolved);
    assert_eq!(read[1].location, at("a.rs", Some(3), false));
    assert_eq!(read[1].quote.as_deref(), Some("q1\nq2"));
    assert_eq!(read[1].at.as_deref(), Some("a1b2c3d"));
}

#[test]
fn the_rest_of_the_page_is_left_alone() {
    let env = space();
    let tour = "## Tour\n\n### 1. The schema\n\nWhy first.\n\n```\n## Comments\n- [ ] not one\n```\n\nhunks: `a.rs:1-4`\n\n";
    let text = page("").replace(
        "## Comments\n",
        &format!("{tour}## Comments\n\nNo comments yet.\n\n## Notes\n\nMine.\n"),
    );
    env.put(PAGE, &text);

    edit(&env, comment(None, None, "One"));
    edit(&env, comment(None, None, "Two"));

    assert_eq!(
        env.contents(PAGE),
        text.replace(
            "No comments yet.\n",
            &format!("No comments yet.\n\n- [ ] One\n  at: {HEAD}\n- [ ] Two\n  at: {HEAD}\n")
        )
    );

    // Without the section, it goes last.
    let bare = text.split("## Comments\n\nNo").next().unwrap().trim_end();
    env.put(PAGE, bare);
    edit(&env, comment(None, None, "One"));
    assert_eq!(
        env.contents(PAGE),
        format!("{bare}\n\n## Comments\n\n- [ ] One\n  at: {HEAD}\n")
    );
}

#[test]
fn lines_end_as_the_files_do() {
    let env = space();
    env.put(PAGE, &page("\n- [ ] One\n\n  more\n").replace('\n', "\r\n"));
    let id = read(&env).comments[0].id.clone();
    assert_eq!(read(&env).comments[0].text, "One\n\nmore");

    edit(&env, reply(&id, "a\nb"));
    edit(&env, resolve(&id, true));
    edit(&env, viewed("a.rs", true));
    edit(&env, comment(None, None, "Two\nlines"));

    let expected = page(&format!(
        "\n- [x] One\n\n  more\n  - you: a\n    b\n- [ ] Two\n  lines\n  at: {HEAD}\n"
    ))
    .replace("viewed: []", "viewed: [a.rs@a1b2c3d4e5f6]")
    .replace('\n', "\r\n");
    assert_eq!(env.contents(PAGE), expected);

    // A last line with no ending is still a line of its own.
    env.put(PAGE, page("\n- [ ] One").as_str());
    let id = read(&env).comments[0].id.clone();
    edit(&env, reply(&id, "a"));
    edit(&env, comment(None, None, "Two"));
    assert_eq!(
        env.contents(PAGE),
        page(&format!("\n- [ ] One\n  - you: a\n- [ ] Two\n  at: {HEAD}"))
    );
}

#[test]
fn a_comment_is_found_again_after_an_agent_wrote_to_the_page() {
    let env = space();
    env.put(PAGE, &page("\n- [ ] `a.rs:1` One\n- [ ] `b.rs:2` Two\n"));
    let two = read(&env).comments[1].id.clone();

    // The agent answered the first and the second: the second moved.
    env.put(
        PAGE,
        &page("\n- [x] `a.rs:1` One\n  - claude: fixed in a1b2c3d\n- [ ] `b.rs:2` Two\n  - claude: why?\n"),
    );
    let after = edit(&env, reply(&two, "Because."));
    let said: Vec<&str> = after.comments[1]
        .replies
        .iter()
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(said, ["why?", "Because."]);

    // Gone, or saying something else: refused, nothing written.
    let other = page("\n- [ ] `a.rs:1` One\n- [ ] `b.rs:2` Two, or three\n");
    env.put(PAGE, &other);
    assert_eq!(
        edit_of(&env, TICKET, resolve(&two, true)).unwrap_err(),
        "that comment isn't on the Page any more, or says something else now"
    );
    assert_eq!(env.contents(PAGE), other);

    // Moved, and there are two of it.
    env.put(
        PAGE,
        &page("\n\n\n- [ ] `b.rs:2` Two\n- [ ] `b.rs:2` Two\n"),
    );
    assert_eq!(
        edit_of(&env, TICKET, reply(&two, "x")).unwrap_err(),
        "the Page moved, and more than one comment says that now"
    );
}

#[test]
fn a_tick_says_the_commit_it_was_made_at_and_another_replaces_it() {
    let env = space();
    env.put(
        PAGE,
        &page("").replace(
            "viewed: []",
            "viewed: [by-hand.ts, a.ts@a1b2c3d4e5f6, \"@b c@x.ts@A1B2C3D\"]",
        ),
    );
    let read_as = |page: &ReviewPage| -> Vec<(String, String)> {
        page.viewed
            .iter()
            .map(|v| (v.path.clone(), v.at.clone().unwrap_or_default()))
            .collect()
    };
    let tick = |path: &str, at: &str| (path.to_string(), at.to_string());
    assert_eq!(
        read_as(&read(&env)),
        [
            tick("by-hand.ts", ""),
            tick("a.ts", "a1b2c3d4e5f6"),
            tick("@b c@x.ts", "a1b2c3d")
        ]
    );

    edit(&env, viewed_at("a.ts", true, BASE));
    edit(&env, viewed_at("by-hand.ts", true, BASE));
    edit(&env, viewed_at("@b c@x.ts", false, BASE));

    assert!(
        env.contents(PAGE)
            .contains("\nviewed: [a.ts@3f9c2d1e8b7a, by-hand.ts@3f9c2d1e8b7a]\n")
    );
    assert_eq!(
        edit_of(&env, TICKET, viewed_at("a.ts", true, "--all")).unwrap_err(),
        "`--all` isn't a commit's SHA (7 to 64 hex digits)"
    );
}

#[test]
fn a_viewed_list_slate_cant_read_is_not_written_over() {
    for list in ["viewed: nothing yet", "viewed:\n  - a.rs", "viewed: [\"a]"] {
        let env = space();
        let text = page("").replace("viewed: []", list);
        env.put(PAGE, &text);
        assert!(read(&env).viewed.is_empty());
        assert!(
            edit_of(&env, TICKET, viewed("b.rs", true)).is_err(),
            "{list}"
        );
        assert_eq!(env.contents(PAGE), text);
    }
    let env = space();
    env.put(
        PAGE,
        &page("").replace("viewed: []", "viewed: ['it''s, a.rs', b c.rs , \"d\\\"\"]"),
    );
    assert_eq!(ticked(&read(&env)), ["it's, a.rs", "b c.rs", "d\""]);
}

#[test]
fn a_moved_plan_and_a_renamed_ticket_keep_their_page() {
    let env = space();
    edit(&env, comment(None, None, "One"));

    // Filed to another folder: `page:` still names the old one.
    let moved = TICKET.replace("aeris/plans/2026-01-14-auth", "aeris/plans/login");
    for path in [PLAN, TICKET, PAGE] {
        let to = path.replace("aeris/plans/2026-01-14-auth", "aeris/plans/login");
        notes(&env).move_page(path, &to, Author::User).unwrap();
    }
    let found = notes(&env).code_review_page(&moved).unwrap();
    assert_eq!(found.comments.len(), 1);

    let renamed = moved.replace("logout", "sign-out");
    notes(&env)
        .move_page(&moved, &renamed, Author::User)
        .unwrap();
    let found = notes(&env).code_review_page(&renamed).unwrap();
    assert_eq!(found.comments.len(), 1);
}

#[test]
fn of_two_pages_for_one_ticket_the_first_is_always_used() {
    let env = space();
    let of = |path: &str, text: &str| env.put(path, &page(&format!("\n- [ ] {text}\n")));
    of(&PAGE.replace("01-16", "01-20"), "Later");
    of(PAGE, "First");
    // Another ticket's, and a report of check's, are neither.
    env.put(
        &PAGE.replace("01-16", "01-01"),
        &page("\n- [ ] Other\n").replace(TICKET, &TICKET.replace("TICK-003-logout", "TICK-004")),
    );
    env.put(&TICKET.replace("TICK-003-logout", "TICK-004"), "# 4\n");
    env.put(
        &PAGE.replace("01-16", "01-02"),
        &page("\n- [ ] Report\n").replace("code-review", "review"),
    );

    let found = edit(&env, comment(None, None, "Second"));

    assert_eq!(found.path.as_deref(), Some(PAGE));
    let texts: Vec<&str> = found.comments.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(texts, ["First", "Second"]);
}

#[test]
fn a_code_review_page_is_no_card_no_task_and_not_in_review() {
    let env = space();
    env.put(
        PAGE,
        &page("\n- [ ] `a.rs` Do it [status: todo]\n").replace("viewed: []", "status: todo"),
    );
    env.put(&PAGE.replace("-code", "-other"), "---\ntype: review\n---\n");
    let space = notes(&env);

    let cards = space.linked_page_cards().unwrap();
    let paths: Vec<&str> = cards.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, [PLAN, TICKET, SMALL]);
    let tasks = space
        .cards(&Default::default(), "2026-01-16".parse().unwrap())
        .unwrap();
    assert!(tasks.iter().all(|t| t.path != PAGE), "{tasks:?}");

    // Nor is one made by moving it.
    let text = env.contents(PAGE);
    let edit = PageEdit {
        done: Some(true),
        ..Default::default()
    };
    let refused = space.set_page(PAGE, &edit, Author::User, "2026-01-16".parse().unwrap());
    assert!(refused.unwrap_err().to_string().contains("never a card"));
    assert_eq!(env.contents(PAGE), text);

    let git = |args: &[&str]| {
        let run = std::process::Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(env.dir())
            .output();
        assert!(run.unwrap().status.success(), "git {args:?}");
    };
    git(&["init", "--quiet"]);
    git(&["commit", "--quiet", "--allow-empty", "-m", "Start"]);
    let now = slate_core::history::now().as_secs() as i64;
    let changed = |path: String| Uncommitted {
        path,
        by: By::Claude,
        time: now,
    };
    let config = env.config();
    let listed = Review::of(&config, &space).unwrap().list(
        now,
        &[
            changed(PAGE.to_string()),
            changed(PAGE.replace("-code", "-other")),
        ],
    );
    let paths: Vec<&str> = listed.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, [PAGE.replace("-code", "-other")]);
}
