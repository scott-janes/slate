//! The desktop app: a Tauri v2 window over the default Space. Each command
//! is a thin call into slate-core; the UI (`app/ui`) calls them by name
//! through `invoke`. A watcher on the default Space sends Pages changed
//! outside slate to the UI as `page-changes` events.

use std::sync::{Arc, Mutex, OnceLock};

use jiff::civil::Date;
use serde::Serialize;
use slate_core::clock::Clock;
use slate_core::pages::Author;
use slate_core::settings::Settings;
use slate_core::spaces::SpacesConfig;
use slate_core::watcher::{Change, Origin, Timing, Watcher};

/// The event each batch of outside changes is sent on (`PAGE_CHANGES_EVENT`
/// in `ui/src/lib/api.ts`).
const PAGE_CHANGES: &str = "page-changes";

/// What the app keeps between commands.
struct State {
    config: SpacesConfig,
    clock: Arc<dyn Clock>,
    fonts: OnceLock<Vec<String>>,
    /// Watches the default Space; `None` if it couldn't start.
    watcher: Mutex<Option<Watcher>>,
}

impl State {
    /// The installed font families, read from the OS once.
    fn fonts(&self) -> &[String] {
        self.fonts.get_or_init(installed_fonts)
    }
}

/// The default Space as the file tree shows it.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct SpaceView {
    pub name: String,
    pub pages: Vec<String>,
}

/// The settings with what the Settings screen needs to show them.
#[derive(Debug, Serialize)]
pub struct SettingsView {
    pub settings: Settings,
    /// The installed font families, sorted.
    pub fonts: Vec<String>,
    /// The font in use: the chosen one if installed, else the default.
    pub font: String,
    /// The font used when none is chosen.
    pub default_font: String,
}

/// A task line after the preview ticked or unticked it.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ToggledTask {
    /// The box is now ticked.
    pub done: bool,
    /// The Page's whole text as written, for the editor to show.
    pub text: String,
}

type CommandResult<T> = Result<T, String>;

fn text<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub fn space(config: &SpacesConfig) -> CommandResult<SpaceView> {
    let spaces = config.load().map_err(text)?;
    let space = spaces.default_space();
    Ok(SpaceView {
        name: space.name().to_string(),
        pages: space.pages().map_err(text)?,
    })
}

pub fn read_page(config: &SpacesConfig, path: &str) -> CommandResult<String> {
    let spaces = config.load().map_err(text)?;
    let page = spaces.default_space().read(path).map_err(text)?;
    Ok(page.text().to_string())
}

/// Watches the default Space, calling `send` with each batch of Pages
/// changed outside slate (slate's own writes, told to the watcher by
/// `save_page` and `toggle_task`, are left out).
pub fn watch(
    config: &SpacesConfig,
    timing: Arc<dyn Timing>,
    send: impl Fn(Vec<Change>) + Send + 'static,
) -> CommandResult<Watcher> {
    let spaces = config.load().map_err(text)?;
    let space = spaces.default_space();
    Watcher::start(
        space,
        slate_core::watcher::DEBOUNCE,
        timing,
        move |changes| {
            let outside: Vec<Change> = changes
                .into_iter()
                .filter(|c| c.origin == Origin::Outside)
                .collect();
            if !outside.is_empty() {
                send(outside);
            }
        },
    )
    .map_err(text)
}

pub fn save_page(
    config: &SpacesConfig,
    watcher: Option<&Watcher>,
    path: &str,
    text_: &str,
) -> CommandResult<()> {
    let spaces = config.load().map_err(text)?;
    let written = spaces
        .default_space()
        .write(path, text_, Author::User)
        .map_err(text)?;
    if let Some(watcher) = watcher {
        watcher.wrote(&written);
    }
    Ok(())
}

/// Ticks or unticks the task on 1-based `line` of the default Space's Page
/// at `path`, which must still read `expected` (Cards get their Done date).
pub fn toggle_task(
    config: &SpacesConfig,
    watcher: Option<&Watcher>,
    path: &str,
    line: usize,
    expected: &str,
    today: Date,
) -> CommandResult<ToggledTask> {
    let spaces = config.load().map_err(text)?;
    let toggled = spaces
        .default_space()
        .toggle_task(path, line, expected, Author::User, today)
        .map_err(text)?;
    if let Some(watcher) = watcher {
        watcher.wrote(&toggled.written);
    }
    Ok(ToggledTask {
        done: toggled.done,
        text: toggled.text,
    })
}

pub fn settings(config: &SpacesConfig, fonts: &[String]) -> CommandResult<SettingsView> {
    let settings = config.load_settings().map_err(text)?;
    Ok(SettingsView {
        font: settings.appearance.font(fonts),
        default_font: slate_core::settings::default_font(fonts),
        fonts: fonts.to_vec(),
        settings,
    })
}

pub fn save_settings(
    config: &SpacesConfig,
    fonts: &[String],
    new: Settings,
) -> CommandResult<SettingsView> {
    config.save_settings(&new).map_err(text)?;
    settings(config, fonts)
}

mod commands {
    use super::*;

    #[tauri::command]
    pub fn space(state: tauri::State<'_, State>) -> CommandResult<SpaceView> {
        super::space(&state.config)
    }

    #[tauri::command]
    pub fn read_page(state: tauri::State<'_, State>, path: String) -> CommandResult<String> {
        super::read_page(&state.config, &path)
    }

    #[tauri::command]
    pub fn save_page(
        state: tauri::State<'_, State>,
        path: String,
        text: String,
    ) -> CommandResult<()> {
        let watcher = state.watcher.lock().unwrap();
        super::save_page(&state.config, watcher.as_ref(), &path, &text)
    }

    #[tauri::command]
    pub fn toggle_task(
        state: tauri::State<'_, State>,
        path: String,
        line: usize,
        text: String,
    ) -> CommandResult<ToggledTask> {
        let watcher = state.watcher.lock().unwrap();
        super::toggle_task(
            &state.config,
            watcher.as_ref(),
            &path,
            line,
            &text,
            state.clock.today(),
        )
    }

    #[tauri::command]
    pub fn settings(state: tauri::State<'_, State>) -> CommandResult<SettingsView> {
        super::settings(&state.config, state.fonts())
    }

    #[tauri::command]
    pub fn save_settings(
        state: tauri::State<'_, State>,
        settings: Settings,
    ) -> CommandResult<SettingsView> {
        super::save_settings(&state.config, state.fonts(), settings)
    }
}

/// The font families installed on this Mac, sorted and without duplicates.
fn installed_fonts() -> Vec<String> {
    let mut families = font_kit::source::SystemSource::new()
        .all_families()
        .unwrap_or_default();
    families.retain(|f| !f.starts_with('.'));
    families.sort_by_key(|f| f.to_lowercase());
    families.dedup();
    families
}

/// Opens the window and runs until it closes.
pub fn run(config: SpacesConfig, clock: Arc<dyn Clock>) -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .manage(State {
            config,
            clock,
            fonts: OnceLock::new(),
            watcher: Mutex::new(None),
        })
        .setup(|app| {
            use tauri::{Emitter, Manager};
            let handle = app.handle().clone();
            let state = app.state::<State>();
            let timing = Arc::new(slate_core::watcher::RealTiming::default());
            match watch(&state.config, timing, move |changes| {
                let _ = handle.emit(PAGE_CHANGES, changes);
            }) {
                Ok(watcher) => *state.watcher.lock().unwrap() = Some(watcher),
                // The app still works; it just won't see outside changes.
                Err(e) => eprintln!("slate: not watching for outside changes: {e}"),
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::space,
            commands::read_page,
            commands::save_page,
            commands::toggle_task,
            commands::settings,
            commands::save_settings,
        ])
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }

    #[test]
    fn space_lists_the_default_space_pages() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        assert_eq!(
            space(&config).unwrap(),
            SpaceView {
                name: "notes".to_string(),
                pages: vec!["b.md".to_string(), "plans/a.md".to_string()],
            }
        );
    }

    #[test]
    fn a_saved_page_reads_back_and_keeps_its_uid() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());

        save_page(&config, None, "plans/a.md", "# A, edited\n").unwrap();

        assert_eq!(
            read_page(&config, "plans/a.md").unwrap(),
            "---\nuid: k3f9x2qa\n---\n# A, edited\n"
        );
    }

    #[test]
    fn toggling_a_task_ticks_a_card_with_its_done_date_and_returns_the_page() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        save_page(
            &config,
            None,
            "b.md",
            "# B\n* [ ] Ship [status: in-progress]\n- [ ] plain\n",
        )
        .unwrap();
        let today: Date = "2026-12-24".parse().unwrap();

        let card = toggle_task(
            &config,
            None,
            "b.md",
            2,
            "* [ ] Ship [status: in-progress]",
            today,
        );
        let plain = toggle_task(&config, None, "b.md", 3, "- [ ] plain", today);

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
        assert_eq!(read_page(&config, "b.md").unwrap(), after);
    }

    #[test]
    fn toggling_a_line_that_changed_is_an_error_and_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let today: Date = "2026-12-24".parse().unwrap();

        let err = toggle_task(&config, None, "b.md", 1, "- [ ] gone", today).unwrap_err();

        assert!(err.contains("line 1 of `b.md`"), "{err}");
        assert_eq!(read_page(&config, "b.md").unwrap(), "# B\n");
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
        assert_eq!(space(&config).unwrap().name, "notes");
    }

    #[test]
    fn the_watcher_sends_outside_changes_but_not_the_apps_own_saves_and_ticks() {
        use slate_core::watcher::{ChangeKind, ManualTiming};
        use std::time::{Duration, Instant};

        let root = tempfile::tempdir().unwrap();
        let config = config_with_space(root.path());
        let timing = Arc::new(ManualTiming::new());
        let (tx, rx) = std::sync::mpsc::channel();
        let watcher = watch(&config, timing.clone(), move |c| {
            let _ = tx.send(c);
        })
        .unwrap();
        let today: Date = "2026-12-24".parse().unwrap();

        save_page(&config, Some(&watcher), "b.md", "# B\n- [ ] milk\n").unwrap();
        toggle_task(&config, Some(&watcher), "b.md", 2, "- [ ] milk", today).unwrap();
        std::fs::write(root.path().join("notes/plans/a.md"), "# A, by Claude\n").unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        while watcher.pending() != ["b.md", "plans/a.md"] {
            assert!(Instant::now() < until, "pending: {:?}", watcher.pending());
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(150));
        timing.advance(slate_core::watcher::DEBOUNCE);

        let batch = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            batch,
            vec![Change {
                path: "plans/a.md".to_string(),
                kind: ChangeKind::Changed,
                origin: Origin::Outside,
            }]
        );
    }
}
