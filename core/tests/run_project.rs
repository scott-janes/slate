//! Asking for a plan's project and repo before a run: `Space::run_place`
//! says where a run on a Page starts, or what slate must ask first (a Page
//! in a plan never runs in the Space's folder), and
//! `Space::set_run_project` records the answer (the plan's `project:` and
//! the project's `_config.md` row). Spaces in temp dirs.

mod support;

use slate_core::pages::Author;
use slate_core::run_project::{ProjectRepo, RunNeed};
use support::TempSpace;

const MAP: &str = "---\ntype: config\n---\n# Project map\n\n\
| Repo path | Slug | Base branch | Flow | Notes |\n\
|---|---|---|---|---|\n\
| ~/git/slate | slate | main | trunk | local only |\n";

fn repo(space: &TempSpace, rel: &str) -> std::path::PathBuf {
    let dir = space.home().join(rel);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A project as listed, its repo where the map says.
fn listed(name: &str, repo: Option<&str>, found: bool) -> ProjectRepo {
    ProjectRepo {
        name: name.into(),
        repo: repo.map(str::to_string),
        here: false,
        found,
    }
}

#[test]
fn a_plan_whose_project_has_a_repo_runs_there() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put("projects/slate/plans/v1/plan.md", "# V1\n");
    space.put("projects/slate/plans/v1/tickets/TICK-001-a.md", "# A\n");
    space.put("plans/x/plan.md", "---\nproject: slate\n---\n# X\n");
    space.put(
        "plans/x/tickets/TICK-002-b.md",
        "---\ntype: ticket\n---\n# B\n",
    );
    let dir = repo(&space, "git/slate");
    let spaces = space.spaces();
    let s = spaces.default_space();

    for path in [
        "projects/slate/plans/v1/plan.md",
        "projects/slate/plans/v1/tickets/TICK-001-a.md",
        "plans/x/plan.md",
        "plans/x/tickets/TICK-002-b.md",
    ] {
        let place = s.run_place(path, &space.home());
        assert_eq!(place.need, None, "{path}");
        assert_eq!(place.cwd.as_deref(), Some(dir.as_path()), "{path}");
        assert_eq!(place.project.as_deref(), Some("slate"), "{path}");
    }
}

#[test]
fn a_plan_with_no_project_asks_for_one_and_never_runs_in_the_space() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put(
        "plans/x/plan.md",
        "---\ntype: plan\nstate: draft\n---\n# X\n",
    );
    space.put(
        "plans/x/grill/round-01.md",
        "---\ntype: grill-round\n---\n# R\n",
    );
    space.put("projects/aeris/plans/a/plan.md", "# A\n");
    repo(&space, "git/slate");
    let spaces = space.spaces();
    let s = spaces.default_space();

    let place = s.run_place("plans/x/grill/round-01.md", &space.home());

    assert_eq!(place.need, Some(RunNeed::Project));
    assert_eq!(place.cwd, None);
    assert_eq!(place.project, None);
    assert_eq!(
        place.projects,
        vec![
            listed("aeris", None, false),
            listed("slate", Some("~/git/slate"), true),
        ],
        "the projects/ folders and the _config.md rows, by name"
    );
}

#[test]
fn a_project_without_a_repo_asks_for_the_repo() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put("projects/aeris/plans/a/plan.md", "# A\n");
    space.put("projects/slate/plans/v1/plan.md", "# V1\n");
    let spaces = space.spaces();
    let s = spaces.default_space();

    let no_row = s.run_place("projects/aeris/plans/a/plan.md", &space.home());
    // slate's row names ~/git/slate, which isn't there.
    let missing = s.run_place("projects/slate/plans/v1/plan.md", &space.home());

    assert_eq!(no_row.need, Some(RunNeed::Repo));
    assert_eq!(no_row.project.as_deref(), Some("aeris"));
    assert_eq!(missing.need, Some(RunNeed::Repo));
    assert_eq!(missing.cwd, None);
}

#[test]
fn a_page_outside_a_plan_still_runs_in_the_space() {
    let space = TempSpace::new();
    space.put("inbox/idea.md", "# Idea\n");
    let spaces = space.spaces();
    let s = spaces.default_space();

    let place = s.run_place("inbox/idea.md", &space.home());

    assert_eq!(place.need, None);
    assert_eq!(place.cwd, Some(space.dir()));
}

#[test]
fn picking_a_project_and_repo_writes_the_plan_and_a_new_config_row() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put(
        "plans/x/plan.md",
        "---\ntype: plan\nstate: draft\n---\n# X\n",
    );
    let dir = repo(&space, "git/aeris");
    let spaces = space.spaces();
    let s = spaces.default_space();

    let written = s
        .set_run_project(
            "plans/x/plan.md",
            "aeris",
            Some("~/git/aeris"),
            &space.config(),
            Author::Slate,
        )
        .unwrap();

    assert_eq!(written.len(), 2);
    assert_eq!(
        space.contents("plans/x/plan.md"),
        "---\ntype: plan\nstate: draft\nproject: aeris\n---\n# X\n"
    );
    assert_eq!(
        space.contents("_config.md"),
        format!("{MAP}| ~/git/aeris | aeris |  |  |  |\n")
    );
    assert_eq!(s.run_place("plans/x/plan.md", &space.home()).cwd, Some(dir));
}

#[test]
fn a_repo_for_a_project_with_a_row_replaces_only_its_repo_cell() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put("projects/slate/plans/v1/plan.md", "# V1\n");
    repo(&space, "code/slate");
    let spaces = space.spaces();
    let s = spaces.default_space();

    let written = s
        .set_run_project(
            "projects/slate/plans/v1/plan.md",
            "slate",
            Some("~/code/slate"),
            &space.config(),
            Author::Slate,
        )
        .unwrap();

    assert_eq!(written.len(), 1, "the plan is in projects/slate/ already");
    assert_eq!(
        space.contents("_config.md"),
        MAP.replace("| ~/git/slate |", "| ~/code/slate |")
    );
    assert_eq!(space.contents("projects/slate/plans/v1/plan.md"), "# V1\n");
}

#[test]
fn a_space_without_a_project_map_gets_one() {
    let space = TempSpace::new();
    space.put("plans/x/plan.md", "# X\n");
    repo(&space, "git/aeris");
    let spaces = space.spaces();
    let s = spaces.default_space();

    s.set_run_project(
        "plans/x/plan.md",
        "aeris",
        Some("~/git/aeris"),
        &space.config(),
        Author::Slate,
    )
    .unwrap();

    assert_eq!(
        space.contents("_config.md"),
        "---\ntype: config\n---\n# Project map\n\n\
| Repo path | Slug | Base branch | Flow | Review gate | Code review | Notes |\n\
|---|---|---|---|---|---|---|\n\
| ~/git/aeris | aeris |  |  |  |  |  |\n"
    );
}

#[test]
fn picking_a_project_that_has_a_repo_needs_no_repo() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put("plans/x/plan.md", "# X\n");
    repo(&space, "git/slate");
    let spaces = space.spaces();
    let s = spaces.default_space();

    let written = s
        .set_run_project(
            "plans/x/plan.md",
            "slate",
            None,
            &space.config(),
            Author::Slate,
        )
        .unwrap();

    assert_eq!(written.len(), 1);
    assert_eq!(space.contents("_config.md"), MAP);
    assert_eq!(s.run_place("plans/x/plan.md", &space.home()).need, None);
}

#[test]
fn a_repo_that_is_missing_or_the_space_itself_is_refused() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put("plans/x/plan.md", "# X\n");
    let spaces = space.spaces();
    let s = spaces.default_space();
    let inside = space.dir().join("projects");
    std::fs::create_dir_all(&inside).unwrap();
    let space_dir = space.dir().display().to_string();
    let inside_dir = inside.display().to_string();

    for (repo, why) in [
        (Some("~/nowhere"), "isn't a folder"),
        (Some(space_dir.as_str()), "the Space's folder"),
        (Some(inside_dir.as_str()), "the Space's folder"),
        (None, "has no repo"),
        (Some(""), "has no repo"),
    ] {
        let err = s
            .set_run_project(
                "plans/x/plan.md",
                "aeris",
                repo,
                &space.config(),
                Author::Slate,
            )
            .unwrap_err()
            .to_string();
        assert!(err.contains(why), "{repo:?}: {err}");
    }
    assert_eq!(space.contents("_config.md"), MAP, "nothing written");
    assert_eq!(space.contents("plans/x/plan.md"), "# X\n");
}

#[test]
fn a_project_is_a_plain_name_and_a_filed_plan_keeps_its_own() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put("plans/x/plan.md", "# X\n");
    space.put("projects/slate/plans/v1/plan.md", "# V1\n");
    let dir = repo(&space, "git/aeris");
    let repo_text = dir.display().to_string();
    let spaces = space.spaces();
    let s = spaces.default_space();

    for bad in ["", "a/b", "a|b", ".x"] {
        assert!(
            s.set_run_project(
                "plans/x/plan.md",
                bad,
                Some(&repo_text),
                &space.config(),
                Author::Slate
            )
            .is_err(),
            "{bad:?}"
        );
    }
    let err = s
        .set_run_project(
            "projects/slate/plans/v1/plan.md",
            "aeris",
            Some(&repo_text),
            &space.config(),
            Author::Slate,
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("projects/slate/"), "{err}");
}

#[test]
fn format_doc_agent_run_project() {
    let space = TempSpace::new();
    let path = support::page_of("agent-run-project");
    space.put(&path, &support::block("agent-run-project", "Before"));
    space.put("plans/csv/plan.md", "# CSV\n");
    repo(&space, "git/budget");
    let spaces = space.spaces();
    let s = spaces.default_space();

    s.set_run_project(
        "plans/csv/plan.md",
        "budget",
        Some("~/git/budget"),
        &space.config(),
        Author::Slate,
    )
    .unwrap();

    assert_eq!(
        space.contents(&path),
        support::block("agent-run-project", "After")
    );
}

#[test]
fn a_table_above_the_project_map_is_skipped_and_never_doubles_the_map() {
    let above = "---\ntype: config\n---\n# Owners\n\n\
| Who | Owns |\n|---|---|\n| me | everything |\n\n";
    let map = format!(
        "{above}# Project map\n\n\
| Repo path | Slug | Base branch | Flow | Notes |\n\
|---|---|---|---|---|\n\
| ~/git/slate | slate | main | trunk | local only |\n"
    );
    let space = TempSpace::new();
    space.put("_config.md", &map);
    space.put("plans/x/plan.md", "---\nproject: slate\n---\n# X\n");
    let dir = repo(&space, "git/slate");
    let other = repo(&space, "git/slate2");
    let spaces = space.spaces();
    let s = spaces.default_space();
    let home = space.home();

    assert_eq!(s.run_place("plans/x/plan.md", &home).cwd, Some(dir));
    s.set_run_project(
        "plans/x/plan.md",
        "slate",
        Some(&other.display().to_string()),
        &space.config(),
        Author::Slate,
    )
    .unwrap();

    let text = space.contents("_config.md");
    assert_eq!(text.matches("| Slug |").count(), 1, "{text}");
    assert!(text.starts_with(above), "{text}");
    assert!(
        text.contains(&format!(
            "| {} | slate | main | trunk | local only |",
            other.display()
        )),
        "{text}"
    );
    assert_eq!(s.run_place("plans/x/plan.md", &home).cwd, Some(other));
}

#[test]
fn a_hand_written_row_at_the_space_inside_it_above_it_or_relative_asks_for_the_repo() {
    let space = TempSpace::new();
    space.put("plans/x/plan.md", "---\nproject: slate\n---\n# X\n");
    std::fs::create_dir_all(space.dir().join("code")).unwrap();
    let spaces = space.spaces();
    let s = spaces.default_space();
    let home = space.home();

    for repo in [
        space.dir().display().to_string(),
        space.dir().join("code").display().to_string(),
        space.root().display().to_string(),
        // A folder relative to wherever slate runs (here, the test's).
        "src".to_string(),
    ] {
        space.put(
            "_config.md",
            &format!("| Repo path | Slug |\n|---|---|\n| {repo} | slate |\n"),
        );

        let place = s.run_place("plans/x/plan.md", &home);

        assert_eq!(place.need, Some(RunNeed::Repo), "{repo}");
        assert_eq!(place.cwd, None, "{repo}");
    }
}

#[test]
fn a_repo_with_a_bar_or_a_line_break_or_holding_the_space_is_refused() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put("plans/x/plan.md", "# X\n");
    // Windows has no such folder names.
    let odd = if cfg!(windows) {
        vec![]
    } else {
        vec![
            (repo(&space, "git/a|b").display().to_string(), "`|`"),
            (repo(&space, "git/a\nb").display().to_string(), "line break"),
        ]
    };
    let spaces = space.spaces();
    let s = spaces.default_space();

    let holds = (
        space.root().display().to_string(),
        "holds the Space's folder",
    );
    for (repo, why) in odd.into_iter().chain([holds]) {
        let err = s
            .set_run_project(
                "plans/x/plan.md",
                "aeris",
                Some(&repo),
                &space.config(),
                Author::Slate,
            )
            .unwrap_err()
            .to_string();
        assert!(err.contains(why), "{repo:?}: {err}");
    }
    assert_eq!(space.contents("_config.md"), MAP, "nothing written");
    assert_eq!(space.contents("plans/x/plan.md"), "# X\n");
}

/// Connect's Projects list: `Space::project_repos` and `Space::set_project_repo`.
fn git_repo(space: &TempSpace, rel: &str) -> std::path::PathBuf {
    let dir = repo(space, rel);
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    dir
}

#[test]
fn connect_lists_the_project_folders_and_map_rows_each_with_its_repo() {
    let space = TempSpace::new();
    space.put("_config.md", &format!("{MAP}|  | aeris |  |  |  |\n"));
    space.put("projects/notes/plans/a/plan.md", "# A\n");
    space.put("projects/slate/README.md", "# slate\n");
    let spaces = space.spaces();
    let s = spaces.default_space();
    assert_eq!(
        s.project_repos(&space.home()),
        [
            listed("aeris", None, false),
            listed("notes", None, false),
            listed("slate", Some("~/git/slate"), false),
        ]
    );
}

#[test]
fn browse_writes_the_repo_to_the_projects_row_and_clear_empties_it() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put("projects/notes/README.md", "# notes\n");
    let slate = git_repo(&space, "git/slate2");
    let notes = git_repo(&space, "git/notes");
    let spaces = space.spaces();
    let s = spaces.default_space();
    let home = space.home();

    s.set_project_repo(
        "slate",
        Some(slate.to_str().unwrap()),
        &space.config(),
        Author::User,
    )
    .unwrap();
    s.set_project_repo(
        "notes",
        Some(notes.to_str().unwrap()),
        &space.config(),
        Author::User,
    )
    .unwrap();
    let table = "---\ntype: config\n---\n# Project map\n\n\
| Repo path | Slug | Base branch | Flow | Notes |\n\
|---|---|---|---|---|\n";
    let map = || std::fs::read_to_string(space.dir().join("_config.md")).unwrap();
    assert_eq!(
        map(),
        format!(
            "{table}| {} | slate | main | trunk | local only |\n| {} | notes |  |  |  |\n",
            slate.display(),
            notes.display()
        )
    );

    s.set_project_repo("slate", None, &space.config(), Author::User)
        .unwrap();
    assert_eq!(
        map(),
        format!(
            "{table}|  | slate | main | trunk | local only |\n| {} | notes |  |  |  |\n",
            notes.display()
        )
    );
    assert_eq!(
        s.project_repos(&space.home())
            .iter()
            .find(|p| p.name == "slate")
            .unwrap()
            .repo,
        None
    );
    // Cleared, a plan of the project asks for its repo again.
    space.put("projects/slate/plans/v1/plan.md", "# V1\n");
    assert_eq!(
        s.run_place("projects/slate/plans/v1/plan.md", &home).need,
        Some(RunNeed::Repo)
    );
    assert_eq!(
        s.set_run_project(
            "projects/slate/plans/v1/plan.md",
            "slate",
            None,
            &space.config(),
            Author::User
        )
        .unwrap_err()
        .to_string(),
        "`slate` has no repo: give its folder"
    );
}

#[test]
fn browse_refuses_a_folder_that_is_not_a_git_repo_or_is_in_the_space() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    let plain = repo(&space, "git/plain");
    let spaces = space.spaces();
    let s = spaces.default_space();
    let inside = space.dir().join("projects");
    std::fs::create_dir_all(inside.join(".git")).unwrap();

    let err = s
        .set_project_repo(
            "slate",
            Some(plain.to_str().unwrap()),
            &space.config(),
            Author::User,
        )
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        format!(
            "`{}` isn't a git repository (it has no .git)",
            plain.display()
        )
    );
    assert_eq!(
        s.set_project_repo(
            "slate",
            Some(inside.to_str().unwrap()),
            &space.config(),
            Author::User
        )
        .unwrap_err()
        .to_string(),
        format!(
            "`{}` is in the Space's folder: an agent runs in the project's repo, never the Space's folder",
            inside.display()
        )
    );
    assert_eq!(
        s.set_project_repo("a/b", None, &space.config(), Author::User)
            .unwrap_err()
            .to_string(),
        "`a/b` isn't a project name: one plain name, no `/` or `|`"
    );
    assert_eq!(
        std::fs::read_to_string(space.dir().join("_config.md")).unwrap(),
        MAP
    );
}

#[test]
fn browse_in_a_space_without_a_project_map_makes_one() {
    let space = TempSpace::new();
    space.put("projects/aeris/README.md", "# aeris\n");
    let dir = git_repo(&space, "git/aeris");
    let spaces = space.spaces();
    spaces
        .default_space()
        .set_project_repo(
            "aeris",
            Some(dir.to_str().unwrap()),
            &space.config(),
            Author::User,
        )
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(space.dir().join("_config.md")).unwrap(),
        format!(
            "---\ntype: config\n---\n# Project map\n\n| Repo path | Slug | Base branch | Flow | Review gate | Code review | Notes |\n|---|---|---|---|---|---|---|\n| {} | aeris |  |  |  |  |  |\n",
            dir.display()
        )
    );
}

/// `space` syncs: its folder is a repository with a remote.
fn synced(space: &TempSpace) {
    for args in [
        &["init", "--quiet"][..],
        &["remote", "add", "origin", "ssh://box/notes.git"],
    ] {
        let ran = std::process::Command::new("git")
            .args(args)
            .current_dir(space.dir())
            .status()
            .unwrap();
        assert!(ran.success());
    }
}

#[test]
fn a_synced_spaces_repo_that_is_elsewhere_on_this_computer_stays_out_of_the_map() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put("projects/slate/plans/v1/plan.md", "# V1\n");
    synced(&space);
    let (plan, home, config) = (
        "projects/slate/plans/v1/plan.md",
        space.home(),
        space.config(),
    );
    let place = || space.spaces().default_space().run_place(plan, &home);
    let here = git_repo(&space, "code/slate");
    let written = here.display().to_string();

    // The map's ~/git/slate is some other computer's.
    let before = place();
    assert_eq!(before.need, Some(RunNeed::Repo));
    assert_eq!(
        before.projects,
        [listed("slate", Some("~/git/slate"), false)]
    );

    let spaces = space.spaces();
    let changed = spaces
        .default_space()
        .set_run_project(plan, "slate", Some(&written), &config, Author::Slate)
        .unwrap();

    assert!(changed.is_empty(), "no Page is written, so nothing syncs");
    assert_eq!(space.contents("_config.md"), MAP);
    let after = place();
    assert_eq!(after.cwd.as_deref(), Some(here.as_path()));
    assert_eq!(
        after.projects,
        [ProjectRepo {
            here: true,
            ..listed("slate", Some(&written), true)
        }]
    );
    // The rest of the row still holds.
    let spaces = space.spaces();
    let (row, _) = spaces.default_space().project_repo(plan, &home).unwrap();
    assert_eq!(row.base.as_deref(), Some("main"));

    // Cleared: back to where the map says, which is left alone.
    let cleared = spaces
        .default_space()
        .set_project_repo("slate", None, &config, Author::User)
        .unwrap();
    assert!(cleared.is_none());
    assert_eq!(space.contents("_config.md"), MAP);
    assert_eq!(place().projects, before.projects);
}

#[test]
fn a_synced_spaces_first_repo_for_a_project_is_shared_in_the_map() {
    let space = TempSpace::new();
    space.put("_config.md", MAP);
    space.put("projects/aeris/README.md", "# aeris\n");
    synced(&space);
    let aeris = git_repo(&space, "git/aeris");
    let spaces = space.spaces();

    let written = spaces
        .default_space()
        .set_project_repo("aeris", aeris.to_str(), &space.config(), Author::User)
        .unwrap();

    assert!(written.is_some());
    let row = format!("| {} | aeris |", aeris.display());
    assert!(space.contents("_config.md").contains(&row));
    assert!(space.spaces().default_space().repos_here().is_empty());
}
