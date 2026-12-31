//! Where slate keeps things outside a Space: rebuildable data in the cache
//! root (macOS may empty it), what you'd want back in the data root. Temp
//! dirs only.

mod support;

use std::path::Path;
use std::sync::Arc;

use slate_core::agents::{AgentKind, RunMode};
use slate_core::dirs::{Dirs, Migrated};
use slate_core::review::Review;
use slate_core::runs::{RunLog, RunRecord};
use slate_core::search::SearchIndex;
use slate_core::semantic::{Embedder, FakeEmbedder, SemanticIndex};
use support::TempSpace;

#[test]
fn rebuildable_things_go_in_the_cache_root_and_durable_ones_in_the_data_root() {
    let env = TempSpace::new();
    let config = env.config();
    let spaces = config.load().unwrap();
    let space = spaces.default_space();
    let caches = support::cache_root(&env.home());
    let data = support::data_root(&env.home());

    assert_eq!(config.cache_dir(space).unwrap(), caches.join("notes"));
    assert_eq!(config.models_dir(), caches.join(".models"));
    assert_eq!(config.presence_dir(), caches.join(".presence"));
    assert_eq!(config.data_dir(space).unwrap(), data.join("notes"));
    assert_eq!(config.runs_dir(), data.join("runs"));
    assert!(data.join("notes").is_dir(), "created on asking");
}

/// `under_home` gives the platform's own folders under the home it is
/// given, and reads no environment: [`Dirs::from_env`] applies XDG,
/// `%LOCALAPPDATA%`/`%APPDATA%` and slate's own variables after it.
#[test]
fn under_home_is_the_platforms_places_under_that_home() {
    let home = Path::new("/home/someone");
    let dirs = Dirs::under_home(home);

    assert_eq!(dirs.cache_root(), support::cache_root(home));
    assert_eq!(dirs.data_root(), support::data_root(home));
    assert!(dirs.cache_root().starts_with(home));
    assert!(dirs.data_root().starts_with(home));
}

/// The variables naming the platform's cache and data folders.
#[cfg(not(target_os = "macos"))]
const PLATFORM_VARS: [&str; 2] = if cfg!(windows) {
    ["LOCALAPPDATA", "APPDATA"]
} else {
    ["XDG_CACHE_HOME", "XDG_DATA_HOME"]
};

/// The roots with only `set` in the environment.
fn dirs_with(home: &Path, set: &[(&str, &Path)]) -> Dirs {
    Dirs::from_vars(home, |name| {
        set.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_os_str().to_owned())
    })
}

/// The platform's folders hold every app's files: slate's go in `slate`.
#[test]
#[cfg(not(target_os = "macos"))]
fn the_platforms_variables_move_the_roots_to_a_slate_folder_in_them() {
    let env = TempSpace::new();
    let (cache, data) = (env.root().join("c"), env.root().join("d"));
    let [cache_var, data_var] = PLATFORM_VARS;

    let dirs = dirs_with(&env.home(), &[(cache_var, &cache), (data_var, &data)]);

    assert_eq!(dirs.cache_root(), cache.join("slate"));
    assert_eq!(dirs.data_root(), data.join("slate"));
    // Empty or relative ones aren't used.
    let empty = [(cache_var, Path::new("")), (data_var, Path::new("data"))];
    let dirs = dirs_with(&env.home(), &empty);
    assert_eq!(dirs.cache_root(), support::cache_root(&env.home()));
    assert_eq!(dirs.data_root(), support::data_root(&env.home()));
}

#[test]
fn slates_own_variables_are_the_roots_and_win() {
    let env = TempSpace::new();
    let (cache, data) = (env.root().join("c"), env.root().join("d"));

    let dirs = dirs_with(
        &env.home(),
        &[
            ("XDG_CACHE_HOME", Path::new("/elsewhere")),
            ("LOCALAPPDATA", Path::new("/elsewhere")),
            ("SLATE_CACHE_DIR", &cache),
            ("SLATE_DATA_DIR", &data),
        ],
    );

    assert_eq!(dirs.cache_root(), cache);
    assert_eq!(dirs.data_root(), data);
}

/// 0.2.0 wrote straight into the platform's folders, beside other apps'.
#[test]
#[cfg(not(target_os = "macos"))]
fn what_0_2_0_left_in_the_platforms_folders_is_brought_in() {
    let env = TempSpace::new();
    let (cache, data) = (env.root().join("c"), env.root().join("d"));
    let put = |file: std::path::PathBuf| {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "kept\n").unwrap();
    };
    put(data.join("runs/abc123.jsonl"));
    put(data.join("runs/abc123.session"));
    put(data.join("runs/other-app.db"));
    put(data.join("notes/trash/a.2026-12-24T13-05-09.md"));
    put(data.join("notes/review.json"));
    put(data.join("firefox/review.json"));
    put(cache.join(".models/models--acme--embed/refs/main"));
    let [cache_var, data_var] = PLATFORM_VARS;
    let dirs = dirs_with(&env.home(), &[(cache_var, &cache), (data_var, &data)]);

    let migrated = dirs.migrate_misplaced(&["notes"]).unwrap();

    assert_eq!(migrated.moved.len(), 5);
    assert_eq!(
        files_under(&data),
        [
            "firefox/review.json",
            "runs/other-app.db",
            "slate/notes/review.json",
            "slate/notes/trash/a.2026-12-24T13-05-09.md",
            "slate/runs/abc123.jsonl",
            "slate/runs/abc123.session",
        ]
    );
    assert_eq!(
        files_under(&cache),
        ["slate/.models/models--acme--embed/refs/main"]
    );
    assert_eq!(
        dirs.migrate_misplaced(&["notes"]).unwrap(),
        Migrated::default()
    );
}

#[test]
fn the_data_root_can_be_moved_apart_from_the_cache_root() {
    let env = TempSpace::new();
    let config = env
        .config()
        .with_cache_root(env.root().join("cache"))
        .with_data_root(env.root().join("data"));
    let spaces = config.load().unwrap();

    assert_eq!(
        config.data_dir(spaces.default_space()).unwrap(),
        env.root().join("data/notes")
    );
    assert_eq!(config.runs_dir(), env.root().join("data/runs"));
    assert_eq!(config.models_dir(), env.root().join("cache/.models"));
    assert!(!env.home().join("Library").exists());
}

#[test]
fn trash_conflicts_and_review_state_are_kept_in_the_data_folder() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n");
    let config = env
        .config()
        .with_cache_root(env.root().join("cache"))
        .with_data_root(env.root().join("data"));
    let spaces = config.load().unwrap();
    let space = spaces.default_space();
    let at: jiff::civil::DateTime = "2026-12-24T13:05:09".parse().unwrap();

    let conflict = config.keep_conflict(space, "a.md", "# mine\n", at).unwrap();
    let trashed = config.trash_page(space, "a.md", at).unwrap();
    let review = Review::of(&config, space).unwrap();

    let data = env.root().join("data/notes");
    assert_eq!(conflict, data.join("conflicts/a.2026-12-24T13-05-09.md"));
    assert_eq!(trashed.copy, data.join("trash/a.2026-12-24T13-05-09.md"));
    assert_eq!(review.file(), data.join("review.json"));
    assert!(!env.root().join("cache").exists());
}

/// What an older slate left in the cache root: run logs, and per Space its
/// trash, conflicts and REVIEW state beside the rebuildable indexes.
fn old_cache(cache: &Path) {
    let put = |path: &str, text: &str| {
        let file = cache.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    put("runs/abc123.jsonl", "{\"id\":1}\n");
    put("notes/trash/plans/a.2026-12-24T13-05-09.md", "# A\n");
    put("notes/conflicts/b.2026-12-24T13-05-09.md", "# B\n");
    put("notes/review.json", "{}\n");
    put("notes/search/meta.json", "index\n");
    put("notes/semantic/vectors.bin", "vectors\n");
    put("work/trash/c.2026-12-24T13-05-09.md", "# C\n");
    put(".models/model.onnx", "model\n");
    put(".presence/s1.json", "{}\n");
}

fn split_dirs(env: &TempSpace) -> Dirs {
    Dirs::under_home(&env.home())
        .with_cache_root(env.root().join("cache"))
        .with_data_root(env.root().join("data"))
}

/// The files under `dir`, by `/`-separated relative path so one
/// expectation holds on every platform (Windows paths have `\`).
fn files_under(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path.strip_prefix(dir).unwrap();
                found.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn migrating_moves_durable_files_from_the_cache_and_leaves_the_rest() {
    let env = TempSpace::new();
    let dirs = split_dirs(&env);
    old_cache(dirs.cache_root());

    let migrated = dirs.migrate().unwrap();

    assert_eq!(
        files_under(dirs.data_root()),
        [
            "notes/conflicts/b.2026-12-24T13-05-09.md",
            "notes/review.json",
            "notes/trash/plans/a.2026-12-24T13-05-09.md",
            "runs/abc123.jsonl",
            "work/trash/c.2026-12-24T13-05-09.md",
        ]
    );
    assert_eq!(
        files_under(dirs.cache_root()),
        [
            ".models/model.onnx",
            ".presence/s1.json",
            "notes/search/meta.json",
            "notes/semantic/vectors.bin",
        ]
    );
    assert_eq!(migrated.moved.len(), 5);
    assert!(migrated.left.is_empty());
    assert_eq!(
        std::fs::read_to_string(
            dirs.data_root()
                .join("notes/trash/plans/a.2026-12-24T13-05-09.md")
        )
        .unwrap(),
        "# A\n"
    );
    assert!(
        !dirs.cache_root().join("notes/trash").exists(),
        "emptied folders go"
    );
    assert!(!dirs.cache_root().join("runs").exists());
}

#[test]
fn migrating_never_overwrites_what_the_data_root_has() {
    let env = TempSpace::new();
    let dirs = split_dirs(&env);
    old_cache(dirs.cache_root());
    let newer = dirs.data_root().join("notes/review.json");
    std::fs::create_dir_all(newer.parent().unwrap()).unwrap();
    std::fs::write(&newer, "{\"newer\":true}\n").unwrap();

    let migrated = dirs.migrate().unwrap();

    assert_eq!(
        std::fs::read_to_string(&newer).unwrap(),
        "{\"newer\":true}\n"
    );
    assert_eq!(migrated.left, [dirs.cache_root().join("notes/review.json")]);
    assert_eq!(
        std::fs::read_to_string(dirs.cache_root().join("notes/review.json")).unwrap(),
        "{}\n",
        "the cache's copy is left, not lost"
    );
}

#[test]
fn migrating_a_second_time_does_nothing() {
    let env = TempSpace::new();
    let dirs = split_dirs(&env);
    old_cache(dirs.cache_root());
    dirs.migrate().unwrap();
    let data = files_under(dirs.data_root());
    let cache = files_under(dirs.cache_root());

    let again = dirs.migrate().unwrap();

    assert_eq!(again, Migrated::default());
    assert_eq!(files_under(dirs.data_root()), data);
    assert_eq!(files_under(dirs.cache_root()), cache);
}

#[test]
fn migrating_with_no_cache_root_does_nothing() {
    let env = TempSpace::new();
    let dirs = split_dirs(&env);

    assert_eq!(dirs.migrate().unwrap(), Migrated::default());
    assert!(!dirs.data_root().exists());
}

#[test]
fn deleting_the_whole_cache_loses_only_what_rebuilds() {
    let env = TempSpace::new();
    env.put("a.md", "# A\n\nThe heron fishes by the pond.\n");
    env.put("b.md", "# B\n");
    let config = env
        .config()
        .with_cache_root(env.root().join("cache"))
        .with_data_root(env.root().join("data"));
    let spaces = config.load().unwrap();
    let space = spaces.default_space();
    let at: jiff::civil::DateTime = "2026-12-24T13:05:09".parse().unwrap();
    let embedder: Arc<dyn Embedder> = Arc::new(FakeEmbedder::default());
    SearchIndex::open(&config, space).unwrap();
    SemanticIndex::open(&config, space, embedder.clone()).unwrap();
    std::fs::create_dir_all(config.models_dir()).unwrap();
    let conflict = config.keep_conflict(space, "a.md", "# mine\n", at).unwrap();
    let trashed = config.trash_page(space, "b.md", at).unwrap();
    let review = Review::of(&config, space).unwrap();
    std::fs::write(review.file(), "{}\n").unwrap();
    let runs = RunLog::new(config.runs_dir());
    runs.append(&run()).unwrap();
    let durable = files_under(&env.root().join("data"));

    std::fs::remove_dir_all(env.root().join("cache")).unwrap();

    assert_eq!(files_under(&env.root().join("data")), durable);
    assert!(conflict.is_file() && trashed.copy.is_file());
    assert_eq!(runs.runs("abc123").len(), 1);
    let search = SearchIndex::open(&config, space).unwrap();
    assert_eq!(search.search("heron", 5).unwrap().hits[0].path, "a.md");
    let semantic = SemanticIndex::open(&config, space, embedder).unwrap();
    assert_eq!(
        semantic.search("heron pond", 5).unwrap().hits[0].path,
        "a.md"
    );
}

fn run() -> RunRecord {
    RunRecord {
        id: 1,
        space: "notes".into(),
        page: "plans/v1/plan.md".into(),
        plan: Some("plans/v1/plan.md".into()),
        plan_uid: Some("abc123".into()),
        agent: AgentKind::Claude,
        mode: RunMode::Headless,
        command: "claude -p".into(),
        prompt: "/sw:grill".into(),
        session: Some("s1".into()),
        started: 100,
        ended: None,
        exit_code: None,
        pages: Vec::new(),
        running: true,
        ticket: None,
        worktree: None,
    }
}

/// Help (Reference: settings and files) tells you where a plan's run history is: the data root's
/// `runs`, never the cache (which macOS may empty).
#[test]
fn help_names_the_folder_the_run_logs_are_in() {
    let help = include_str!("../../docs/help/13-reference-settings-and-files.md");
    // The doc spells the macOS paths out and names the Windows and Linux
    // roots beside them; runs are under the data root whatever the system.
    assert!(
        help.contains("`~/Library/Application Support/slate/runs/<plan uid>.jsonl`"),
        "{help}"
    );
    assert!(help.contains("`~/.local/share/slate`"), "{help}");
    assert!(!help.contains("Caches/slate/runs"), "{help}");
}
