//! Templates through slate-core's public API: listing built-in and Space
//! templates, and creating Pages from them, in a Space in a temp dir.

mod support;

use std::collections::BTreeMap;

use jiff::civil::date;
use slate_core::pages::Author;
use slate_core::templates::{NewPage, TemplateSource};
use support::{TempSpace, block, example, page_of};

fn new_page(template: &str, title: &str, project: Option<&str>) -> NewPage {
    NewPage {
        template: template.to_string(),
        title: title.to_string(),
        project: project.map(str::to_string),
        values: BTreeMap::new(),
        path: None,
    }
}

const BUILT_INS: [&str; 8] = [
    "Plan",
    "Grill round",
    "Spec",
    "Ticket",
    "Review",
    "Retro",
    "Handoff",
    "ADR",
];

#[test]
fn a_space_template_creates_a_page_in_the_inbox_with_placeholders_filled() {
    let space = TempSpace::new();
    space.put(&page_of("template-page"), &block("template-page", "Input"));
    std::fs::create_dir_all(space.dir().join("Inbox")).unwrap();
    let spaces = space.spaces();

    let written = spaces
        .default_space()
        .create_from_template(
            &new_page("Decision", "Cache layer", Some("aeris")),
            date(2026, 1, 14),
            Author::Agent("claude".to_string()),
        )
        .unwrap();

    // "Created from `template-page` with title `Cache layer`, project `aeris`,
    // at `Inbox/Cache layer.md`"
    assert_eq!(written.path(), "Inbox/Cache layer.md");
    assert!(written.created());
    assert_eq!(written.by(), &Author::Agent("claude".to_string()));
    let expected = &example("template-create")[0].text;
    assert_eq!(&space.contents("Inbox/Cache layer.md"), expected);
}

#[test]
fn the_built_ins_are_listed_in_order_without_space_templates() {
    let space = TempSpace::new();

    let templates = space.spaces().default_space().templates().unwrap();

    let listed: Vec<(&str, TemplateSource)> =
        templates.iter().map(|t| (t.name(), t.source())).collect();
    let expected: Vec<(&str, TemplateSource)> = BUILT_INS
        .iter()
        .map(|n| (*n, TemplateSource::BuiltIn))
        .collect();
    assert_eq!(listed, expected);
}

#[test]
fn a_space_template_overrides_a_built_in_of_the_same_name_ignoring_case() {
    let space = TempSpace::new();
    // Page: `templates/spec.md` with frontmatter `type: template`
    space.put(
        "templates/spec.md",
        "---\ntype: template\npage_type: spec\n---\n# Our spec: {{title}}\n",
    );
    space.put(&page_of("template-page"), &block("template-page", "Input"));
    space.put("templates/README.md", "# How to write templates\n");
    let spaces = space.spaces();

    let templates = spaces.default_space().templates().unwrap();

    // Reads as: templates: { Spec: space, Plan: built-in }
    let source = |name: &str| {
        templates
            .iter()
            .find(|t| t.name() == name)
            .map(|t| t.source())
    };
    assert_eq!(source("Spec"), Some(TemplateSource::Space));
    assert_eq!(source("Plan"), Some(TemplateSource::BuiltIn));
    assert_eq!(source("Decision"), Some(TemplateSource::Space));
    assert_eq!(source("README"), None, "not `type: template`");
    assert_eq!(templates.len(), 9);
    let spec = templates.iter().find(|t| t.name() == "Spec").unwrap();
    assert_eq!(spec.path(), Some("templates/spec.md"));
    assert_eq!(spec.page_type(), Some("spec"));

    spaces
        .default_space()
        .create_from_template(
            &new_page("SPEC", "Auth", None),
            date(2026, 1, 14),
            Author::User,
        )
        .unwrap();
    assert_eq!(
        space.contents("inbox/Auth.md"),
        "---\ntype: spec\n---\n# Our spec: Auth\n"
    );
}

#[test]
fn the_inbox_is_inbox_unless_only_capital_inbox_exists() {
    for (folders, expected) in [
        (&[][..], "inbox/Idea.md"),
        (&["Inbox"][..], "Inbox/Idea.md"),
        (&["inbox"][..], "inbox/Idea.md"),
    ] {
        let space = TempSpace::new();
        for folder in folders {
            std::fs::create_dir_all(space.dir().join(folder)).unwrap();
        }

        let written = space
            .spaces()
            .default_space()
            .create_from_template(
                &new_page("Plan", "Idea", None),
                date(2026, 1, 14),
                Author::User,
            )
            .unwrap();

        assert_eq!(written.path(), expected, "{folders:?}");
    }
}

#[test]
fn a_target_path_is_a_page_or_a_folder_and_the_title_makes_a_safe_file_name() {
    let space = TempSpace::new();
    let spaces = space.spaces();
    let notes = spaces.default_space();
    let create = |title: &str, path: Option<&str>| {
        let mut new = new_page("Retro", title, Some("aeris"));
        new.path = path.map(str::to_string);
        notes
            .create_from_template(&new, date(2026, 1, 14), Author::User)
            .map(|w| w.path().to_string())
    };

    assert_eq!(
        create("Week 2", Some("projects/aeris/retros/2026-01-14.md")).unwrap(),
        "projects/aeris/retros/2026-01-14.md"
    );
    assert_eq!(
        create("Week 3", Some("projects/aeris/retros")).unwrap(),
        "projects/aeris/retros/Week 3.md"
    );
    // Windows allows no `:` in a file name.
    let safe = if cfg!(windows) {
        "inbox/a-b- c.md"
    } else {
        "inbox/a-b: c.md"
    };
    assert_eq!(create("a/b: c", None).unwrap(), safe);
}

#[test]
fn creating_over_an_existing_page_fails_and_changes_nothing() {
    let space = TempSpace::new();
    space.put("inbox/Idea.md", "mine\n");

    let error = space
        .spaces()
        .default_space()
        .create_from_template(
            &new_page("Plan", "Idea", None),
            date(2026, 1, 14),
            Author::User,
        )
        .unwrap_err()
        .to_string();

    assert!(
        error.contains("inbox/Idea.md") && error.contains("exists"),
        "{error}"
    );
    assert_eq!(space.contents("inbox/Idea.md"), "mine\n");
}

#[test]
fn an_unknown_template_is_an_error_listing_the_templates() {
    let space = TempSpace::new();

    let error = space
        .spaces()
        .default_space()
        .create_from_template(
            &new_page("Memo", "x", None),
            date(2026, 1, 14),
            Author::User,
        )
        .unwrap_err()
        .to_string();

    assert!(error.contains("`Memo`"), "{error}");
    for name in BUILT_INS {
        assert!(error.contains(name), "{error}");
    }
}

#[test]
fn other_placeholders_come_from_the_caller_and_unfilled_ones_stay() {
    let space = TempSpace::new();
    space.put(
        "templates/Note.md",
        "---\ntype: template\nowner: {{owner}}\n---\n# {{title}} for {{who}} ({{project}})\n",
    );
    let mut new = new_page("Note", "Hi", None);
    new.values.insert("owner".to_string(), "scott".to_string());

    space
        .spaces()
        .default_space()
        .create_from_template(&new, date(2026, 1, 14), Author::User)
        .unwrap();

    // Without `page_type`, the `type:` line is removed.
    assert_eq!(
        space.contents("inbox/Hi.md"),
        "---\nowner: scott\n---\n# Hi for {{who}} ()\n"
    );
}

#[test]
fn the_ticket_built_in_matches_the_sw_ticket_shape() {
    let space = TempSpace::new();
    let mut new = new_page("Ticket", "Pages", Some("slate"));
    new.values = [
        ("plan", "2026-12-24-v1"),
        ("id", "TICK-002"),
        ("spec", "SPEC-001"),
        ("branch", "main"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    new.path = Some("Projects/slate/plans/2026-12-24-v1/tickets/TICK-002-pages.md".to_string());

    space
        .spaces()
        .default_space()
        .create_from_template(&new, date(2026, 12, 24), Author::User)
        .unwrap();

    assert_eq!(
        space.contents("Projects/slate/plans/2026-12-24-v1/tickets/TICK-002-pages.md"),
        "---
type: ticket
project: slate
plan: 2026-12-24-v1
id: TICK-002
spec: SPEC-001
blocked_by: []
branch: main
status: todo
created: 2026-12-24
---
# TICK-002: Pages

* [ ] Build TICK-002 [status: awaiting-you]

**What to build:**

**Blocked by:** none

**Branch:** `main`

## Acceptance criteria
"
    );
}

#[test]
fn the_grill_round_built_in_is_one_open_round_card() {
    let space = TempSpace::new();
    let mut new = new_page("grill round", "auth flow", Some("aeris"));
    new.values = [("plan", "2026-01-14-auth"), ("round", "1")]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    new.path = Some("projects/aeris/plans/2026-01-14-auth/grill/round-01.md".to_string());

    space
        .spaces()
        .default_space()
        .create_from_template(&new, date(2026, 1, 14), Author::User)
        .unwrap();

    let text = space.contents("projects/aeris/plans/2026-01-14-auth/grill/round-01.md");
    assert_eq!(
        text,
        "---
type: grill-round
project: aeris
plan: 2026-01-14-auth
round: 1
status: awaiting-you
---
# Grill — round 1 (auth flow)

Answer here: tick to accept the suggestion, or type your own on the
`answer:` line first, then tick.

* [ ] **Q1 — ?**
  * suggestion:
  * answer:
"
    );
    let round = slate_core::grill::parse_round(&text).unwrap();
    assert_eq!((round.status.as_str(), round.open()), ("awaiting-you", 1));
}

#[test]
fn every_built_in_makes_its_sw_type_with_title_date_and_project_filled() {
    let space = TempSpace::new();
    let spaces = space.spaces();
    let notes = spaces.default_space();

    for (name, page_type) in [
        ("Plan", "plan"),
        ("Grill round", "grill-round"),
        ("Spec", "spec"),
        ("Ticket", "ticket"),
        ("Review", "review"),
        ("Retro", "retro"),
        ("Handoff", "handoff"),
        ("ADR", "adr"),
    ] {
        let written = notes
            .create_from_template(
                &new_page(name, &format!("{name} page"), Some("aeris")),
                date(2026, 1, 14),
                Author::User,
            )
            .unwrap();

        let page = notes.read(written.path()).unwrap();
        let fm = page.document();
        assert_eq!(fm.get("type"), Some(page_type), "{name}");
        assert_eq!(fm.get("project"), Some("aeris"), "{name}");
        assert_eq!(fm.get("page_type"), None, "{name}");
        if name != "Grill round" {
            assert_eq!(fm.get("created"), Some("2026-01-14"), "{name}");
        }
        for placeholder in ["{{title}}", "{{date}}", "{{project}}"] {
            assert!(
                !page.text().contains(placeholder),
                "{name}: {}",
                page.text()
            );
        }
        assert!(page.text().contains(&format!("{name} page")), "{name}");
    }
}

#[cfg(unix)]
#[test]
fn a_dangling_symlink_in_templates_does_not_break_the_list() {
    let space = TempSpace::new();
    space.put(&page_of("template-page"), &block("template-page", "Input"));
    std::os::unix::fs::symlink(
        space.root().join("nowhere.md"),
        space.dir().join("templates/Broken.md"),
    )
    .unwrap();

    let templates = space.spaces().default_space().templates().unwrap();

    assert!(templates.iter().any(|t| t.name() == "Decision"));
}

#[test]
fn new_template_makes_a_space_template_page_from_the_format_doc() {
    let space = TempSpace::new();
    let spaces = space.spaces();
    let here = spaces.default_space();

    // "New template `Meeting`, at `templates/Meeting.md`"
    let written = here.create_template("Meeting", Author::User).unwrap();

    assert_eq!(written.path(), "templates/Meeting.md");
    assert_eq!(
        space.contents("templates/Meeting.md"),
        example("template-new")[0].text
    );
    let listed: Vec<_> = here
        .templates()
        .unwrap()
        .into_iter()
        .map(|t| (t.name().to_string(), t.source()))
        .collect();
    assert!(listed.contains(&("Meeting".to_string(), TemplateSource::Space)));
}

#[test]
fn a_page_from_a_new_template_has_no_type_and_its_title_and_date() {
    let space = TempSpace::new();
    let spaces = space.spaces();
    let here = spaces.default_space();
    here.create_template("Meeting", Author::User).unwrap();

    let written = here
        .create_from_template(
            &new_page("Meeting", "Standup", None),
            date(2026, 12, 24),
            Author::User,
        )
        .unwrap();

    assert_eq!(written.path(), "inbox/Standup.md");
    assert_eq!(
        space.contents("inbox/Standup.md"),
        "---\ncreated: \"2026-12-24\"\n---\n# Standup\n\n"
    );
}

#[test]
fn new_template_refuses_an_existing_page_and_an_empty_name() {
    let space = TempSpace::new();
    space.put("templates/Meeting.md", "mine\n");
    let spaces = space.spaces();
    let here = spaces.default_space();

    let taken = here.create_template("Meeting", Author::User).unwrap_err();
    let empty = here.create_template("  ", Author::User).unwrap_err();

    assert!(taken.to_string().contains("already exists"), "{taken}");
    assert!(empty.to_string().contains("name is empty"), "{empty}");
    assert_eq!(space.contents("templates/Meeting.md"), "mine\n");
}

#[test]
fn a_page_made_from_a_template_keeps_its_claude_comments() {
    let space = TempSpace::new();
    space.put(
        "templates/Decision.md",
        &block("template-claude-comment", "Input"),
    );
    std::fs::create_dir_all(space.dir().join("Inbox")).unwrap();
    let spaces = space.spaces();

    let written = spaces
        .default_space()
        .create_from_template(
            &new_page("Decision", "Cache layer", None),
            date(2026, 1, 14),
            Author::User,
        )
        .unwrap();

    assert_eq!(written.path(), "Inbox/Cache layer.md");
    let expected = &example("template-claude-comment-create")[0].text;
    assert_eq!(&space.contents("Inbox/Cache layer.md"), expected);
}
