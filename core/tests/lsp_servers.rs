//! Which language server a file has and how it is started
//! (`slate_core::lsp`'s table with the user's settings over it), and the
//! checkout it reads (`Space::code_review_head`), on real git in temp
//! repositories. The programs are files that are never started.

mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use slate_core::code_review::ReviewHead;
use slate_core::lsp::{Found, Launch, Programs, ServerSettings, find, has_server, rows, server_of};
use slate_core::runner::SystemRunner;
use support::TempSpace;

/// A file that could be run, at `dir`/`name`.
fn program(dir: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let file = dir.join(if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    });
    std::fs::write(&file, "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, PermissionsExt::from_mode(0o755)).unwrap();
    }
    file
}

fn set(name: &str, command: &str, off: bool) -> BTreeMap<String, ServerSettings> {
    let command = command.to_string();
    BTreeMap::from([(name.to_string(), ServerSettings { command, off })])
}

fn programs(home: &Path, path: &[&Path]) -> Programs {
    Programs {
        home: home.to_path_buf(),
        path: std::env::join_paths(path).unwrap().into_string().unwrap(),
        extra: Vec::new(),
    }
}

/// How the server of the file `file` starts.
fn found(
    file: &str,
    settings: &BTreeMap<String, ServerSettings>,
    programs: &Programs,
    checkout: &Path,
) -> Found {
    find(
        server_of(file).unwrap().0,
        settings,
        programs,
        Some(checkout),
    )
}

fn at(found: Found) -> Launch {
    match found {
        Found::At(launch) => launch,
        other => panic!("{other:?}"),
    }
}

fn missing(program: &str) -> Found {
    Found::Missing {
        program: program.into(),
    }
}

#[test]
fn a_files_extension_says_its_server_and_language() {
    let of = |path: &str| server_of(path).map(|(s, language)| (s.name, language));

    assert_eq!(of("core/src/lib.rs"), Some(("rust-analyzer", "rust")));
    let ts = "typescript-language-server";
    for (path, language) in [
        ("a.ts", "typescript"),
        ("a.mts", "typescript"),
        ("a.cts", "typescript"),
        ("a.tsx", "typescriptreact"),
        ("a.test.js", "javascript"),
        ("a.mjs", "javascript"),
        ("a.cjs", "javascript"),
        ("a.JSX", "javascriptreact"),
    ] {
        assert_eq!(of(path), Some((ts, language)), "{path}");
    }
    assert_eq!(of("ui/App.svelte"), Some(("svelteserver", "svelte")));
    assert_eq!(of("main.go"), Some(("gopls", "go")));
    assert_eq!(of("main.py"), Some(("pyright-langserver", "python")));
    for path in ["README.md", "Makefile", "src.rs/readme", "rs"] {
        assert_eq!(of(path), None, "{path}");
    }
}

#[test]
fn a_server_is_the_one_on_the_path_or_the_users_own() {
    let dir = tempfile::tempdir().unwrap();
    let (bin, checkout) = (dir.path().join("bin"), dir.path().join("repo"));
    let gopls = program(&bin, "gopls");
    let pyright = program(&bin, "pyright-langserver");
    let mine = program(&dir.path().join("my tools"), "ra");
    let here = programs(dir.path(), &[&bin]);
    let none = BTreeMap::new();

    let launch = at(found("a.go", &none, &here, &checkout));
    assert_eq!((launch.program, launch.args.len()), (gopls.clone(), 0));
    let launch = at(found("a.py", &none, &here, &checkout));
    assert_eq!(
        (launch.program, launch.args),
        (pyright, vec!["--stdio".into()])
    );
    // It says which one isn't there, and slate never installs it.
    assert_eq!(
        found("a.rs", &none, &here, &checkout),
        missing("rust-analyzer")
    );

    // Another program for it, by name, whole path or from the home folder.
    let ra = set("rust-analyzer", "gopls -v \"two words\"", false);
    let launch = at(found("a.rs", &ra, &here, &checkout));
    assert_eq!(
        (launch.program, launch.args),
        (gopls, vec!["-v".into(), "two words".into()])
    );
    let ra = set("rust-analyzer", &format!("\"{}\"", mine.display()), false);
    assert_eq!(at(found("a.rs", &ra, &here, &checkout)).program, mine);
    let name = mine.file_name().unwrap().to_str().unwrap();
    let ra = set("rust-analyzer", &format!("\"~/my tools/{name}\""), false);
    assert_eq!(at(found("a.rs", &ra, &here, &checkout)).program, mine);
    let ra = set("rust-analyzer", "my-ra --fast", false);
    assert_eq!(found("a.rs", &ra, &here, &checkout), missing("my-ra"));

    // Off, whether it is there or not; the others aren't.
    let off = set("gopls", "", true);
    assert_eq!(found("a.go", &off, &here, &checkout), Found::Off);
    assert!(matches!(
        found("a.py", &off, &here, &checkout),
        Found::At(_)
    ));
}

#[test]
fn rustups_and_gos_own_folders_are_looked_in_too() {
    let dir = tempfile::tempdir().unwrap();
    let ra = program(&dir.path().join(".cargo/bin"), "rust-analyzer");
    let gopls = program(&dir.path().join("go/bin"), "gopls");
    let here = programs(dir.path(), &[]);
    let (none, checkout) = (BTreeMap::new(), dir.path().join("repo"));

    assert_eq!(at(found("a.rs", &none, &here, &checkout)).program, ra);
    assert_eq!(at(found("a.go", &none, &here, &checkout)).program, gopls);
}

#[test]
fn a_repository_never_says_what_is_started() {
    let dir = tempfile::tempdir().unwrap();
    let checkout = dir.path().join("repo");
    let bin = checkout.join("tools");
    program(&bin, "gopls");
    // The main checkout's, while the review is in a worktree.
    let modules = dir.path().join("main/node_modules/.bin");
    program(&modules, "gopls");
    // Another, by its way from the folder the test runs in.
    let planted = dir.path().join("planted");
    program(&planted, "gopls");
    let up = std::env::current_dir()
        .unwrap()
        .components()
        .skip(1)
        .count();
    let down: PathBuf = planted.components().skip(1).collect();
    let relative = PathBuf::from("../".repeat(up)).join(down);
    assert!(relative.is_relative() && (cfg!(windows) || relative.is_dir()));
    let good = dir.path().join("bin");
    std::fs::create_dir(&good).unwrap();
    let here = programs(
        dir.path(),
        &[&bin, &modules, &relative, Path::new(""), &good],
    );
    let none = BTreeMap::new();

    assert_eq!(found("a.go", &none, &here, &checkout), missing("gopls"));
    let beside = format!("{}/gopls", relative.display());
    let mine = set("gopls", &format!("\"{beside}\""), false);
    assert_eq!(found("a.go", &mine, &here, &checkout), missing(&beside));

    // Nor what the server itself finds on its `PATH` (`node`, `cargo`).
    program(&good, "gopls");
    let launch = at(found("a.go", &none, &here, &checkout));
    let path: Vec<_> = std::env::split_paths(&launch.path).collect();
    assert_eq!(
        path,
        [
            good,
            dir.path().join(".cargo/bin"),
            dir.path().join("go/bin")
        ]
    );
}

#[test]
fn settings_lists_every_server_with_what_is_found() {
    let dir = tempfile::tempdir().unwrap();
    let gopls = program(dir.path(), "gopls");
    let pyright = program(dir.path(), "pyright-langserver");
    let here = programs(dir.path(), &[dir.path()]);

    let listed: Vec<_> = rows(&set("gopls", "", true), &here)
        .into_iter()
        .map(|r| (r.name, r.extensions.join(" "), r.command, r.found))
        .collect();

    let row = |name, extensions: &str, command: &str, found: Option<&PathBuf>| {
        let found = found.map(|f| f.display().to_string());
        (name, extensions.to_string(), command.to_string(), found)
    };
    assert_eq!(
        listed,
        [
            row("rust-analyzer", "rs", "rust-analyzer", None),
            row(
                "typescript-language-server",
                "ts tsx js jsx mjs cjs mts cts",
                "typescript-language-server --stdio",
                None
            ),
            row("svelteserver", "svelte", "svelteserver --stdio", None),
            // There, and off.
            row("gopls", "go", "gopls", Some(&gopls)),
            row(
                "pyright-langserver",
                "py",
                "pyright-langserver --stdio",
                Some(&pyright)
            ),
        ]
    );
}

#[test]
fn a_change_has_a_server_when_one_of_its_files_has_one_that_is_here_and_on() {
    let dir = tempfile::tempdir().unwrap();
    program(dir.path(), "gopls");
    let here = programs(dir.path(), &[dir.path()]);
    let has = |files: &[&str], settings| {
        let of = ReviewHead {
            head: "a1b2c3d".into(),
            files: files.iter().map(|f| (f.to_string(), "".into())).collect(),
            repo: dir.path().to_path_buf(),
            checkout: None,
        };
        has_server(&of, &settings, &here)
    };

    assert!(has(&["notes.md", "a.rs", "b.go"], BTreeMap::new()));
    assert!(!has(&["notes.md", "a.rs"], BTreeMap::new()));
    assert!(!has(&["b.go"], set("gopls", "", true)));
    assert!(!has(&["b.go"], set("gopls", "nowhere", false)));
}

const PLAN: &str = "projects/app/plans/2026-01-14-auth/plan.md";
const TICKET: &str = "projects/app/plans/2026-01-14-auth/tickets/TICK-001-login.md";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A Space whose project's repository has two commits; the folder
/// `_config.md` names, and the build's range.
fn built(space: &TempSpace, folder: &str) -> (PathBuf, String, String) {
    space.put(
        "_config.md",
        &format!(
            "| Repo path | Slug | Code review |\n|---|---|---|\n| ~/git/app{folder} | app | on |\n"
        ),
    );
    let repo = space.home().join("git/app");
    std::fs::create_dir_all(repo.join("web")).unwrap();
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    std::fs::write(repo.join("old.rs"), "old\n").unwrap();
    std::fs::write(repo.join("web/a.ts"), "one\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "--quiet", "-m", "Start"]);
    let base = git(&repo, &["rev-parse", "HEAD"]);
    std::fs::remove_file(repo.join("old.rs")).unwrap();
    std::fs::write(repo.join("web/a.ts"), "two\n").unwrap();
    std::fs::write(repo.join("logo.png"), b"\0\0").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "--quiet", "-m", "TICK-001: two"]);
    let head = git(&repo, &["rev-parse", "HEAD"]);
    space.put(PLAN, "---\ntype: plan\nstatus: doing\n---\n# Auth\n");
    space.put(TICKET, &format!("---\ntype: ticket\nid: TICK-001\nstatus: awaiting-you\nreview_base: {base}\nreview_head: {head}\n---\n# TICK-001: Login\n"));
    (repo, base, head)
}

/// The checkout chosen for the ticket's review, links resolved.
fn checkout(space: &TempSpace) -> Option<PathBuf> {
    let spaces = space.spaces();
    let head = spaces
        .default_space()
        .code_review_head(TICKET, false, &space.home(), &SystemRunner::default())
        .unwrap();
    head.checkout.map(|c| c.canonicalize().unwrap())
}

#[test]
fn the_tickets_worktree_at_head_is_picked_then_the_main_checkout_at_it() {
    let space = TempSpace::new();
    let (repo, base, head) = built(&space, "");
    let worktree = repo.join(".worktrees/2026-01-14-auth-TICK-001");
    let real = |p: &Path| Some(p.canonicalize().unwrap());
    assert_eq!(checkout(&space), real(&repo));

    let at = worktree.to_str().unwrap();
    git(
        &repo,
        &["worktree", "add", "--quiet", "-b", "feat/x", at, &head],
    );
    assert_eq!(checkout(&space), real(&worktree));

    // Work that isn't committed doesn't rule it out.
    std::fs::write(worktree.join("web/a.ts"), "three\n").unwrap();
    assert_eq!(checkout(&space), real(&worktree));

    // It has gone on: the main checkout is still there.
    git(&worktree, &["commit", "--quiet", "-am", "More"]);
    assert_eq!(checkout(&space), real(&repo));

    // So has that.
    git(&repo, &["checkout", "--quiet", "--detach", &base]);
    assert_eq!(checkout(&space), None);

    // A folder there that is no worktree is the repository's, not itself.
    git(&repo, &["worktree", "remove", "--force", at]);
    git(&repo, &["checkout", "--quiet", "main"]);
    std::fs::create_dir_all(&worktree).unwrap();
    assert_eq!(checkout(&space), real(&repo));
}

#[test]
fn a_server_gets_the_files_shown_as_committed_from_the_repositorys_root() {
    let space = TempSpace::new();
    let (repo, _, head) = built(&space, "/web");
    std::fs::write(repo.join("web/a.ts"), "not committed\n").unwrap();
    let spaces = space.spaces();
    let read = |path: &str| {
        spaces.default_space().code_review_head(
            path,
            false,
            &space.home(),
            &SystemRunner::default(),
        )
    };

    let found = read(TICKET).unwrap();

    assert_eq!(found.head, head);
    // Neither the deleted file nor the picture.
    assert_eq!(found.files, [("web/a.ts".to_string(), "two\n".to_string())]);
    assert_eq!(checkout(&space), Some(repo.canonicalize().unwrap()));
    assert_eq!(
        read(PLAN).unwrap_err().to_string(),
        format!("`{PLAN}` isn't waiting for a code review")
    );
}
