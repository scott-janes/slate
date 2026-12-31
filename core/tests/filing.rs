//! Unfiled Pages (the Inbox's plans and notes) and filing a plan to a
//! project ("Filing a plan" in `docs/space-format/plans.md`), through
//! slate-core's public API on temp dirs with a fixed `today`.

mod support;

use jiff::civil::Date;
use slate_core::filing::{Project, Unfiled};
use slate_core::page_cards::Column;
use slate_core::pages::Author;
use support::TempSpace;

fn day(s: &str) -> Date {
    s.parse().unwrap()
}

/// An Unfiled Page; a plan's column is To do unless the test says.
fn unfiled(path: &str, title: &str, kind: &str, state: Option<&str>) -> Unfiled {
    Unfiled {
        path: path.to_string(),
        title: title.to_string(),
        kind: kind.to_string(),
        state: state.map(str::to_string),
        column: (kind == "plan").then_some(Column::Todo),
    }
}

#[test]
fn unfiled_lists_the_inbox_plans_and_notes_but_not_its_cards_page() {
    let env = TempSpace::new();
    env.put(
        "inbox/csv-import.md",
        "---\ntype: plan\nstate: draft\n---\n# CSV import\n",
    );
    env.put("inbox/reading-list-sync.md", "Some idea\n");
    env.put(
        "inbox/budget/plan.md",
        "---\nstate: grilled\n---\n# Budgets\n",
    );
    env.put(
        "inbox/budget/grill/round-01.md",
        "---\ntype: grill-round\n---\n",
    );
    env.put("inbox/cards.md", "* [ ] A [status: awaiting-you]\n");
    env.put("projects/slate/plans/v1/plan.md", "# v1\n");
    let notes = env.spaces().get(None).unwrap().clone();

    assert_eq!(
        notes.unfiled().unwrap(),
        vec![
            unfiled("inbox/budget/plan.md", "Budgets", "plan", Some("grilled")),
            Unfiled {
                column: Some(Column::AwaitingYou),
                ..unfiled("inbox/csv-import.md", "CSV import", "plan", Some("draft"))
            },
            unfiled(
                "inbox/reading-list-sync.md",
                "reading-list-sync",
                "note",
                None
            ),
        ]
    );
}

#[test]
fn unfiled_reads_a_capitalised_inbox_and_is_empty_without_one() {
    let env = TempSpace::new();
    assert_eq!(notes_of(&env).unfiled().unwrap(), vec![]);

    env.put("Inbox/idea.md", "---\ntype: note\n---\n# An idea\n");
    assert_eq!(
        notes_of(&env).unfiled().unwrap(),
        vec![unfiled("Inbox/idea.md", "An idea", "note", None)]
    );
}

fn notes_of(env: &TempSpace) -> slate_core::spaces::Space {
    env.spaces().get(None).unwrap().clone()
}

#[test]
fn projects_are_the_folders_in_projects_with_their_plan_counts() {
    let env = TempSpace::new();
    env.put("projects/slate/plans/v1/plan.md", "# v1\n");
    env.put("projects/slate/plans/v2/plan.md", "# v2\n");
    env.put("projects/budget-app/README.md", "# Budget\n");
    env.put("notes/a.md", "# A\n");

    assert_eq!(
        notes_of(&env).projects().unwrap(),
        vec![
            Project {
                name: "budget-app".into(),
                folder: "projects/budget-app".into(),
                plans: 0
            },
            Project {
                name: "slate".into(),
                folder: "projects/slate".into(),
                plans: 2
            },
        ]
    );
}

#[test]
fn filing_a_one_page_plan_makes_its_folder_in_the_project_and_sets_project() {
    let env = TempSpace::new();
    env.put(
        "inbox/csv-import.md",
        "---\nuid: k3f9x2qa\ntype: plan\nstate: draft\ncreated: 2026-12-20\n---\n# CSV import\n",
    );
    env.put("projects/budget-app/README.md", "# Budget\n");
    let config = env.config();
    let notes = notes_of(&env);
    config.pin(&notes, "inbox/csv-import.md").unwrap();

    let filed = config
        .file_plan(
            &notes,
            "inbox/csv-import.md",
            "budget-app",
            Author::User,
            day("2026-12-24"),
        )
        .unwrap();

    let to = "projects/budget-app/plans/2026-12-20-csv-import/plan.md";
    assert_eq!(filed.plan, to);
    assert_eq!(
        env.contents(to),
        "---\nuid: k3f9x2qa\ntype: plan\nstate: draft\ncreated: 2026-12-20\nproject: budget-app\n---\n# CSV import\n"
    );
    assert!(!env.dir().join("inbox/csv-import.md").exists());
    // Its UID still finds it, and its pin followed it.
    assert_eq!(notes.locate("k3f9x2qa").unwrap().as_str(), to);
    assert_eq!(config.pins(&notes).unwrap(), vec![to.to_string()]);
    assert_eq!(
        filed
            .moved
            .iter()
            .map(|m| (m.from.as_str(), m.to.as_str()))
            .collect::<Vec<_>>(),
        vec![("inbox/csv-import.md", to)]
    );
}

#[test]
fn filing_a_plan_folder_moves_every_page_in_it_to_a_new_project() {
    let env = TempSpace::new();
    env.put(
        "inbox/2026-12-02-budgets/plan.md",
        "---\ntype: plan\nproject: old\n---\n# Budgets\n",
    );
    env.put(
        "inbox/2026-12-02-budgets/grill/round-01.md",
        "---\ntype: grill-round\n---\nSee [the plan](../plan.md)\n",
    );
    let notes = notes_of(&env);

    let filed = env
        .config()
        .file_plan(
            &notes,
            "inbox/2026-12-02-budgets/plan.md",
            "budget-app",
            Author::User,
            day("2026-12-24"),
        )
        .unwrap();

    let folder = "projects/budget-app/plans/2026-12-02-budgets";
    assert_eq!(filed.plan, format!("{folder}/plan.md"));
    assert_eq!(
        env.contents(&format!("{folder}/plan.md")),
        "---\ntype: plan\nproject: budget-app\n---\n# Budgets\n"
    );
    assert_eq!(
        env.contents(&format!("{folder}/grill/round-01.md")),
        "---\ntype: grill-round\n---\nSee [the plan](../plan.md)\n"
    );
    assert!(!env.dir().join("inbox/2026-12-02-budgets").exists());
    assert_eq!(notes.unfiled().unwrap(), vec![]);
}

#[test]
fn a_plan_name_without_a_date_gets_today_and_a_slug() {
    let env = TempSpace::new();
    env.put("Inbox/Draft slate modes plan.md", "# Modes\n");
    env.put("Projects/slate/plans/v1/plan.md", "# v1\n");
    let notes = notes_of(&env);

    let filed = env
        .config()
        .file_plan(
            &notes,
            "Inbox/Draft slate modes plan.md",
            "slate",
            Author::User,
            day("2026-12-24"),
        )
        .unwrap();

    assert_eq!(
        filed.plan,
        "Projects/slate/plans/2026-12-24-draft-slate-modes-plan/plan.md"
    );
    assert_eq!(
        env.contents(&filed.plan),
        "---\nproject: slate\n---\n# Modes\n"
    );
}

#[test]
fn filing_refuses_a_bad_project_name_or_a_plan_already_there_and_moves_nothing() {
    let env = TempSpace::new();
    env.put("inbox/2026-01-01-a.md", "# A\n");
    env.put("projects/p/plans/2026-01-01-a/plan.md", "# taken\n");
    let config = env.config();
    let notes = notes_of(&env);
    let file = |project: &str| {
        config
            .file_plan(
                &notes,
                "inbox/2026-01-01-a.md",
                project,
                Author::User,
                day("2026-12-24"),
            )
            .unwrap_err()
            .to_string()
    };

    assert!(file("").contains("project name"), "{}", file(""));
    assert!(file("a/b").contains("project name"), "{}", file("a/b"));
    assert!(file("..").contains("project name"), "{}", file(".."));
    assert!(file("p").contains("already"), "{}", file("p"));
    assert_eq!(env.contents("inbox/2026-01-01-a.md"), "# A\n");
}

#[test]
fn filing_a_plan_folder_takes_its_assets_and_leaves_nothing_behind() {
    let env = TempSpace::new();
    env.put(
        "inbox/2026-12-02-budgets/plan.md",
        "# Budgets\n\n![](assets/budgets-1.png)\n",
    );
    env.put("inbox/2026-12-02-budgets/assets/budgets-1.png", "PNG");
    let config = env.config();
    let notes = notes_of(&env);
    config
        .pin(&notes, "inbox/2026-12-02-budgets/plan.md")
        .unwrap();

    config
        .file_plan(
            &notes,
            "inbox/2026-12-02-budgets/plan.md",
            "budget-app",
            Author::User,
            day("2026-12-24"),
        )
        .unwrap();

    let folder = "projects/budget-app/plans/2026-12-02-budgets";
    assert_eq!(
        env.contents(&format!("{folder}/assets/budgets-1.png")),
        "PNG"
    );
    assert!(!env.dir().join("inbox/2026-12-02-budgets").exists());
    assert_eq!(
        config.pins(&notes).unwrap(),
        vec![format!("{folder}/plan.md")]
    );
}

#[test]
fn filing_a_one_page_plan_takes_the_images_it_links() {
    let env = TempSpace::new();
    env.put(
        "inbox/csv-import.md",
        "# CSV\n\n![](assets/csv-import-1.png)\n",
    );
    env.put("inbox/assets/csv-import-1.png", "PNG");
    env.put("inbox/assets/other-1.png", "other");
    let notes = notes_of(&env);

    let filed = env
        .config()
        .file_plan(
            &notes,
            "inbox/csv-import.md",
            "p",
            Author::User,
            day("2026-12-24"),
        )
        .unwrap();

    let folder = filed.plan.strip_suffix("/plan.md").unwrap();
    assert_eq!(
        env.contents(&format!("{folder}/assets/csv-import-1.png")),
        "PNG"
    );
    assert!(!env.dir().join("inbox/assets/csv-import-1.png").exists());
    assert_eq!(env.contents("inbox/assets/other-1.png"), "other");
}

#[cfg(unix)]
#[test]
fn a_plan_folder_is_filed_whole_or_not_at_all() {
    use std::os::unix::fs::PermissionsExt;
    let env = TempSpace::new();
    env.put("inbox/2026-12-02-budgets/plan.md", "# Budgets\n");
    env.put("inbox/2026-12-02-budgets/zz-notes.md", "notes\n");
    // A Page that can't be read (sorted after plan.md).
    let locked = env.dir().join("inbox/2026-12-02-budgets/zz-notes.md");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let notes = notes_of(&env);

    let filed = env.config().file_plan(
        &notes,
        "inbox/2026-12-02-budgets/plan.md",
        "budget-app",
        Author::User,
        day("2026-12-24"),
    );

    let folder = "projects/budget-app/plans/2026-12-02-budgets";
    let at = |root: &str| {
        ["plan.md", "zz-notes.md"].map(|p| env.dir().join(format!("{root}/{p}")).exists())
    };
    let (source, target) = (at("inbox/2026-12-02-budgets"), at(folder));
    assert!(
        source == [true, true] && target == [false, false]
            || source == [false, false] && target == [true, true],
        "half filed: {filed:?} source {source:?} target {target:?}"
    );
    let moved = if target[1] {
        format!("{folder}/zz-notes.md")
    } else {
        "inbox/2026-12-02-budgets/zz-notes.md".into()
    };
    std::fs::set_permissions(
        env.dir().join(moved),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();
}
