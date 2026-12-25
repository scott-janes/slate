//! The desktop app: Tauri v2 windows, one Space each. Each command is a
//! thin call into slate-core on the calling window's Space; the UI
//! (`app/ui`) calls them by name through `invoke`. Each configured Space has
//! one watcher (`SpaceWatchers`), told of slate's own writes; its batches go
//! to every window as `space-changes` and, the outside ones only, to the
//! window showing that Space as `page-changes` (see `route`). The windows, their Spaces
//! and open Pages are saved as the session whenever they change, and
//! restored on start (see `slate_core::session`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use serde::Serialize;
use slate_core::agents::{AgentKind, AgentSession, AgentsSettings, RunMode, SessionUse};
use slate_core::board::{BoardFilter, PageBoard, Plan, RecentPage, SpaceToday};
use slate_core::capture::Capture;
use slate_core::cards::{Card, CardEdit, OpenCounts};
use slate_core::clock::Clock;
use slate_core::filing::{Project, Unfiled};
use slate_core::git::GitState;
use slate_core::grill::Question;
use slate_core::history::{AutoCommit, By, Commit, CommitDiff, LineBlame, LogEntry};
use slate_core::insights::{DEFAULT_STALE_DAYS, Insights, InsightsQuery, WeeklyReview};
use slate_core::links::{Link, RandomUids};
use slate_core::notify::{FinishedRun, Notification, Notifier};
use slate_core::page_cards::{PageCard, PageEdit};
use slate_core::pages::{Author, PageError};
use slate_core::pipeline::{Pipeline, StackTicket};
use slate_core::repo_status::RepoStatus;
use slate_core::review::{Review, ReviewDiff, ReviewEntry, Uncommitted};
use slate_core::search::{SearchIndex, SearchResults};
use slate_core::session::{AppMode, Session, SessionWindow};
use slate_core::settings::Settings;
use slate_core::spaces::{McpAccess, Space, Spaces, SpacesConfig};
use slate_core::templates::{NewPage, TemplateSource};
use slate_core::todos::TodoList;
use slate_core::watcher::{Change, Origin, Timing, Watcher};
use slate_core::wiki::{Backlink, LinksGraph};

mod agents;
mod board;
mod capture;
mod commands;
mod history;
mod links;
mod settings;
mod setup;
mod spaces;
mod watch;
mod window_space;
mod windows;

pub use agents::*;
pub use board::*;
pub use capture::*;
pub use history::*;
pub use links::*;
pub use settings::*;
pub use setup::*;
pub use spaces::*;
pub use watch::*;
pub use window_space::*;
pub use windows::*;

/// The event each batch of outside changes is sent on (`PAGE_CHANGES_EVENT`
/// in `ui/src/lib/api.ts`).
const PAGE_CHANGES: &str = "page-changes";

/// The event every window gets each batch of changes in any Space on,
/// slate's own marked `own` (`SPACE_CHANGES_EVENT` in `ui/src/lib/api.ts`),
/// for Today across Spaces.
const SPACE_CHANGES: &str = "space-changes";

/// The event a window is told to open a Page on when a `slate://` link
/// for its Space is followed (`OPEN_LINK_EVENT` in `ui/src/lib/api.ts`).
const OPEN_LINK: &str = "open-link";

/// The event agent runs are reported on (`AGENT_EVENT` in `ui/src/lib/api.ts`).
const AGENT_EVENT: &str = "agent-event";

/// The event a window opens quick capture on (`QUICK_CAPTURE_EVENT` in
/// `ui/src/lib/api.ts`), when the system-wide shortcut is pressed.
const QUICK_CAPTURE: &str = "quick-capture";
/// The event every window gets when slate committed in a Space: the
/// Space's name (`HISTORY_EVENT` in `ui/src/lib/api.ts`).
const HISTORY_EVENT: &str = "history-changed";
/// Sent to every window while the semantic model downloads: `[bytes so far, of]`.
const SEMANTIC_PROGRESS_EVENT: &str = "semantic-progress";

/// The window `tauri.conf.json` opens.
const MAIN_WINDOW: &str = "main";

/// What the app keeps between commands.
struct State {
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
    fonts: OnceLock<Vec<String>>,
    windows: Mutex<Windows>,
    /// One watcher per Space (see `SpaceWatchers`). Locks are always taken
    /// windows first, then watchers.
    watchers: Mutex<SpaceWatchers>,
    /// Each Space's links graph, for backlinks (see `SpaceLinks`).
    links: SpaceLinks,
    /// Each Space's full-text index (see `SpaceSearch`).
    search: SpaceSearch,
    /// Semantic search: the embedder and each Space's vectors.
    semantic: crate::semantic::SpaceSemantic,
    /// Set once the app is quitting: closing windows then leaves the session alone.
    quitting: AtomicBool,
    /// The agent runs (see `crate::agent`), shared by every window.
    agents: crate::agent::AgentRuns,
    agent_env: AgentEnv,
    /// What Awaiting you held last, and which runs were told about.
    notifier: Mutex<Notifier>,
    /// Each shown notification's id → the link its click opens.
    notified: Mutex<HashMap<i32, String>>,
    /// The system-wide quick-capture shortcut registered now.
    capture_shortcut: Mutex<Option<String>>,
    /// Pages waiting for their quiet period before slate commits them
    /// (see `slate_core::history::AutoCommit`), fed by the watchers.
    history: Mutex<AutoCommit>,
    /// Tickets' repo status, kept a short while (see `crate::repo`).
    repo_status: crate::repo::RepoStatusCache,
}

impl State {
    /// The installed font families, read from the OS once.
    fn fonts(&self) -> &[String] {
        self.fonts.get_or_init(installed_fonts)
    }

    /// The Space shown in window `label`.
    fn space_of(&self, label: &str) -> CommandResult<String> {
        self.windows
            .lock()
            .unwrap()
            .space_of(label)
            .map(str::to_string)
            .ok_or_else(|| format!("window `{label}` has no Space"))
    }

    /// Saves the windows as the session, holding the windows' lock from
    /// the snapshot to the write so an older snapshot can't land last.
    fn save_session(&self) {
        let windows = self.windows.lock().unwrap();
        if let Err(e) = self.config.save_session(&windows.session()) {
            eprintln!("slate: {e}");
        }
    }
}

type CommandResult<T> = Result<T, String>;

fn message<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn load(config: &SpacesConfig) -> CommandResult<Spaces> {
    config.load().map_err(message)
}

fn with_space<T>(
    config: &SpacesConfig,
    name: &str,
    f: impl FnOnce(&Space) -> CommandResult<T>,
) -> CommandResult<T> {
    let spaces = load(config)?;
    f(spaces.get(Some(name)).map_err(message)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use slate_core::cards::CardStatus;

    fn config_with_space(root: &std::path::Path) -> SpacesConfig {
        let space = root.join("notes");
        std::fs::create_dir_all(space.join("plans")).unwrap();
        std::fs::write(space.join("plans/a.md"), "---\nuid: k3f9x2qa\n---\n# A\n").unwrap();
        std::fs::write(space.join("b.md"), "# B\n").unwrap();
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::write(
            root.join("config/config.toml"),
            format!(
                "[[space]]\nname = \"notes\"\npath = \"{}\"\n",
                space.display()
            ),
        )
        .unwrap();
        SpacesConfig::new(root.join("config"), root.join("home"))
            .with_cache_root(root.join("cache"))
            .with_data_root(root.join("data"))
    }

    #[test]
    fn the_webview_runs_under_a_strict_content_security_policy() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        for key in ["csp", "devCsp"] {
            let csp = conf["app"]["security"][key].as_str().unwrap_or_default();
            assert!(csp.contains("default-src 'self'"), "{key}: {csp}");
            assert!(csp.contains("script-src 'self';"), "{key}: {csp}");
            assert!(csp.contains("connect-src 'self' ipc:"), "{key}: {csp}");
            assert!(!csp.contains("unsafe-eval"), "{key}: {csp}");
        }
    }

    #[test]
    fn the_scheme_the_app_registers_is_the_one_the_cores_links_use() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let schemes = conf["plugins"]["deep-link"]["desktop"]["schemes"]
            .as_array()
            .unwrap();
        assert_eq!(schemes.len(), 1);
        let scheme = schemes[0].as_str().unwrap();

        // Copy link's links, and what route_link parses, are in that scheme.
        for link in [
            Link::page("notes", "k3f9x2qa"),
            Link::open("notes", "plans/a.md"),
        ] {
            let text = link.to_string();
            assert!(text.starts_with(&format!("{scheme}://")), "{text}");
            assert_eq!(Link::parse(&text).unwrap(), link);
        }
        // The single-instance handoff takes links in that scheme.
        let argv = vec!["slate".to_string(), format!("{scheme}://notes/open/b")];
        assert_eq!(handoff(&argv, false), Handoff::Open(argv[1..].to_vec()));
    }

    fn notes(config: &SpacesConfig) -> WindowSpace<'_> {
        WindowSpace::new(config, "notes", None)
    }

    /// The Space's line Cards in Board columns (slate-core's `board`).
    fn line_board(
        notes: &WindowSpace<'_>,
        filter: &BoardFilter,
        today: Date,
    ) -> slate_core::board::Board {
        notes
            .with(|s| s.board(filter, today).map_err(message))
            .unwrap()
    }

    #[test]
    fn a_save_based_on_text_the_disk_no_longer_has_writes_nothing_and_returns_the_disks_text() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(root.path().join("notes/b.md"), "# B, by Claude\n").unwrap();

        let saved = notes(&config).save_page("b.md", "# B\n", "# B, mine\n");

        assert_eq!(
            saved.unwrap(),
            Saved::Changed {
                disk: "# B, by Claude\n".to_string()
            }
        );
        assert_eq!(
            serde_json::to_value(Saved::Saved).unwrap(),
            serde_json::json!({ "kind": "saved" })
        );
        assert_eq!(
            notes(&config).read_page("b.md").unwrap(),
            "# B, by Claude\n"
        );
    }

    #[test]
    fn a_conflicts_losing_side_is_kept_in_the_spaces_data_folder() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let at: DateTime = "2026-12-24T09:30:00".parse().unwrap();

        let kept = notes(&config)
            .keep_conflict("plans/a.md", "# mine\n", at)
            .unwrap();

        assert_eq!(
            kept,
            root.path()
                .join("data/notes/conflicts/plans/a.2026-12-24T09-30-00.md")
        );
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "# mine\n");
    }

    #[test]
    fn a_command_for_the_space_a_window_showed_before_a_switch_is_refused() {
        let mut windows = Windows::default();
        windows.open("main", "notes", None);

        assert_eq!(windows.space_checked("main", "notes"), Ok("notes"));
        windows.switch("main", "work");
        assert_eq!(
            windows.space_checked("main", "notes"),
            Err("this window shows Space `work` now, not `notes`".to_string())
        );
    }

    #[test]
    fn switching_to_a_space_another_window_shows_names_that_window_and_changes_nothing() {
        let mut windows = Windows::default();
        windows.open("main", "notes", Some("a.md".to_string()));
        windows.open("space-2", "work", None);

        assert_eq!(windows.switch("main", "work"), Some("space-2".to_string()));
        assert_eq!(windows.space_of("main"), Some("notes"));
        assert_eq!(windows.page_of("main"), Some("a.md"));
        assert_eq!(windows.switch("space-2", "work"), None, "its own Space");
    }

    #[test]
    fn a_window_that_fails_to_open_is_taken_back_out_of_the_session() {
        let windows = Mutex::new(Windows::default());
        windows.lock().unwrap().open("main", "notes", None);
        let before = windows.lock().unwrap().session();

        let err = open_window_with(&windows, "work", None, None, |_| {
            Err("no window".to_string())
        });
        let opened = open_window_with(&windows, "chalk", None, None, |_| Ok(())).unwrap();

        assert_eq!(err, Err("no window".to_string()));
        assert_eq!(windows.lock().unwrap().showing("work"), None);
        let mut after = before.windows.clone();
        after.push(SessionWindow {
            space: "chalk".to_string(),
            page: None,
            mode: None,
        });
        assert_eq!(windows.lock().unwrap().session().windows, after);
        assert_eq!(
            windows.lock().unwrap().showing("chalk"),
            Some(opened.as_str())
        );
    }

    #[test]
    fn space_lists_a_spaces_pages_and_the_page_to_reopen() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        assert_eq!(
            space(&config, "notes", Some("b.md"), AppMode::Review).unwrap(),
            SpaceView {
                name: "notes".to_string(),
                path: root.path().join("notes"),
                exists: true,
                pages: vec!["b.md".to_string(), "plans/a.md".to_string()],
                folders: vec!["plans".to_string()],
                page: Some("b.md".to_string()),
                mode: AppMode::Review,
            }
        );
    }

    #[test]
    fn a_space_whose_folder_is_missing_has_no_pages_until_created() {
        let root = tempfile::tempdir().unwrap();
        let config = SpacesConfig::new(root.path().join("config"), root.path().join("home"))
            .with_cache_root(root.path().join("cache"));

        let missing = space(&config, "chalk", None, AppMode::Write).unwrap();
        create_space(&config, "chalk").unwrap();
        WindowSpace::new(&config, "chalk", None)
            .save_page("a.md", "", "# A\n")
            .unwrap();
        let created = space(&config, "chalk", None, AppMode::Write).unwrap();

        assert_eq!((missing.exists, missing.pages.len()), (false, 0));
        assert_eq!(missing.path, root.path().join("home/chalk"));
        assert!(created.exists);
        assert_eq!(created.pages, ["a.md"]);
        assert!(root.path().join("home/chalk/.git").is_dir());
    }

    #[test]
    fn spaces_lists_each_with_its_default_mcp_access_and_folder() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("home/work")).unwrap();

        add_space(
            &config,
            "work",
            &root.path().join("home/work").display().to_string(),
        )
        .unwrap();
        set_mcp_access(&config, "work", McpAccess::ReadOnly).unwrap();
        let listed = spaces(&config).unwrap();

        assert_eq!(
            listed,
            [
                SpaceInfo {
                    name: "notes".to_string(),
                    path: root.path().join("notes"),
                    default: true,
                    mcp: McpAccess::ReadWrite,
                    exists: true,
                },
                SpaceInfo {
                    name: "work".to_string(),
                    path: root.path().join("home/work"),
                    default: false,
                    mcp: McpAccess::ReadOnly,
                    exists: true,
                },
            ]
        );
        assert_eq!(
            serde_json::to_value(&listed[1]).unwrap()["mcp"],
            "read-only"
        );
    }

    #[test]
    fn adding_a_space_with_a_taken_name_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        let err = add_space(&config, "notes", &root.path().display().to_string()).unwrap_err();

        assert!(err.contains("`notes` is listed twice"), "{err}");
    }

    #[test]
    fn pages_are_read_in_the_named_space() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("home/work")).unwrap();
        std::fs::write(root.path().join("home/work/b.md"), "# Work B\n").unwrap();
        add_space(
            &config,
            "work",
            &root.path().join("home/work").display().to_string(),
        )
        .unwrap();

        assert_eq!(
            WindowSpace::new(&config, "work", None)
                .read_page("b.md")
                .unwrap(),
            "# Work B\n"
        );
        assert_eq!(notes(&config).read_page("b.md").unwrap(), "# B\n");
    }

    #[test]
    fn git_state_is_none_for_a_space_that_is_not_a_repo_and_the_branch_once_it_is() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        assert_eq!(notes(&config).git_state().unwrap(), None);

        create_space(&config, "notes").unwrap();
        let state = notes(&config).git_state().unwrap().expect("a git repo");
        // plans/a.md and b.md, not committed yet.
        assert_eq!(state.uncommitted, 2, "{state:?}");
    }

    #[test]
    fn windows_track_their_space_and_page_as_the_session() {
        let mut windows = Windows::default();
        windows.open("main", "notes", Some("a.md".to_string()));
        let second = windows.new_label();
        windows.open(&second, "work", None);
        windows.set_page(&second, Some("b.md".to_string()));

        assert_eq!(windows.showing("work"), Some(second.as_str()));
        assert_eq!(windows.showing("gone"), None);
        assert_ne!(second, "main");
        assert_eq!(
            windows.session(),
            Session {
                windows: vec![
                    SessionWindow {
                        space: "notes".to_string(),
                        page: Some("a.md".to_string()),
                        mode: None,
                    },
                    SessionWindow {
                        space: "work".to_string(),
                        page: Some("b.md".to_string()),
                        mode: None,
                    },
                ],
            }
        );

        assert_eq!(windows.switch("main", "chalk"), None);
        assert_eq!(windows.space_of("main"), Some("chalk"));
        assert_eq!(windows.page_of("main"), None);
    }

    #[test]
    fn a_windows_app_mode_is_kept_in_the_session_and_across_a_space_switch() {
        let mut windows = Windows::default();
        windows.open("main", "notes", Some("a.md".to_string()));
        assert_eq!(windows.mode_of("main"), AppMode::Write);

        windows.set_mode("main", AppMode::Plan);
        windows.switch("main", "work");

        assert_eq!(windows.mode_of("main"), AppMode::Plan);
        assert_eq!(windows.session().windows[0].mode, Some(AppMode::Plan));
        windows.set_mode("main", AppMode::Write);
        assert_eq!(
            windows.session().windows[0].mode,
            None,
            "WRITE, the default, is left out of session.toml"
        );
    }

    #[test]
    fn a_window_reopened_from_the_session_gets_its_mode_back() {
        let windows = Mutex::new(Windows::default());

        let label =
            open_window_with(&windows, "work", None, Some(AppMode::Today), |_| Ok(())).unwrap();

        assert_eq!(windows.lock().unwrap().mode_of(&label), AppMode::Today);
    }

    #[test]
    fn closing_a_window_drops_it_from_the_session_but_the_last_one_stays() {
        let mut windows = Windows::default();
        windows.open("main", "notes", None);
        let second = windows.new_label();
        windows.open(&second, "work", None);

        windows.close("main");
        windows.close(&second);

        assert_eq!(
            windows.session().windows,
            [SessionWindow {
                space: "work".to_string(),
                page: None,
                mode: None,
            }]
        );
        assert_ne!(windows.new_label(), second, "labels aren't reused");
    }

    #[test]
    fn the_sidebars_page_commands_make_move_and_delete_pages_and_folders_in_the_space() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let notes = notes(&config);

        notes.create_page("inbox/idea.md").unwrap();
        notes.create_folder("archive/2026").unwrap();
        notes.move_page("plans/a.md", "archive/a.md").unwrap();
        let copy = notes
            .delete_page("b.md", "2026-12-24T09:30:00".parse().unwrap())
            .unwrap();
        assert_eq!(
            copy,
            root.path()
                .join("data/notes/trash/b.2026-12-24T09-30-00.md")
        );
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "# B\n");

        let view = space(&config, "notes", None, AppMode::Write).unwrap();
        assert_eq!(view.pages, ["archive/a.md", "inbox/idea.md"]);
        assert_eq!(view.folders, ["archive", "archive/2026", "inbox", "plans"]);
        assert_eq!(
            notes.create_page("inbox/idea.md"),
            Err("there is already a Page `inbox/idea.md` in Space `notes`".to_string())
        );
        assert!(notes.move_page("archive/a.md", "../out.md").is_err());
        assert!(!root.path().join("out.md").exists());
    }

    #[test]
    fn a_saved_page_reads_back_and_keeps_its_uid() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        let notes = notes(&config);
        let read = notes.read_page("plans/a.md").unwrap();
        let saved = notes.save_page("plans/a.md", &read, "# A, edited\n");

        assert_eq!(saved.unwrap(), Saved::Saved);
        assert_eq!(
            notes.read_page("plans/a.md").unwrap(),
            "---\nuid: k3f9x2qa\n---\n# A, edited\n"
        );
    }

    #[test]
    fn toggling_a_task_ticks_a_card_with_its_done_date_and_returns_the_page() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let notes = notes(&config);
        notes
            .save_page(
                "b.md",
                "# B\n",
                "# B\n* [ ] Ship [status: in-progress]\n- [ ] plain\n",
            )
            .unwrap();
        let today: Date = "2026-12-24".parse().unwrap();

        let card = notes.toggle_task("b.md", 2, "* [ ] Ship [status: in-progress]", today);
        let plain = notes.toggle_task("b.md", 3, "- [ ] plain", today);

        let after = "# B\n* [x] Ship [status: in-progress] [done: 2026-12-24]\n- [x] plain\n";
        assert_eq!(
            card.unwrap(),
            ToggledTask {
                done: true,
                text: "# B\n* [x] Ship [status: in-progress] [done: 2026-12-24]\n- [ ] plain\n"
                    .to_string(),
            }
        );
        assert_eq!(
            plain.unwrap(),
            ToggledTask {
                done: true,
                text: after.to_string(),
            }
        );
        assert_eq!(notes.read_page("b.md").unwrap(), after);
    }

    #[test]
    fn toggling_a_line_that_changed_is_an_error_and_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let today: Date = "2026-12-24".parse().unwrap();

        let notes = notes(&config);

        let err = notes
            .toggle_task("b.md", 1, "- [ ] gone", today)
            .unwrap_err();

        assert!(err.contains("line 1 of `b.md`"), "{err}");
        assert_eq!(notes.read_page("b.md").unwrap(), "# B\n");
    }

    #[test]
    fn settings_resolve_the_font_from_the_installed_families() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let fonts = vec!["Menlo".to_string(), "Monaspace Neon".to_string()];

        let view = settings(&config, &fonts).unwrap();
        assert_eq!(view.font, "Monaspace Neon");

        let mut chosen = view.settings;
        chosen.appearance.font_family = Some("Menlo".to_string());
        let view = save_settings(&config, &fonts, chosen).unwrap();
        assert_eq!(view.font, "Menlo");
        assert_eq!(spaces(&config).unwrap()[0].name, "notes");
    }

    #[test]
    fn saving_settings_keeps_semantic_search_as_it_was_turned_on_or_off() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let mut on = config.load_settings().unwrap();
        on.semantic.enabled = true;
        config.save_settings(&on).unwrap();

        // Settings as the UI had them before semantic search was turned on.
        let mut stale = on.clone();
        stale.semantic.enabled = false;
        stale.editor.vim = false;
        let view = save_settings(&config, &[], stale).unwrap();

        assert!(view.settings.semantic.enabled);
        assert!(!view.settings.editor.vim);
    }

    #[test]
    fn the_settings_view_carries_the_leader_actions_groups_and_reserved_shortcuts() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        let view = serde_json::to_value(settings(&config, &[]).unwrap()).unwrap();

        let actions = view["leader_actions"].as_array().unwrap();
        assert_eq!(actions.len(), slate_core::settings::LeaderAction::ALL.len());
        assert_eq!(
            actions[1],
            serde_json::json!({ "name": "quick-switcher", "label": "Quick switcher", "keys": "ff" })
        );
        assert!(
            view["leader_groups"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!({ "prefix": "f", "label": "Find" }))
        );
        assert!(
            view["reserved_shortcuts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["shortcut"] == "ctrl+y" && r["what"].as_str().unwrap().contains("grill"))
        );
    }

    /// The Space `notes`' watcher on a manual clock, with its batches on a channel.
    fn watched(
        config: &SpacesConfig,
    ) -> (
        Watcher,
        Arc<slate_core::watcher::ManualTiming>,
        std::sync::mpsc::Receiver<PageChanges>,
    ) {
        let timing = Arc::new(slate_core::watcher::ManualTiming::new());
        let (tx, rx) = std::sync::mpsc::channel();
        let watcher = watch(config, "notes", timing.clone(), move |c| {
            let _ = tx.send(c);
        })
        .unwrap();
        (watcher, timing, rx)
    }

    /// Waits for the watcher to see events on `paths`, then for its batch.
    fn next_batch(
        watcher: &Watcher,
        timing: &slate_core::watcher::ManualTiming,
        rx: &std::sync::mpsc::Receiver<PageChanges>,
        paths: &[&str],
    ) -> PageChanges {
        use std::time::{Duration, Instant};
        let until = Instant::now() + Duration::from_secs(10);
        while !paths
            .iter()
            .all(|p| watcher.pending().iter().any(|q| q == p))
        {
            assert!(Instant::now() < until, "pending: {:?}", watcher.pending());
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(150));
        timing.advance(slate_core::watcher::DEBOUNCE);
        rx.recv_timeout(Duration::from_secs(5)).unwrap()
    }

    fn change(path: &str, kind: slate_core::watcher::ChangeKind, origin: Origin) -> Change {
        Change {
            path: path.to_string(),
            kind,
            origin,
        }
    }

    #[test]
    fn the_spaces_watcher_marks_the_apps_own_saves_and_ticks_and_sends_outside_changes_too() {
        use slate_core::watcher::ChangeKind;
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let (watcher, timing, rx) = watched(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        notes
            .save_page("b.md", "# B\n", "# B\n- [ ] milk\n")
            .unwrap();
        notes.toggle_task("b.md", 2, "- [ ] milk", today).unwrap();
        std::fs::write(root.path().join("notes/plans/a.md"), "# A, by Claude\n").unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["b.md", "plans/a.md"]);

        assert_eq!(
            batch,
            PageChanges {
                space: "notes".to_string(),
                changes: vec![
                    change("b.md", ChangeKind::Changed, Origin::Own),
                    change("plans/a.md", ChangeKind::Changed, Origin::Outside),
                ],
            }
        );
        assert!(
            root.path().join("cache/notes").is_dir(),
            "the Space's cache folder"
        );
    }

    #[test]
    fn the_weekly_review_is_the_apps_own_write_and_a_second_run_leaves_it() {
        use slate_core::watcher::ChangeKind;
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let (watcher, timing, rx) = watched(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        let review = notes.weekly_review(today).unwrap();
        assert_eq!(
            (review.path.as_str(), review.created),
            ("reviews/weekly/2026-W52.md", true)
        );
        let batch = next_batch(&watcher, &timing, &rx, &["reviews/weekly/2026-W52.md"]);
        assert_eq!(
            batch.changes,
            vec![change(
                "reviews/weekly/2026-W52.md",
                ChangeKind::Added,
                Origin::Own
            )]
        );
        assert!(!notes.weekly_review(today).unwrap().created);
    }

    #[test]
    fn insights_take_a_range_and_refuse_another() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let today: Date = "2026-12-24".parse().unwrap();
        let week = insights(&config, 7, None, today).unwrap();
        assert_eq!(
            (week.from.as_str(), week.spaces.clone()),
            ("2026-12-18", vec!["notes".to_string()])
        );
        assert!(
            insights(&config, 5, None, today)
                .unwrap_err()
                .contains("7, 14, 30 or 90")
        );
    }

    #[test]
    fn backlinks_follow_the_watchers_batches_including_the_apps_own_writes() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let (watcher, timing, rx) = watched(&config);
        let links = SpaceLinks::default();
        assert_eq!(links.backlinks(&config, "notes", "b.md").unwrap(), vec![]);

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        notes
            .save_page(
                "plans/a.md",
                "---\nuid: k3f9x2qa\n---\n# A\n",
                "# A\n\nSee [[b]].\n",
            )
            .unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["plans/a.md"]);
        links.follow(&config, &batch);

        assert_eq!(
            links.backlinks(&config, "notes", "b.md").unwrap(),
            vec![Backlink {
                path: "plans/a.md".to_string(),
                // After the uid the save kept.
                line: 6,
                text: "See [[b]].".to_string(),
            }]
        );
    }

    #[test]
    fn search_follows_the_watchers_batches_including_the_apps_own_writes() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let (watcher, timing, rx) = watched(&config);
        let search = SpaceSearch::default();
        let paths = |query: &str| -> Vec<String> {
            search
                .search(&config, "notes", query, 10)
                .unwrap()
                .hits
                .into_iter()
                .map(|h| h.path)
                .collect()
        };
        assert_eq!(paths("heron"), Vec::<String>::new());

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        notes
            .save_page("b.md", "# B\n", "# B\n\nA heron.\n")
            .unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["b.md"]);
        search.follow(&config, &batch);
        assert_eq!(paths("heron"), ["b.md"]);

        notes.move_page("b.md", "plans/c.md").unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["b.md", "plans/c.md"]);
        search.follow(&config, &batch);
        assert_eq!(paths("heron"), ["plans/c.md"]);
        assert!(root.path().join("cache/notes/search").is_dir());
    }

    #[test]
    fn a_forgotten_search_index_catches_up_when_opened_again() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let search = SpaceSearch::default();
        search.warm(&config, "notes").unwrap();

        // Changed while nothing watched.
        std::fs::write(root.path().join("notes/d.md"), "A heron.\n").unwrap();
        search.forget("notes");

        let found = search.search(&config, "notes", "heron", 10).unwrap();
        assert_eq!(found.total, 1);
        assert_eq!(found.hits[0].path, "d.md");
        assert!(search.search(&config, "nowhere", "heron", 10).is_err());
    }

    #[test]
    fn backlinks_follow_a_rename_of_the_linking_page() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(root.path().join("notes/c.md"), "# C\n\nSee [[b]].\n").unwrap();
        let (watcher, timing, rx) = watched(&config);
        let links = SpaceLinks::default();
        let from_c = |path: &str| Backlink {
            path: path.to_string(),
            line: 3,
            text: "See [[b]].".to_string(),
        };
        assert_eq!(
            links.backlinks(&config, "notes", "b.md").unwrap(),
            vec![from_c("c.md")]
        );

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        notes.move_page("c.md", "plans/d.md").unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["c.md", "plans/d.md"]);
        links.follow(&config, &batch);
        assert_eq!(
            links.backlinks(&config, "notes", "b.md").unwrap(),
            vec![from_c("plans/d.md")]
        );

        notes.move_page("b.md", "e.md").unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["b.md", "e.md"]);
        links.follow(&config, &batch);
        // `[[b]]` names the old Page, so the renamed one has no backlinks.
        assert_eq!(links.backlinks(&config, "notes", "e.md").unwrap(), vec![]);
    }

    #[test]
    fn a_spaces_links_graph_is_rebuilt_once_its_watcher_is_started_again() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let links = SpaceLinks::default();
        let mut watchers = SpaceWatchers::default();
        let mut start = |name: &str| {
            let timing = Arc::new(slate_core::watcher::ManualTiming::new());
            watch(&config, name, timing, |_| {})
        };
        let mut sync = |watchers: &mut SpaceWatchers| {
            watchers.sync(&config.load().unwrap(), &mut start, &links);
        };
        sync(&mut watchers);
        assert_eq!(links.backlinks(&config, "notes", "b.md").unwrap(), vec![]);

        // Unwatched while the folder is away: changes then go unseen.
        let away = root.path().join("away");
        std::fs::rename(root.path().join("notes"), &away).unwrap();
        sync(&mut watchers);
        std::fs::write(away.join("c.md"), "See [[b]].\n").unwrap();
        std::fs::rename(&away, root.path().join("notes")).unwrap();
        sync(&mut watchers);

        assert_eq!(
            links.backlinks(&config, "notes", "b.md").unwrap(),
            vec![Backlink {
                path: "c.md".to_string(),
                line: 1,
                text: "See [[b]].".to_string(),
            }]
        );
    }

    #[test]
    fn pins_follow_a_page_moved_or_deleted_from_the_app() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let notes = notes(&config);
        notes.pin_page("b").unwrap();
        notes.pin_page("k3f9x2qa").unwrap();
        assert_eq!(notes.pins().unwrap(), ["b.md", "plans/a.md"]);

        notes.move_page("b.md", "done/b.md").unwrap();
        let at = "2026-12-24T10:00:00".parse().unwrap();
        notes.delete_page("plans/a.md", at).unwrap();

        assert_eq!(notes.pins().unwrap(), ["done/b.md"]);
        assert_eq!(
            notes.pin_page("nope").unwrap_err(),
            "no Page `nope.md` in Space `notes`"
        );
    }

    #[test]
    fn new_from_template_lands_in_the_inbox_and_new_template_in_templates() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let today: Date = "2026-12-24".parse().unwrap();

        let made = notes(&config).create_template("Meeting").unwrap();
        let page = notes(&config)
            .create_from_template("Meeting", "Standup", None, today)
            .unwrap();
        let listed = notes(&config).templates().unwrap();

        assert_eq!(made, "templates/Meeting.md");
        assert_eq!(page, "inbox/Standup.md");
        assert_eq!(listed[0].name, "Plan");
        assert_eq!(listed[0].source, "built-in");
        let meeting = listed.iter().find(|t| t.name == "Meeting").unwrap();
        assert_eq!(meeting.source, "space");
        assert_eq!(meeting.path.as_deref(), Some("templates/Meeting.md"));
    }

    #[test]
    fn moving_a_page_by_its_uid_marks_its_old_path_removed_as_the_apps_own() {
        use slate_core::watcher::ChangeKind;
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let (watcher, timing, rx) = watched(&config);

        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        notes.move_page("k3f9x2qa", "c.md").unwrap();
        let batch = next_batch(&watcher, &timing, &rx, &["c.md", "plans/a.md"]);

        assert_eq!(
            batch.changes,
            [
                change("c.md", ChangeKind::Added, Origin::Own),
                change("plans/a.md", ChangeKind::Removed, Origin::Own),
            ]
        );
    }

    #[test]
    fn a_batch_goes_to_every_window_and_its_outside_changes_to_the_window_showing_the_space() {
        use slate_core::watcher::ChangeKind;
        let mut windows = Windows::default();
        windows.open("main", "notes", None);
        windows.open("space-2", "work", None);
        let batch = |space: &str| PageChanges {
            space: space.to_string(),
            changes: vec![
                change("a.md", ChangeKind::Changed, Origin::Own),
                change("b.md", ChangeKind::Added, Origin::Outside),
            ],
        };

        let notes = route(&windows, batch("notes"));
        let shown_nowhere = route(&windows, batch("home"));

        assert_eq!(notes.everyone, batch("notes"));
        assert_eq!(
            notes.showing,
            Some((
                "main".to_string(),
                PageChanges {
                    space: "notes".to_string(),
                    changes: vec![change("b.md", ChangeKind::Added, Origin::Outside)],
                }
            ))
        );
        assert_eq!(shown_nowhere.everyone, batch("home"));
        assert_eq!(shown_nowhere.showing, None);
    }

    #[test]
    fn there_is_one_watcher_per_existing_space_dropped_once_the_space_is_gone() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("work")).unwrap();
        let spaces = config.add_space("work", &root.path().join("work")).unwrap();
        let mut watchers = SpaceWatchers::default();
        let mut started = Vec::new();
        let mut start = |name: &str| {
            started.push(name.to_string());
            let timing = Arc::new(slate_core::watcher::ManualTiming::new());
            watch(&config, name, timing, |_| {})
        };

        let links = SpaceLinks::default();
        watchers.sync(&spaces, &mut start, &links);
        watchers.sync(&spaces, &mut start, &links);
        std::fs::remove_dir_all(root.path().join("work")).unwrap();
        watchers.sync(&config.load().unwrap(), &mut start, &links);

        assert_eq!(started, ["notes", "work"], "each Space is watched once");
        assert_eq!(watchers.watched(), ["notes"]);
        assert!(watchers.get("notes").is_some() && watchers.get("work").is_none());
    }

    #[test]
    fn grill_round_reads_a_rounds_text_and_nothing_else() {
        let round = grill_round(
            "---\ntype: grill-round\nstatus: awaiting-you\n---\n* [ ] **Q1 — A?**\n  * suggestion: yes\n  * rephrase: please\n",
        )
        .unwrap();

        assert_eq!(round.status, "awaiting-you");
        assert_eq!(round.questions.len(), 1);
        assert!(round.questions[0].rephrase);
        assert_eq!(grill_round("# Just a Page\n* [ ] **Q1 — A?**\n"), None);
    }

    #[test]
    fn the_grill_forms_commands_reopen_a_question_and_ask_for_a_rephrase() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(
            root.path().join("notes/plans/round-01.md"),
            "---\ntype: grill-round\nstatus: answered\ndone: 2026-12-24\n---\n* [x] **Q1 — A?**\n  * suggestion: yes\n  * answer: no\n",
        )
        .unwrap();
        let notes = notes(&config);

        let reopened = notes.reopen_grill("plans/round-01.md", "Q1").unwrap();
        let rephrased = notes.rephrase_grill("plans/round-01.md", "Q1").unwrap();

        assert_eq!(
            (reopened[0].state, reopened[0].answer.as_str()),
            (slate_core::grill::QuestionState::Open, "")
        );
        assert!(rephrased[0].rephrase);
        assert_eq!(
            notes.read_page("plans/round-01.md").unwrap(),
            "---\ntype: grill-round\nstatus: awaiting-you\n---\n* [ ] **Q1 — A?**\n  * suggestion: yes\n  * answer:\n  * rephrase: please\n"
        );
        assert!(notes.rephrase_grill("plans/round-01.md", "Q9").is_err());
    }

    #[test]
    fn the_boards_commands_move_tick_and_prioritise_cards_and_answer_grill_rounds() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(
            root.path().join("notes/b.md"),
            "# B\n* [ ] Ship [status: awaiting-you]\n",
        )
        .unwrap();
        std::fs::write(
            root.path().join("notes/plans/round-01.md"),
            "---\ntype: grill-round\n---\n# Round\n\n* [ ] **Q1 — A?**\n  * suggestion: yes\n* [ ] **Q2 — B?**\n  * suggestion: no\n",
        )
        .unwrap();
        let notes = notes(&config);
        let today: Date = "2026-12-24".parse().unwrap();
        let board = line_board(&notes, &BoardFilter::default(), today);
        let ship = board.awaiting.iter().find(|c| c.title == "Ship").unwrap();

        let moved = notes
            .set_card(
                &ship.id(),
                &CardEdit {
                    status: Some(CardStatus::Blocked),
                    priority: Some(1),
                    ..Default::default()
                },
                today,
            )
            .unwrap();
        let ticked = notes
            .set_card(
                &moved.id(),
                &CardEdit {
                    done: Some(true),
                    ..Default::default()
                },
                today,
            )
            .unwrap();
        let questions = notes
            .answer_grill("plans/round-01.md", "Q2", Some("maybe"), today)
            .unwrap();
        let added = notes.add_card("Call the bank").unwrap();

        assert!(ticked.done);
        assert_eq!(
            notes.read_page("b.md").unwrap(),
            "# B\n* [x] Ship [status: blocked] [priority: 1] [done: 2026-12-24]\n"
        );
        assert_eq!(
            questions
                .iter()
                .map(|q| (q.id.as_str(), q.answer.as_str()))
                .collect::<Vec<_>>(),
            [("Q1", ""), ("Q2", "maybe")]
        );
        assert_eq!(
            notes.grill_questions("plans/round-01.md").unwrap(),
            questions
        );
        assert!(notes.grill_questions("b.md").is_err());
        assert_eq!(added, "inbox/cards.md");
        assert_eq!(
            notes.read_page("inbox/cards.md").unwrap(),
            "* [ ] Call the bank [status: awaiting-you]\n"
        );
        let plans = notes.plans().unwrap();
        assert!(plans.is_empty());
        let today_all = today_fn(&config, today);
        assert_eq!(today_all[0].space, "notes");
        let titles: Vec<&str> = today_all[0]
            .awaiting
            .iter()
            .map(|c| c.title.as_str())
            .collect();
        assert_eq!(titles, ["Call the bank"]);
        // The grill round shows once, as its Page card.
        let pages: Vec<&str> = today_all[0].pages.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(pages, ["plans/round-01.md"]);
    }

    fn today_fn(config: &SpacesConfig, day: Date) -> Vec<SpaceToday> {
        today(config, day).unwrap()
    }

    #[test]
    fn the_todo_commands_add_push_and_make_a_plan_and_list_every_spaces_todos() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let notes = notes(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        notes.add_todo("Book dentist").unwrap();
        notes.add_todo("Draft slate modes").unwrap();
        let lists = todos(&config, today).unwrap();
        let dentist = lists[0].today[0].id();
        let draft = lists[0].today[1].id();
        let pushed = notes.push_todo(&dentist, today).unwrap();
        let made = notes.make_plan(&draft, today).unwrap();
        notes.add_todo("Gone soon").unwrap();
        let gone = todos(&config, today).unwrap()[0].today[0].clone();
        assert_eq!(gone.title, "Gone soon");
        let gone = gone.id();
        notes.delete_todo(&gone).unwrap();

        assert_eq!(lists.len(), 1);
        assert_eq!(
            pushed.due.map(|d| d.to_string()).as_deref(),
            Some("2026-12-25")
        );
        assert_eq!(made, "inbox/Draft slate modes.md");
        assert_eq!(
            notes.read_page("todo.md").unwrap(),
            "* [ ] Book dentist [due: 2026-12-25]\n* [x] [[inbox/Draft slate modes]] [done: 2026-12-24]\n"
        );
        assert!(notes.read_page(&made).unwrap().contains("type: plan"));
        let board = line_board(
            &notes,
            &serde_json::from_value(serde_json::json!({ "view": "personal" })).unwrap(),
            today,
        );
        assert_eq!(board.todo.len(), 1);
    }

    #[test]
    fn the_board_command_shows_page_cards_and_set_page_and_add_page_card_write_frontmatter() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/plans/v1/tickets")).unwrap();
        std::fs::write(
            root.path().join("notes/plans/v1/tickets/TICK-001.md"),
            "---\ntype: ticket\nstate: todo\n---\n# TICK-001\n\n* [ ] Step [status: awaiting-you]\n",
        )
        .unwrap();
        let notes = notes(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        let board = notes.board(&BoardFilter::default(), today).unwrap();
        let paths: Vec<&str> = board.todo.iter().map(|c| c.path()).collect();
        assert_eq!(paths, ["plans/v1/tickets/TICK-001.md"]);
        assert!(
            board.awaiting.is_empty(),
            "line Cards aren't on the agent Board"
        );

        let moved = notes
            .set_page(
                "plans/v1/tickets/TICK-001.md",
                &serde_json::from_value(serde_json::json!({ "column": "in-progress" })).unwrap(),
                today,
            )
            .unwrap();
        assert_eq!(moved.title, "TICK-001");
        assert!(
            notes
                .read_page("plans/v1/tickets/TICK-001.md")
                .unwrap()
                .contains("state: doing\n")
        );
        let added = notes.add_page_card("Review it", today).unwrap();
        assert_eq!(added, "inbox/Review it.md");
        let board = notes.board(&BoardFilter::default(), today).unwrap();
        assert_eq!(board.awaiting[0].path(), "inbox/Review it.md");
    }

    #[test]
    fn approve_spec_sets_ready_and_refuses_another_page() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/spec")).unwrap();
        std::fs::write(
            root.path().join("notes/spec/SPEC-001.md"),
            "---\ntype: spec\nstate: draft\n---\n# S\n",
        )
        .unwrap();
        let notes = notes(&config);

        let card = notes.approve_spec("spec/SPEC-001.md").unwrap();

        assert_eq!(card.state.as_deref(), Some("ready"));
        assert!(notes.approve_spec("inbox/missing.md").is_err());
    }

    #[test]
    fn the_plan_sidebars_commands_add_a_ticket_and_a_grill_round_and_cycle_a_state() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/plans/v1")).unwrap();
        std::fs::write(root.path().join("notes/plans/v1/plan.md"), "# V1\n").unwrap();
        let notes = notes(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        let ticket = notes.add_ticket("plans/v1", "Board keys", today).unwrap();
        let round = notes.add_grill_round("plans/v1", today).unwrap();
        let state = notes.cycle_state(&ticket).unwrap();
        let refused = notes.cycle_state(&round).unwrap_err();

        assert_eq!(ticket, "plans/v1/tickets/TICK-001-board-keys.md");
        assert_eq!(round, "plans/v1/grill/round-01.md");
        assert_eq!(state, "in-progress");
        assert!(refused.contains("no state to cycle"), "{refused}");
        let plans = notes.plans().unwrap();
        assert_eq!(plans[0].tickets[0].state.as_deref(), Some("in-progress"));
        assert_eq!(plans[0].rounds.len(), 1);
    }

    #[test]
    fn filing_an_unfiled_plan_moves_it_into_the_project_and_lists_the_project() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/inbox")).unwrap();
        std::fs::write(
            root.path().join("notes/inbox/2026-12-24-csv.md"),
            "---\ntype: plan\n---\n# CSV\n",
        )
        .unwrap();
        let notes = notes(&config);
        let today: Date = "2026-12-24".parse().unwrap();

        assert_eq!(notes.unfiled().unwrap()[0].path, "inbox/2026-12-24-csv.md");
        let plan = notes
            .file_plan("inbox/2026-12-24-csv.md", "budget", today)
            .unwrap();

        assert_eq!(plan, "projects/budget/plans/2026-12-24-csv/plan.md");
        assert!(notes.unfiled().unwrap().is_empty());
        assert_eq!(notes.projects().unwrap()[0].name, "budget");
        assert_eq!(notes.projects().unwrap()[0].plans, 1);
    }

    #[test]
    fn a_board_filter_and_card_change_read_from_the_uis_json() {
        let filter: BoardFilter =
            serde_json::from_value(serde_json::json!({ "project": "slate", "done": "last-week" }))
                .unwrap();
        let change: CardEdit =
            serde_json::from_value(serde_json::json!({ "priority": 2, "status": "in-progress" }))
                .unwrap();

        assert_eq!(filter.project.as_deref(), Some("slate"));
        assert_eq!(filter.done, slate_core::board::DoneWindow::LastWeek);
        assert_eq!(change.priority, Some(2));
        assert_eq!(change.status, Some(CardStatus::InProgress));
    }

    #[test]
    fn the_boards_writes_are_the_apps_own_and_not_sent_back_as_outside_changes() {
        use slate_core::watcher::ManualTiming;
        use std::time::{Duration, Instant};

        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(
            root.path().join("notes/b.md"),
            "* [ ] Ship [status: awaiting-you]\n",
        )
        .unwrap();
        std::fs::create_dir(root.path().join("notes/inbox")).unwrap();
        let timing = Arc::new(ManualTiming::new());
        let (tx, rx) = std::sync::mpsc::channel();
        let watcher = watch(&config, "notes", timing.clone(), move |c| {
            let _ = tx.send(c);
        })
        .unwrap();
        let today: Date = "2026-12-24".parse().unwrap();
        let notes = WindowSpace::new(&config, "notes", Some(&watcher));
        let ship = line_board(&notes, &BoardFilter::default(), today).awaiting[0].id();

        notes
            .set_card(
                &ship,
                &CardEdit {
                    status: Some(CardStatus::InProgress),
                    ..Default::default()
                },
                today,
            )
            .unwrap();
        notes.add_card("Another").unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        while watcher.pending() != ["b.md", "inbox/cards.md"] {
            assert!(Instant::now() < until, "pending: {:?}", watcher.pending());
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(150));
        timing.advance(slate_core::watcher::DEBOUNCE);

        let batch = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(
            batch.changes.iter().all(|c| c.origin == Origin::Own),
            "{batch:?}"
        );
        let mut windows = Windows::default();
        windows.open("main", "notes", None);
        assert_eq!(route(&windows, batch).showing, None);
    }

    #[test]
    fn a_link_routes_to_the_window_showing_its_space_or_a_new_one() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let mut showing_notes = Windows::default();
        showing_notes.open("main", "work", None);
        showing_notes.open("space-2", "notes", None);
        let mut showing_work = Windows::default();
        showing_work.open("main", "work", None);

        for link in ["slate://notes/page/k3f9x2qa", "slate://page/k3f9x2qa"] {
            assert_eq!(
                route_link(&config, &showing_notes, link).unwrap(),
                LinkTarget {
                    space: "notes".to_string(),
                    path: "plans/a.md".to_string(),
                    window: Some("space-2".to_string()),
                },
                "{link}"
            );
        }
        assert_eq!(
            route_link(&config, &showing_work, "slate://notes/open/b").unwrap(),
            LinkTarget {
                space: "notes".to_string(),
                path: "b.md".to_string(),
                window: None,
            }
        );
    }

    #[test]
    fn a_link_to_a_space_that_isnt_configured_or_a_missing_page_says_so() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let windows = Windows::default();
        let route = |link: &str| route_link(&config, &windows, link).unwrap_err();

        assert_eq!(
            route("slate://elsewhere/page/k3f9x2qa"),
            "`slate://elsewhere/page/k3f9x2qa` is a link to Space `elsewhere`, which isn't \
             one of your Spaces (notes); add it in Settings to open it"
        );
        assert_eq!(
            route("slate://notes/open/nope"),
            "no Page `nope.md` in Space `notes`"
        );
        assert!(
            route("slate://notes/nope").contains("slate://<space>/page/<uid>"),
            "{}",
            route("slate://notes/nope")
        );
    }

    #[test]
    fn a_link_with_an_encoded_path_out_of_its_space_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::write(root.path().join("secret.md"), "secret\n").unwrap();
        let windows = Windows::default();

        for (link, err) in [
            (
                "slate://notes/open/..%2Fsecret",
                "`../secret.md` isn't a Page path: paths can't contain `..`",
            ),
            (
                "slate://notes/open/%2E%2E/secret",
                "`../secret.md` isn't a Page path: paths can't contain `..`",
            ),
            (
                "slate://notes/open/plans/..%2F..%2Fsecret",
                "`plans/../../secret.md` isn't a Page path: paths can't contain `..`",
            ),
            (
                "slate://notes/open/%2Fetc%2Fhosts",
                "`/etc/hosts.md` isn't a Page path: Space-relative paths don't start with `/`",
            ),
        ] {
            assert_eq!(
                route_link(&config, &windows, link).unwrap_err(),
                err,
                "{link}"
            );
        }
    }

    #[test]
    fn a_second_launch_with_links_hands_every_link_over_on_macos() {
        let argv = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();

        // macOS: the deep-link plugin forwards nothing from argv, so the
        // single-instance callback opens the links itself.
        assert_eq!(
            handoff(&argv(&["slate", "slate://notes/open/b"]), false),
            Handoff::Open(argv(&["slate://notes/open/b"]))
        );
        assert_eq!(
            handoff(
                &argv(&[
                    "/Applications/slate.app/Contents/MacOS/slate",
                    "slate://page/k3f9x2qa",
                    "slate://notes/open/b"
                ]),
                false
            ),
            Handoff::Open(argv(&["slate://page/k3f9x2qa", "slate://notes/open/b"]))
        );
        assert_eq!(handoff(&argv(&["slate"]), false), Handoff::Focus);
        // The binary's own path is never taken for a link.
        assert_eq!(handoff(&argv(&["slate://x"]), false), Handoff::Focus);
    }

    #[test]
    fn where_the_deep_link_plugin_forwards_a_lone_link_it_isnt_opened_twice() {
        let argv = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();

        assert_eq!(
            handoff(&argv(&["slate", "slate://notes/open/b"]), true),
            Handoff::Forwarded
        );
        // It forwards only a single argument, so more than one are ours.
        assert_eq!(
            handoff(
                &argv(&["slate", "slate://notes/open/b", "slate://page/k3f9x2qa"]),
                true
            ),
            Handoff::Open(argv(&["slate://notes/open/b", "slate://page/k3f9x2qa"]))
        );
        assert_eq!(handoff(&argv(&["slate"]), true), Handoff::Focus);
    }

    #[test]
    fn only_web_and_mail_links_open_in_the_default_browser() {
        for url in [
            "https://example.com/a?b=c",
            "http://localhost:3000",
            "mailto:me@example.com",
        ] {
            assert_eq!(external_url(url), Ok(url), "{url}");
        }
        for url in [
            "slate://notes/page/k3f9x2qa",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "/Applications/Calculator.app",
            "HTTPS://example.com",
        ] {
            assert!(external_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn copy_link_gives_a_page_a_uid_once_and_returns_its_stable_link() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        let first = notes(&config).copy_link("b.md").unwrap();
        let again = notes(&config).copy_link("b.md").unwrap();
        let kept = notes(&config).copy_link("plans/a.md").unwrap();

        let uid = first.strip_prefix("slate://notes/page/").unwrap();
        assert_eq!(uid.len(), 8, "{first}");
        assert_eq!(again, first);
        assert_eq!(
            std::fs::read_to_string(root.path().join("notes/b.md")).unwrap(),
            format!("---\nuid: {uid}\n---\n# B\n")
        );
        assert_eq!(kept, "slate://notes/page/k3f9x2qa");
    }

    #[test]
    fn a_pasted_image_is_saved_beside_its_page_and_read_back_as_a_data_url() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        // "iVBORw0K" is base64 for the PNG signature's first bytes.
        let first = notes(&config)
            .save_image("plans/a.md", "png", "iVBORw0K")
            .unwrap();
        let second = notes(&config)
            .save_image("plans/a.md", "png", "iVBORw0K")
            .unwrap();
        let shown = notes(&config).page_image("plans/a.md", &first).unwrap();
        let bad = notes(&config)
            .save_image("plans/a.md", "png", "not base64!")
            .unwrap_err();
        let outside = notes(&config)
            .page_image("plans/a.md", "../../x.png")
            .unwrap_err();

        assert_eq!(first, "assets/a-1.png");
        assert_eq!(second, "assets/a-2.png");
        assert_eq!(
            std::fs::read(root.path().join("notes/plans/assets/a-1.png")).unwrap(),
            b"\x89PNG\r\n"
        );
        assert_eq!(shown, "data:image/png;base64,iVBORw0K");
        assert!(bad.starts_with("the pasted image isn't readable"), "{bad}");
        assert!(
            outside.contains("isn't an image file inside Space"),
            "{outside}"
        );
    }

    #[test]
    fn copy_for_claude_gives_the_pages_sw_command_with_its_absolute_path() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/plans/tickets")).unwrap();
        std::fs::write(
            root.path().join("notes/plans/tickets/TICK-001.md"),
            "---\ntype: ticket\n---\n# T\n",
        )
        .unwrap();

        assert_eq!(
            notes(&config)
                .for_claude("plans/tickets/TICK-001.md")
                .unwrap(),
            format!(
                "/sw:build \"{}\"",
                root.path()
                    .join("notes/plans/tickets/TICK-001.md")
                    .display()
            )
        );
        assert!(
            notes(&config)
                .for_claude("b.md")
                .unwrap_err()
                .starts_with("Copy for Claude has no `/sw:` command for `b.md`")
        );
    }

    // Agent runs: what a run needs, prepared on a temp Space (the process
    // runner's own tests are in `crate::agent`).

    /// An `AgentEnv` whose PATH holds only `claude` (a stub, never run).
    fn agent_env(root: &std::path::Path) -> AgentEnv {
        use std::os::unix::fs::PermissionsExt;
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let claude = bin.join("claude");
        std::fs::write(&claude, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
        AgentEnv {
            home: root.join("home"),
            path: bin.display().to_string(),
            extra: Vec::new(),
        }
    }

    #[test]
    fn a_plans_first_run_stores_its_session_and_the_next_resumes_it() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());
        let space = root.path().join("notes");
        std::fs::create_dir_all(space.join("plans/v1")).unwrap();
        std::fs::write(
            space.join("plans/v1/plan.md"),
            "---\ntype: plan\nstate: draft\n---\n# V1\n",
        )
        .unwrap();

        let first = notes(&config)
            .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
            .unwrap();
        let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
        let id = text
            .lines()
            .find_map(|l| l.strip_prefix("agent_session: claude:"))
            .expect("the session is on the plan")
            .to_string();
        let second = notes(&config)
            .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
            .unwrap();

        assert_eq!(first.session, Some(SessionUse::New(id.clone())));
        assert_eq!(second.session, Some(SessionUse::Resume(id)));
        assert_eq!(first.agent, AgentKind::Claude);
        assert_eq!(first.mode, RunMode::Headless);
        assert_eq!(first.plan.as_deref(), Some("plans/v1/plan.md"));
        assert_eq!(first.cwd, space);
        assert_eq!(
            first.prompt,
            format!("/sw:grill \"{}\"", space.join("plans/v1/plan.md").display())
        );
        assert_eq!(
            first.settings.claude.headless,
            format!("{} -p <prompt>", root.path().join("bin/claude").display()),
            "the CLI found is what runs"
        );
    }

    #[test]
    fn a_ticket_runs_in_a_terminal_and_send_answers_grills_the_plan() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());
        let space = root.path().join("notes");
        std::fs::create_dir_all(space.join("plans/v1/tickets")).unwrap();
        std::fs::create_dir_all(space.join("plans/v1/grill")).unwrap();
        std::fs::write(
            space.join("plans/v1/plan.md"),
            "---\ntype: plan\nstate: ready\n---\n# V1\n",
        )
        .unwrap();
        std::fs::write(
            space.join("plans/v1/tickets/TICK-001.md"),
            "---\ntype: ticket\n---\n# T\n",
        )
        .unwrap();
        std::fs::write(
            space.join("plans/v1/grill/round-01.md"),
            "---\ntype: grill-round\n---\n",
        )
        .unwrap();

        let ticket = notes(&config)
            .prepare_run(
                "plans/v1/tickets/TICK-001.md",
                None,
                None,
                RunFor::NextStep,
                &env,
            )
            .unwrap();
        let answers = notes(&config)
            .prepare_run(
                "plans/v1/grill/round-01.md",
                None,
                Some(RunMode::Headless),
                RunFor::SendAnswers,
                &env,
            )
            .unwrap();

        assert_eq!(ticket.mode, RunMode::Terminal);
        assert!(ticket.prompt.starts_with("/sw:build "));
        assert_eq!(
            answers.prompt,
            format!("/sw:grill \"{}\"", space.join("plans/v1/plan.md").display())
        );
        assert!(
            matches!(answers.session, Some(SessionUse::Resume(_))),
            "the plan's one session"
        );
    }

    fn put_plan(root: &std::path::Path) -> std::path::PathBuf {
        let space = root.join("notes");
        std::fs::create_dir_all(space.join("plans/v1/tickets")).unwrap();
        std::fs::write(
            space.join("plans/v1/plan.md"),
            "---\ntype: plan\nstate: draft\n---\n# Plan v1\n",
        )
        .unwrap();
        std::fs::write(
            space.join("plans/v1/tickets/TICK-021.md"),
            "---\ntype: ticket\nid: TICK-021\nstate: todo\n---\n# T\n",
        )
        .unwrap();
        space
    }

    #[test]
    fn a_run_names_its_plans_log_and_opens_in_wezterm_when_installed() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());
        let space = put_plan(root.path());

        let first = notes(&config)
            .prepare_run("plans/v1/plan.md", None, None, RunFor::NextStep, &env)
            .unwrap();
        let wezterm = root.path().join("bin/wezterm");
        std::fs::write(&wezterm, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&wezterm, std::fs::Permissions::from_mode(0o755)).unwrap();
        let second = notes(&config)
            .prepare_run(
                "plans/v1/tickets/TICK-021.md",
                None,
                None,
                RunFor::NextStep,
                &env,
            )
            .unwrap();

        let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
        let uid = text
            .lines()
            .find_map(|l| l.strip_prefix("uid: "))
            .expect("the plan has a uid for its log");
        assert_eq!(first.plan_uid.as_deref(), Some(uid));
        assert_eq!(
            second.plan_uid.as_deref(),
            Some(uid),
            "the same plan, the same log"
        );
        assert_eq!(first.terminal, slate_core::agents::Terminal::Terminal);
        assert_eq!(second.terminal, slate_core::agents::Terminal::WezTerm);
        assert_eq!(second.wezterm, Some(wezterm));
    }

    #[test]
    fn the_run_label_comes_from_the_core() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        put_plan(root.path());

        let plan = notes(&config).next_step("plans/v1/plan.md", None).unwrap();
        let ticket = notes(&config)
            .next_step("plans/v1/tickets/TICK-021.md", Some(AgentKind::OpenCode))
            .unwrap();

        assert_eq!(plan.label, "Grill with Claude");
        assert_eq!(ticket.label, "Build TICK-021");
        assert!(notes(&config).next_step("b.md", None).is_err());
    }

    fn logged(config: &SpacesConfig, uid: &str, id: u64, session: &str) {
        slate_core::runs::RunLog::new(config.runs_dir())
            .append(&crate::agent::RunRecord {
                id,
                space: "notes".into(),
                page: "plans/v1/plan.md".into(),
                plan: Some("plans/v1/plan.md".into()),
                plan_uid: Some(uid.into()),
                agent: AgentKind::Claude,
                mode: RunMode::Headless,
                command: "claude -p".into(),
                prompt: "/sw:grill".into(),
                session: Some(session.into()),
                started: 100 * id as i64,
                ended: Some(100 * id as i64 + 30),
                exit_code: Some(0),
                pages: vec!["plans/v1/plan.md".into()],
                running: false,
            })
            .unwrap();
    }

    #[test]
    fn a_plans_sessions_come_from_its_log_and_can_be_made_current_or_forgotten() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());
        let space = put_plan(root.path());
        std::fs::write(
            space.join("plans/v1/plan.md"),
            "---\ntype: plan\nstate: draft\nuid: plan0001\nagent_session: claude:s2\n---\n# Plan v1\n",
        )
        .unwrap();
        logged(&config, "plan0001", 1, "s1");
        logged(&config, "plan0001", 2, "s1");
        logged(&config, "plan0001", 3, "s2");
        // s1's transcript, in a fixture home.
        let projects = slate_core::transcript::claude_project_dir(&env.home, &space);
        std::fs::create_dir_all(&projects).unwrap();
        std::fs::write(
            projects.join("s1.jsonl"),
            "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"hi\"}}\n",
        )
        .unwrap();

        let view = notes(&config)
            .plan_sessions("plans/v1/tickets/TICK-021.md", &["s2".to_string()], &env)
            .unwrap();

        assert_eq!(
            (view.plan.as_str(), view.title.as_str()),
            ("plans/v1/plan.md", "Plan v1")
        );
        let rows: Vec<(&str, usize, bool, bool, bool)> = view
            .sessions
            .iter()
            .map(|s| {
                (
                    s.summary.id.as_str(),
                    s.summary.run_count,
                    s.summary.current,
                    s.summary.live,
                    s.transcript,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [("s2", 1, true, true, false), ("s1", 2, false, false, true)]
        );
        let turns = notes(&config)
            .session_transcript(
                "plans/v1/plan.md",
                &AgentSession {
                    agent: AgentKind::Claude,
                    id: "s1".into(),
                },
                &env,
            )
            .unwrap();
        assert_eq!(turns[0].text, "hi");

        notes(&config)
            .make_session_current(
                "plans/v1/plan.md",
                &AgentSession {
                    agent: AgentKind::Claude,
                    id: "s1".into(),
                },
            )
            .unwrap();
        let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
        assert!(text.contains("agent_session: claude:s1\n"), "{text}");

        notes(&config)
            .forget_session("plans/v1/plan.md", "s1")
            .unwrap();
        let text = std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap();
        assert!(
            !text.contains("agent_session"),
            "the current one goes: {text}"
        );
        let view = notes(&config)
            .plan_sessions("plans/v1/plan.md", &[], &env)
            .unwrap();
        let ids: Vec<&str> = view
            .sessions
            .iter()
            .map(|s| s.summary.id.as_str())
            .collect();
        assert_eq!(ids, ["s2"]);
    }

    #[test]
    fn the_agents_tab_lists_live_sessions_with_their_plans() {
        let presence = vec![
            slate_core::presence::SessionPresence {
                id: "s1".into(),
                client: "claude-code".into(),
                last_seen: 500,
                pages: vec![
                    slate_core::presence::Touched {
                        space: "notes".into(),
                        path: "plans/v1/grill/round-01.md".into(),
                        at: 500,
                    },
                    slate_core::presence::Touched {
                        space: "work".into(),
                        path: "x.md".into(),
                        at: 400,
                    },
                ],
            },
            slate_core::presence::SessionPresence {
                id: "elsewhere".into(),
                client: "opencode".into(),
                last_seen: 600,
                pages: vec![slate_core::presence::Touched {
                    space: "work".into(),
                    path: "y.md".into(),
                    at: 600,
                }],
            },
        ];
        let live = vec![
            crate::agent::LiveProcess {
                space: "notes".into(),
                plan: "plans/v2/plan.md".into(),
                session: "s2".into(),
                agent: AgentKind::OpenCode,
                last_active: 700,
            },
            crate::agent::LiveProcess {
                space: "notes".into(),
                plan: "plans/v1/plan.md".into(),
                session: "s1".into(),
                agent: AgentKind::Claude,
                last_active: 450,
            },
        ];

        let rows = live_sessions("notes", &live, &presence, |page| {
            let folder = page
                .split("/grill/")
                .next()
                .unwrap()
                .trim_end_matches("/plan.md");
            Some((format!("{folder}/plan.md"), format!("Plan {folder}")))
        });

        let got: Vec<(&str, &str, Option<&str>, i64)> = rows
            .iter()
            .map(|r| {
                (
                    r.id.as_str(),
                    r.agent.as_str(),
                    r.plan.as_deref(),
                    r.last_seen,
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("s2", "OpenCode", Some("plans/v2/plan.md"), 700),
                ("s1", "Claude", Some("plans/v1/plan.md"), 500)
            ]
        );
        assert_eq!(
            rows[1].pages,
            ["plans/v1/grill/round-01.md"],
            "only this Space's"
        );
    }

    #[test]
    fn a_missing_cli_or_a_page_with_no_step_is_refused() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());

        let opencode = notes(&config).prepare_run(
            "b.md",
            Some(AgentKind::OpenCode),
            None,
            RunFor::NextStep,
            &env,
        );
        let no_step = notes(&config).prepare_run("b.md", None, None, RunFor::NextStep, &env);

        assert!(
            opencode
                .unwrap_err()
                .starts_with("OpenCode isn't installed")
        );
        assert!(
            no_step
                .unwrap_err()
                .starts_with("Copy for Claude has no `/sw:` command")
        );
    }

    #[test]
    fn new_session_drops_the_plans_session() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let space = root.path().join("notes");
        std::fs::create_dir_all(space.join("plans/v1")).unwrap();
        let plan = "---\ntype: plan\n---\n# V1\n";
        std::fs::write(
            space.join("plans/v1/plan.md"),
            "---\ntype: plan\nagent_session: claude:u1\n---\n# V1\n",
        )
        .unwrap();

        let dropped = notes(&config)
            .drop_agent_session("plans/v1/plan.md")
            .unwrap();

        assert_eq!(dropped.as_deref(), Some("plans/v1/plan.md"));
        assert_eq!(
            std::fs::read_to_string(space.join("plans/v1/plan.md")).unwrap(),
            plan
        );
        assert_eq!(notes(&config).drop_agent_session("b.md").unwrap(), None);
    }

    #[test]
    fn settings_show_the_exact_commands_before_the_first_run() {
        let root = tempfile::TempDir::new().unwrap();
        let config = config_with_space(root.path());
        let env = agent_env(root.path());

        let view = agents_view(&config, &env).unwrap();

        let claude = &view.agents[0];
        assert_eq!(claude.name, "claude");
        assert_eq!(
            claude.path.as_deref(),
            Some(root.path().join("bin/claude").to_str().unwrap())
        );
        assert!(
            claude.headless.starts_with(
                "cd '<project repo>' && claude -p --input-format stream-json --output-format stream-json --verbose --session-id '<session id>' --allowedTools mcp__slate,Read,Grep,Glob --permission-prompts none"
            ),
            "{}",
            claude.headless
        );
        assert!(claude.headless.contains("stdin: {"), "{}", claude.headless);
        assert_eq!(view.agents[1].path, None);
        assert_eq!(
            view.agents[1].headless,
            "cd '<project repo>' && opencode run --session '<session id>' --format json '<prompt>'"
        );
    }
    #[test]
    fn quick_capture_saves_into_the_default_space_and_says_where() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let day: Date = "2026-12-24".parse().unwrap();
        let note = Capture::Note("Plan a CSV import".to_string());
        let todo = Capture::Todo("Book dentist".to_string());
        let target = |space: &str, path: &str| CaptureTarget {
            space: space.to_string(),
            path: path.to_string(),
        };

        assert_eq!(
            capture_target(&config, &note).unwrap(),
            target("notes", "inbox/plan-a-csv-import.md")
        );
        let watchers = SpaceWatchers::default();
        assert_eq!(
            capture(&config, &watchers, &note, day).unwrap(),
            target("notes", "inbox/plan-a-csv-import.md")
        );
        // Never over it: the next one takes the next name.
        assert_eq!(
            capture(&config, &watchers, &note, day).unwrap(),
            target("notes", "inbox/plan-a-csv-import-2.md")
        );
        assert_eq!(
            capture(&config, &watchers, &todo, day).unwrap(),
            target("notes", "todo.md")
        );
        assert_eq!(
            std::fs::read_to_string(root.path().join("notes/todo.md")).unwrap(),
            "* [ ] Book dentist\n"
        );
        assert!(capture(&config, &watchers, &Capture::Todo(" ".to_string()), day).is_err());
    }

    #[test]
    fn quick_capture_opens_in_the_focused_window_else_the_default_spaces_else_the_first() {
        let mut windows = Windows::default();
        assert_eq!(capture_window(&windows, None, "notes"), None);
        windows.open("main", "work", None);
        windows.open("space-1", "notes", None);

        assert_eq!(
            capture_window(&windows, Some("main"), "notes").as_deref(),
            Some("main")
        );
        assert_eq!(
            capture_window(&windows, None, "notes").as_deref(),
            Some("space-1")
        );
        assert_eq!(
            capture_window(&windows, Some("gone"), "home").as_deref(),
            Some("main")
        );
    }

    #[test]
    fn a_run_is_told_to_the_notifier_once_it_has_ended() {
        let mut run = crate::agent::RunRecord {
            id: 7,
            space: "notes".to_string(),
            page: "plans/v1/plan.md".to_string(),
            plan: None,
            plan_uid: None,
            agent: AgentKind::Claude,
            mode: RunMode::Headless,
            command: String::new(),
            prompt: String::new(),
            session: None,
            started: 1,
            ended: None,
            exit_code: None,
            pages: Vec::new(),
            running: true,
        };
        assert!(finished_run(&run).is_none());
        run.running = false;
        assert!(finished_run(&run).is_none(), "not started yet");
        run.ended = Some(2);
        run.exit_code = Some(0);
        let finished = finished_run(&run).unwrap();
        assert_eq!(
            (
                finished.id,
                finished.space.as_str(),
                finished.page.as_str(),
                finished.agent.as_str(),
                finished.exit_code
            ),
            (7, "notes", "plans/v1/plan.md", "Claude Code", Some(0))
        );
    }

    #[test]
    fn a_notification_click_opens_its_page_by_its_path_link() {
        let note = Notification {
            space: "notes".to_string(),
            path: "plans/v1/plan.md".to_string(),
            line: None,
            title: String::new(),
            body: String::new(),
        };
        let link = notification_link(&note);
        assert_eq!(link, "slate://notes/open/plans/v1/plan");
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        std::fs::create_dir_all(root.path().join("notes/plans/v1")).unwrap();
        std::fs::write(root.path().join("notes/plans/v1/plan.md"), "# V1\n").unwrap();
        let target = route_link(&config, &Windows::default(), &link).unwrap();
        assert_eq!(target.path, "plans/v1/plan.md");
    }
}
