//! Grill rounds: questions, the answer protocol and the round as one Card,
//! tested with `docs/space-format/grill-rounds.md`'s examples.

mod support;

use slate_core::cards::{self, RoundCount};
use slate_core::grill::{self, QuestionState};
use support::{block, page_of};

#[test]
fn grill_round_reads_questions_and_answer_states() {
    let round = grill::parse_round(&block("grill-round", "Input")).expect("a grill round");

    assert_eq!(round.status, "awaiting-you");
    let got: Vec<_> = round
        .questions
        .iter()
        .map(|q| {
            (
                q.id.as_str(),
                q.text.as_str(),
                q.state,
                q.suggestion.as_deref(),
                q.answer.as_str(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "Q1",
                "**Q1 — Which database?**",
                QuestionState::Accepted,
                Some("SQLite — zero ops, fits the single-node scope"),
                "",
            ),
            (
                "Q2",
                "**Q2 — Sessions: stateless JWT or server-side?**",
                QuestionState::Answered,
                Some("server-side sessions — revocation is a requirement"),
                "server-side, but keep a JWT for the mobile app",
            ),
            (
                "Q3",
                "**Q3 — Password rules?**",
                QuestionState::Open,
                Some("NIST 800-63B: length over complexity"),
                "",
            ),
        ]
    );
    assert_eq!(round.questions[1].notes, ["options: JWT · server-side"]);
    assert!(round.questions[0].notes.is_empty());
}

#[test]
fn grill_round_is_one_card_with_open_counts() {
    let id = "grill-round";
    let cards = cards::parse("notes", &page_of(id), &block(id, "Input"));

    assert_eq!(cards.len(), 1, "{cards:#?}");
    let card = &cards[0];
    // Reads as: title: "round 1: 1 of 3 open"
    assert_eq!(card.title, "round 1: 1 of 3 open");
    assert_eq!(card.status, "awaiting-you");
    assert!(!card.done);
    assert_eq!(card.done_date, None);
    assert_eq!(card.project.as_deref(), Some("aeris"));
    assert_eq!(card.kind.as_deref(), Some("grill"));
    assert_eq!(card.agent, "claude");
    assert_eq!(card.round, Some(RoundCount { open: 1, total: 3 }));
}

#[test]
fn grill_round_title_from_heading() {
    let id = "grill-round-title-from-heading";
    let cards = cards::parse("notes", &page_of(id), &block(id, "Input"));

    // Reads as: title: "Schema questions: 1 of 1 open"
    assert_eq!(cards[0].title, "Schema questions: 1 of 1 open");
}

#[test]
fn grill_multiline_answer() {
    let questions = grill::questions(&block("grill-multiline-answer", "Input"));

    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0].state, QuestionState::Answered);
    assert_eq!(
        questions[0].answer,
        "Postgres, because:\nthe reporting team already runs it\nand backups are solved"
    );
}

#[test]
fn grill_multiline_suggestion() {
    let questions = grill::questions(&block("grill-multiline-suggestion", "Input"));

    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0].state, QuestionState::Open);
    assert_eq!(
        questions[0].suggestion.as_deref(),
        Some(
            "five.\n**Standard**: Grill, then Build if small.\n**Quick**: Grill, Build, never a spec."
        )
    );
    assert_eq!(questions[0].answer, "");
    assert_eq!(
        questions[0].notes,
        ["why: most work fits one of them,\nand the rest can be set by hand"]
    );
}

#[test]
fn a_suggestion_may_start_on_the_line_under_its_bullet() {
    let questions = grill::questions(
        "* [ ] **Q1 — Which?**\n  * suggestion:\n    SQLite,\n    * zero ops\n  * answer:\n\
         * [ ] **Q2 — When?**\n  * suggestion:\n  * answer:\n",
    );

    assert_eq!(
        questions[0].suggestion.as_deref(),
        Some("SQLite,\n* zero ops")
    );
    assert_eq!(questions[1].suggestion, None);
}

#[test]
fn an_answer_or_why_indented_under_the_suggestion_is_still_read() {
    let questions = grill::questions(
        "* [x] **Q1 — Which?**\n  * suggestion: SQLite\n    * zero ops\n    * why: one node\n    * answer: Postgres\n",
    );

    assert_eq!(
        questions[0].suggestion.as_deref(),
        Some("SQLite\n* zero ops")
    );
    assert_eq!(questions[0].notes, ["why: one node"]);
    assert_eq!(questions[0].answer, "Postgres");
    assert_eq!(questions[0].state, QuestionState::Answered);
}

#[test]
fn bullets_under_a_note_stay_notes_of_their_own() {
    let questions = grill::questions(
        "* [ ] **Q1 — Which?**\n  * why: two reasons\n    * cost\n      and time\n    * size\n  * answer: a\n",
    );

    assert_eq!(
        questions[0].notes,
        ["why: two reasons", "cost\nand time", "size"]
    );
    assert_eq!(questions[0].answer, "a");
}

#[test]
fn compat_grill_question_attributes() {
    let id = "compat-grill-question-attributes";
    let input = block(id, "Input");
    let round = grill::parse_round(&input).unwrap();

    assert_eq!(round.status, "answered");
    let got: Vec<_> = round
        .questions
        .iter()
        .map(|q| (q.id.as_str(), q.text.as_str(), q.state, q.answer.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (
                "Q1",
                "**Q1 — Spaces in a config file?**",
                QuestionState::Accepted,
                ""
            ),
            (
                "Q2",
                "**Q2 — A spaces tool?**",
                QuestionState::Answered,
                "yes, and links carry the space"
            ),
        ]
    );

    let cards = cards::parse("notes", &page_of(id), &input);
    assert_eq!(cards.len(), 1, "{cards:#?}");
    assert_eq!(cards[0].title, "round 5: 0 of 2 open");
    assert_eq!(cards[0].status, "answered");
    assert!(cards[0].done);
    assert_eq!(cards[0].done_date, None);
}

#[test]
fn answered_round_card_takes_its_done_date_from_frontmatter() {
    let after = block("grill-round-answered", "After");
    let cards = cards::parse("notes", "projects/aeris/plans/p/grill/round-01.md", &after);

    assert_eq!(cards.len(), 1);
    assert!(cards[0].done);
    assert_eq!(cards[0].done_date, Some("2026-01-15".parse().unwrap()));
    assert_eq!(cards[0].round, Some(RoundCount { open: 0, total: 2 }));
}

#[test]
fn other_cards_on_a_grill_round_page_are_kind_grill() {
    let text = "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill\n\n\
                * [ ] **Q1 — Why?**\n  * suggestion: because\n  * answer:\n\n\
                ## Follow-ups\n\n  * [ ] Ask infra [status: blocked]\n";
    let cards = cards::parse("notes", "projects/aeris/plans/p/grill/round-02.md", text);

    let got: Vec<_> = cards
        .iter()
        .map(|c| (c.title.as_str(), c.kind.as_deref()))
        .collect();
    assert_eq!(
        got,
        [
            ("round 2: 1 of 1 open", Some("grill")),
            ("Ask infra", Some("grill"))
        ]
    );
}

#[test]
fn not_a_grill_round_without_the_type() {
    assert!(grill::parse_round(&block("card-minimal", "Input")).is_none());
}

// Answering, through the core API on a temp Space.

use slate_core::pages::Author;
use support::TempSpace;

const ROUND: &str = "projects/aeris/plans/p/grill/round-01.md";
const FRONTMATTER: &str =
    "---\ntype: grill-round\nproject: aeris\nround: 1\nstatus: awaiting-you\n---\n# Grill\n\n";
/// A second open question, so answering the example's doesn't finish the round.
const STILL_OPEN: &str = "* [ ] **Q9 — Still open?**\n  * suggestion: yes\n  * answer:\n";

fn answer(
    space: &TempSpace,
    question: &str,
    text: Option<&str>,
    today: &str,
) -> Result<(), String> {
    space
        .spaces()
        .get(None)
        .unwrap()
        .answer_grill(
            ROUND,
            question,
            text,
            Author::Agent("tests".into()),
            today.parse().unwrap(),
        )
        .map(|written| assert_eq!(written.path(), ROUND))
        .map_err(|e| e.to_string())
}

/// The example's question with another open one after it, so the round stays open.
fn round_with(question: &str) -> String {
    format!("{FRONTMATTER}{question}{STILL_OPEN}")
}

#[test]
fn grill_accept() {
    let space = TempSpace::new();
    space.put(ROUND, &round_with(&block("grill-accept", "Before")));

    answer(&space, "Q3", None, "2026-01-15").unwrap();

    assert_eq!(
        space.contents(ROUND),
        round_with(&block("grill-accept", "After"))
    );
}

#[test]
fn grill_answer() {
    let space = TempSpace::new();
    space.put(ROUND, &round_with(&block("grill-answer", "Before")));

    answer(
        &space,
        "Q3",
        Some("12 characters minimum, no other rules"),
        "2026-01-15",
    )
    .unwrap();

    assert_eq!(
        space.contents(ROUND),
        round_with(&block("grill-answer", "After"))
    );
}

#[test]
fn grill_round_answered() {
    let id = "grill-round-answered";
    let space = TempSpace::new();
    space.put(ROUND, &block(id, "Before"));

    answer(&space, "Q2", None, "2026-01-15").unwrap();

    assert_eq!(space.contents(ROUND), block(id, "After"));
}

#[test]
fn a_multiline_answer_is_written_as_the_format_doc_reads_it() {
    let space = TempSpace::new();
    space.put(
        ROUND,
        &round_with("* [ ] **Q1 — Which database?**\n  * suggestion: SQLite\n  * answer:\n"),
    );

    answer(
        &space,
        "Q1",
        Some("Postgres, because:\nthe reporting team already runs it\nand backups are solved"),
        "2026-01-15",
    )
    .unwrap();

    assert_eq!(
        space.contents(ROUND),
        round_with(&block("grill-multiline-answer", "Input"))
    );
}

#[test]
fn answering_replaces_an_earlier_unticked_answer_and_its_continuation_lines() {
    let space = TempSpace::new();
    space.put(
        ROUND,
        &round_with("* [ ] **Q1 — Which?**\n  * answer: maybe\n    not sure\n  * why: cost\n"),
    );

    answer(&space, "q1", Some("SQLite"), "2026-01-15").unwrap();

    assert_eq!(
        space.contents(ROUND),
        round_with("* [x] **Q1 — Which?**\n  * answer: SQLite\n  * why: cost\n")
    );
}

#[test]
fn a_question_without_an_answer_bullet_gets_one_as_its_last_nested_bullet() {
    let space = TempSpace::new();
    space.put(
        ROUND,
        &round_with("- [ ] **Q1 — Which?**\n    - options: a · b\n    - suggestion: a\n\n"),
    );

    answer(&space, "Q1", Some("b"), "2026-01-15").unwrap();

    assert_eq!(
        space.contents(ROUND),
        round_with(
            "- [x] **Q1 — Which?**\n    - options: a · b\n    - suggestion: a\n    - answer: b\n\n"
        )
    );
}

#[test]
fn answering_the_last_question_on_a_crlf_page_keeps_crlf() {
    let id = "grill-round-answered";
    let space = TempSpace::new();
    space.put(ROUND, &block(id, "Before").replace('\n', "\r\n"));

    answer(&space, "Q2", Some("NIST"), "2026-01-15").unwrap();

    assert_eq!(
        space.contents(ROUND),
        block(id, "After")
            .replace(
                "* [x] **Q2 — Password rules?**\n  * suggestion: NIST 800-63B\n  * answer:",
                "* [x] **Q2 — Password rules?**\n  * suggestion: NIST 800-63B\n  * answer: NIST"
            )
            .replace('\n', "\r\n")
    );
}

#[test]
fn compat_questions_with_attributes_are_answered_without_touching_them() {
    let space = TempSpace::new();
    let before = "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill\n\n\
                  * [ ] **Q1 — Spaces?** [status: awaiting-you] [kind: grill] [id: Q1]\n  * suggestion: yes\n  * answer:\n";
    space.put(ROUND, before);

    answer(&space, "Q1", None, "2026-12-24").unwrap();

    assert_eq!(
        space.contents(ROUND),
        "---\ntype: grill-round\nstatus: answered\ndone: 2026-12-24\n---\n# Grill\n\n\
         * [x] **Q1 — Spaces?** [status: awaiting-you] [kind: grill] [id: Q1]\n  * suggestion: yes\n  * answer:\n"
    );
}

#[test]
fn answer_errors_name_the_problem_and_the_options() {
    let space = TempSpace::new();
    let text = block("grill-round", "Input");
    space.put(ROUND, &text);
    space.put("plain.md", "# Not a round\n");
    space.put(
        "projects/aeris/plans/p/grill/round-02.md",
        "---\ntype: grill-round\nstatus: awaiting-you\n---\n* [ ] **Q1 — Which?**\n  * answer:\n",
    );

    let unknown = answer(&space, "Q7", None, "2026-01-15").unwrap_err();
    let ticked = answer(&space, "Q1", None, "2026-01-15").unwrap_err();
    let not_round = space
        .spaces()
        .get(None)
        .unwrap()
        .answer_grill(
            "plain.md",
            "Q1",
            None,
            Author::User,
            "2026-01-15".parse().unwrap(),
        )
        .unwrap_err()
        .to_string();
    let no_suggestion = space
        .spaces()
        .get(None)
        .unwrap()
        .answer_grill(
            "projects/aeris/plans/p/grill/round-02.md",
            "Q1",
            None,
            Author::User,
            "2026-01-15".parse().unwrap(),
        )
        .unwrap_err()
        .to_string();

    assert_eq!(
        unknown,
        format!("no question `Q7` in `{ROUND}`; its questions are Q1, Q2, Q3 (open: Q3)")
    );
    assert_eq!(
        ticked,
        format!("`Q1` in `{ROUND}` is already answered; the open question is Q3")
    );
    assert_eq!(
        not_round,
        "`plain.md` isn't a grill round (frontmatter `type: grill-round`)"
    );
    assert_eq!(
        no_suggestion,
        "`Q1` in `projects/aeris/plans/p/grill/round-02.md` has no suggestion to accept; give an answer"
    );
    assert_eq!(space.contents(ROUND), text);
}

#[test]
fn a_round_without_status_or_heading_infers_both() {
    let open = "---\ntype: grill-round\n---\n* [ ] **Q1 — A?**\n  * answer:\n";
    let ticked = "---\ntype: grill-round\n---\n* [x] **Q1 — A?**\n  * answer:\n";

    let open = cards::parse("notes", "grill/questions.md", open);
    let ticked = cards::parse("notes", "grill/questions.md", ticked);

    assert_eq!(open[0].title, "grill/questions: 1 of 1 open");
    assert_eq!(open[0].status, "awaiting-you");
    assert_eq!(ticked[0].status, "answered");
    assert!(ticked[0].done);
}

#[test]
fn a_blank_suggestion_is_no_suggestion_and_cannot_be_accepted() {
    let space = TempSpace::new();
    let text = round_with("* [ ] **Q1 — Which?**\n  * suggestion:   \n  * answer:\n");
    space.put(ROUND, &text);

    let question = &grill::parse_round(&text).unwrap().questions[0];
    let err = answer(&space, "Q1", None, "2026-01-15").unwrap_err();

    assert_eq!(question.suggestion, None);
    assert_eq!(
        err,
        format!("`Q1` in `{ROUND}` has no suggestion to accept; give an answer")
    );
    assert_eq!(space.contents(ROUND), text);
}

#[test]
fn the_built_in_grill_round_template_makes_a_question_that_must_be_answered() {
    let space = TempSpace::new();
    let spaces = space.spaces();
    let notes = spaces.get(None).unwrap();
    let written = notes
        .create_from_template(
            &slate_core::templates::NewPage {
                template: "Grill round".into(),
                title: "auth".into(),
                path: Some(ROUND.into()),
                ..Default::default()
            },
            "2026-01-15".parse().unwrap(),
            Author::User,
        )
        .unwrap();

    let round = grill::parse_round(&space.contents(written.path())).unwrap();
    let err = answer(&space, "Q1", None, "2026-01-15").unwrap_err();

    assert_eq!(round.questions[0].suggestion, None);
    assert_eq!(
        err,
        format!("`Q1` in `{ROUND}` has no suggestion to accept; give an answer")
    );
}

#[test]
fn a_round_with_no_questions_and_no_status_is_awaiting_you() {
    let empty = "---\ntype: grill-round\n---\n# Grill\n";

    let cards = cards::parse("notes", "grill/round-01.md", empty);

    assert_eq!(cards[0].status, "awaiting-you");
    assert!(!cards[0].done);
    assert_eq!(cards[0].title, "round 1: 0 of 0 open");
}

fn reopen(space: &TempSpace, question: &str) -> Result<(), String> {
    space
        .spaces()
        .get(None)
        .unwrap()
        .reopen_grill(ROUND, question, Author::User)
        .map(|written| assert_eq!(written.path(), ROUND))
        .map_err(|e| e.to_string())
}

fn rephrase(space: &TempSpace, question: &str) -> Result<(), String> {
    space
        .spaces()
        .get(None)
        .unwrap()
        .request_rephrase(ROUND, question, Author::User)
        .map(|written| assert_eq!(written.path(), ROUND))
        .map_err(|e| e.to_string())
}

#[test]
fn grill_reopen() {
    let id = "grill-reopen";
    let space = TempSpace::new();
    space.put(ROUND, &block(id, "Before"));

    reopen(&space, "Q2").unwrap();

    assert_eq!(space.contents(ROUND), block(id, "After"));
    let round = grill::parse_round(&space.contents(ROUND)).unwrap();
    assert_eq!(round.status, "awaiting-you");
    assert_eq!(round.questions[1].state, QuestionState::Open);
    assert_eq!(round.questions[1].answer, "");
}

#[test]
fn reopening_clears_a_multi_line_answer_so_accept_records_the_suggestion() {
    let space = TempSpace::new();
    space.put(
        ROUND,
        &round_with(
            "* [x] **Q1 — Which?**\n  * suggestion: SQLite\n  * answer: Postgres\n    because ops\n  * why: cost\n",
        ),
    );

    reopen(&space, "Q1").unwrap();
    assert_eq!(
        space.contents(ROUND),
        round_with("* [ ] **Q1 — Which?**\n  * suggestion: SQLite\n  * answer:\n  * why: cost\n")
    );
    answer(&space, "Q1", None, "2026-01-15").unwrap();

    let round = grill::parse_round(&space.contents(ROUND)).unwrap();
    assert_eq!(round.questions[0].state, QuestionState::Accepted);
    assert_eq!(round.questions[0].answer, "");
}

#[test]
fn edits_keep_every_line_of_a_multi_line_suggestion() {
    let space = TempSpace::new();
    let before = round_with(&block("grill-multiline-suggestion", "Input"));
    let ticked = before.replace("* [ ] **Q5", "* [x] **Q5");
    space.put(ROUND, &before);

    answer(&space, "Q5", None, "2026-01-15").unwrap();
    assert_eq!(space.contents(ROUND), ticked);
    reopen(&space, "Q5").unwrap();
    assert_eq!(space.contents(ROUND), before);

    answer(&space, "Q5", Some("three"), "2026-01-15").unwrap();
    assert_eq!(
        space.contents(ROUND),
        ticked.replace("by hand\n  * answer:\n", "by hand\n  * answer: three\n")
    );
    reopen(&space, "Q5").unwrap();
    assert_eq!(space.contents(ROUND), before);
}

#[test]
fn a_bullet_added_after_a_multi_line_suggestion_goes_below_all_of_it() {
    let question = "* [ ] **Q1 — Which?**\n  * suggestion: SQLite,\n    zero ops\n";
    for (edit, added) in [("answer", "answer: b"), ("rephrase", "rephrase: please")] {
        let space = TempSpace::new();
        space.put(ROUND, &round_with(question));

        if edit == "answer" {
            answer(&space, "Q1", Some("b"), "2026-01-15").unwrap();
        } else {
            rephrase(&space, "Q1").unwrap();
        }

        let text = space.contents(ROUND);
        assert!(
            text.contains(&format!(
                "\n  * suggestion: SQLite,\n    zero ops\n  * {added}\n"
            )),
            "{text}"
        );
    }
}

#[test]
fn reopening_a_question_of_an_open_round_only_unticks_its_box() {
    let space = TempSpace::new();
    space.put(ROUND, &round_with(&block("grill-accept", "After")));

    reopen(&space, "3").unwrap();

    assert_eq!(
        space.contents(ROUND),
        round_with(&block("grill-accept", "Before"))
    );
}

#[test]
fn only_ticked_questions_can_be_reopened() {
    let space = TempSpace::new();
    let text = block("grill-round", "Input");
    space.put(ROUND, &text);

    let open = reopen(&space, "Q3").unwrap_err();
    let unknown = reopen(&space, "Q7").unwrap_err();

    assert_eq!(
        open,
        format!("`Q3` in `{ROUND}` is already open; the answered questions are Q1, Q2")
    );
    assert_eq!(
        unknown,
        format!("no question `Q7` in `{ROUND}`; its questions are Q1, Q2, Q3 (open: Q3)")
    );
    assert_eq!(space.contents(ROUND), text);
}

#[test]
fn grill_rephrase() {
    let id = "grill-rephrase";
    let space = TempSpace::new();
    space.put(ROUND, &round_with(&block(id, "Before")));

    rephrase(&space, "Q3").unwrap();

    let after = round_with(&block(id, "After"));
    assert_eq!(space.contents(ROUND), after);
    // Reads as: state: open, rephrase: true, notes: []
    let q = &grill::parse_round(&after).unwrap().questions[0];
    assert_eq!(q.state, QuestionState::Open);
    assert!(q.rephrase);
    assert!(q.notes.is_empty(), "{:?}", q.notes);
}

#[test]
fn a_question_without_a_rephrase_line_does_not_ask_for_one() {
    let round = grill::parse_round(&block("grill-round", "Input")).unwrap();

    assert!(round.questions.iter().all(|q| !q.rephrase));
}

#[test]
fn asking_for_a_rephrase_again_changes_nothing_and_keeps_other_questions() {
    let id = "grill-rephrase";
    let space = TempSpace::new();
    space.put(ROUND, &round_with(&block(id, "Before")));

    rephrase(&space, "Q3").unwrap();
    rephrase(&space, "Q3").unwrap();

    assert_eq!(space.contents(ROUND), round_with(&block(id, "After")));
}

#[test]
fn a_rephrase_line_after_a_multiline_answer_is_kept_out_of_the_answer() {
    let space = TempSpace::new();
    space.put(
        ROUND,
        &round_with(
            "* [ ] **Q1 — Which?**\n  - suggestion: SQLite\n  - answer: Postgres,\n    maybe\n",
        ),
    );

    rephrase(&space, "Q1").unwrap();

    let text = space.contents(ROUND);
    assert_eq!(
        text,
        round_with(
            "* [ ] **Q1 — Which?**\n  - suggestion: SQLite\n  - answer: Postgres,\n    maybe\n  - rephrase: please\n"
        )
    );
    let q = &grill::parse_round(&text).unwrap().questions[0];
    assert_eq!(q.answer, "Postgres,\nmaybe");
    assert!(q.rephrase);
}

#[test]
fn only_open_questions_can_ask_for_a_rephrase() {
    let space = TempSpace::new();
    let text = block("grill-round", "Input");
    space.put(ROUND, &text);

    let err = rephrase(&space, "Q1").unwrap_err();

    assert_eq!(
        err,
        format!("`Q1` in `{ROUND}` is already answered; reopen it to ask for a rephrase")
    );
    assert_eq!(space.contents(ROUND), text);
}

#[test]
fn grill_errors_read_naturally_when_no_question_is_open_or_none_answered() {
    let space = TempSpace::new();
    let all_answered = "---\ntype: grill-round\nstatus: answered\n---\n# Grill\n\n\
                        * [x] **Q1 — A?**\n  * suggestion: a\n\
                        * [x] **Q2 — B?**\n  * suggestion: b\n";
    let one_open = "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill\n\n\
                    * [x] **Q1 — A?**\n  * suggestion: a\n\
                    * [ ] **Q2 — B?**\n  * suggestion: b\n";
    let none_answered = "---\ntype: grill-round\nstatus: awaiting-you\n---\n# Grill\n\n\
                         * [ ] **Q1 — A?**\n  * suggestion: a\n";
    let answer = |q: &str| {
        space
            .spaces()
            .get(None)
            .unwrap()
            .answer_grill(ROUND, q, None, Author::User, "2026-01-15".parse().unwrap())
            .unwrap_err()
            .to_string()
    };

    space.put(ROUND, all_answered);
    assert_eq!(
        answer("Q1"),
        format!(
            "`Q1` in `{ROUND}` is already answered; every question in this round is already answered"
        )
    );
    assert_eq!(
        answer("Q9"),
        format!("no question `Q9` in `{ROUND}`; its questions are Q1, Q2 (all answered)")
    );
    space.put(ROUND, one_open);
    assert_eq!(
        answer("Q1"),
        format!("`Q1` in `{ROUND}` is already answered; the open question is Q2")
    );
    space.put(ROUND, none_answered);
    assert_eq!(
        reopen(&space, "Q1").unwrap_err(),
        format!("`Q1` in `{ROUND}` is already open; no question in this round is answered yet")
    );
}
