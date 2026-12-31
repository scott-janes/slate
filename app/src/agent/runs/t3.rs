//! The t3 CLI as a run uses it: the command lines (`thread show`,
//! `configure`, `project add`), what its `--json` lines say, and what a
//! run does before it launches (the thread still there, the step's
//! model, a worktree registered as a project of its own).

use std::path::{Path, PathBuf};

use slate_core::agents::{AgentKind, AgentsSettings, CommandLine, SessionUse};

use super::ProcessRunner;

/// The `threadId` of a t3 `--json` line, when it names one.
pub(super) fn t3_thread_id(line: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    v["threadId"].as_str().map(str::to_string)
}

/// The `link` of a t3 `--json` line (`send` prints the thread's page).
pub(super) fn t3_link(line: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    v["link"].as_str().map(str::to_string)
}

/// The thread's page from what `t3 thread show --json` printed.
pub(super) fn t3_thread_link(shown: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(shown).ok()?;
    v["thread"]["link"].as_str().map(str::to_string)
}

/// The `runId` of a t3 `--json` line: the run `start` or `send` began.
pub(super) fn t3_run_id(line: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    v["runId"].as_str().map(str::to_string)
}

/// Whether a t3 line is only the launch ack: a thread id and no reply
/// or error. In Live mode the panel skips it — the poller streams what
/// the thread actually says.
pub(super) fn t3_ack(line: &str) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
        return false;
    };
    let said = |key: &str| v[key].as_str().is_some_and(|t| !t.trim().is_empty());
    v["threadId"].as_str().is_some() && !said("reply") && !said("error")
}

/// What a t3 `--json` line shows: its reply (or its error) as its own
/// lines; anything else (a status-only line) as it came, for the panel
/// to map.
pub(super) fn t3_text(line: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
        return vec![line.to_string()];
    };
    for key in ["reply", "error"] {
        if let Some(text) = v[key].as_str().filter(|t| !t.trim().is_empty()) {
            return text.lines().map(str::to_string).collect();
        }
    }
    vec![line.to_string()]
}

/// `t3 <args>`: the headless template's program, run from `/` with
/// the child's `PATH`.
pub(super) fn t3_cli(settings: &AgentsSettings, args: &[&str], path: &str) -> CommandLine {
    let program = slate_core::platform::split_words(&settings.commands(AgentKind::T3).headless)
        .into_iter()
        .next()
        .unwrap_or_else(|| "t3".to_string());
    CommandLine {
        program,
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: PathBuf::from("/"),
        env: vec![("PATH".to_string(), path.to_string())],
        stdin: None,
    }
}

/// `t3 thread show <id> --json`: whether the thread is still there.
pub(super) fn t3_show(settings: &AgentsSettings, id: &str, path: &str) -> CommandLine {
    t3_cli(settings, &["thread", "show", id, "--json"], path)
}

/// How many of a thread's latest messages a live poll asks for: `show`
/// prints only 10 unless told, and one run can say more than that.
pub(super) const T3_POLL_MESSAGES: &str = "200";

/// `t3 thread show <id> --messages 200 --json`: a live poll.
pub(super) fn t3_poll(settings: &AgentsSettings, id: &str, path: &str) -> CommandLine {
    t3_cli(
        settings,
        &[
            "thread",
            "show",
            id,
            "--messages",
            T3_POLL_MESSAGES,
            "--json",
        ],
        path,
    )
}

/// `t3 thread configure <id> --provider <p> --model <m>`, when the run
/// picked a model that has a provider (t3 takes only the pair).
pub(super) fn t3_configure(
    settings: &AgentsSettings,
    id: &str,
    model: Option<&str>,
    path: &str,
) -> Option<CommandLine> {
    let model = model.map(str::trim).filter(|m| !m.is_empty())?;
    let (provider, model) = slate_core::agents::t3_pair(settings, model);
    if provider.is_empty() {
        return None;
    }
    Some(t3_cli(
        settings,
        &[
            "thread",
            "configure",
            id,
            "--provider",
            provider,
            "--model",
            model,
            "--json",
        ],
        path,
    ))
}

/// `t3 project add <dir> --title <title>`: a worktree as a T3 project
/// of its own. A thread starts in the project holding its path, and
/// slate's worktrees sit inside the repo's (`.worktrees/`): unregistered,
/// a worktree's thread would work in the main checkout.
pub(super) fn t3_project_add(
    settings: &AgentsSettings,
    dir: &Path,
    title: Option<&str>,
    path: &str,
) -> CommandLine {
    let dir = dir.display().to_string();
    let mut args = vec!["project", "add", dir.as_str()];
    if let Some(title) = title {
        args.extend(["--title", title]);
    }
    t3_cli(settings, &args, path)
}

/// What `t3 project add` printed means the project is there: added now,
/// or already. (It exits 0 either way, and on failure too.)
fn project_there(out: &str) -> bool {
    out.contains("Added project") || out.contains("ProjectAlreadyExistsError")
}

/// Everything a t3 run does before its launcher: a resumed thread that
/// is gone (or a placeholder from a run that never adopted one) starts
/// a new thread instead; a resume gets the step's model set on the
/// thread; a worktree run's worktree is registered as its own project.
/// Returns the session the run launches with.
pub(super) fn prepare(
    runner: &dyn ProcessRunner,
    req: &super::RunRequest,
    session: SessionUse,
) -> Result<SessionUse, String> {
    slate_core::agents::t3_model_check(&req.settings, req.model.as_deref())
        .map_err(|e| e.to_string())?;
    let mut session = session;
    if let SessionUse::Resume(id) = &session {
        let alive = runner
            .output(&t3_show(&req.settings, id, &req.path))
            .is_ok_and(|(code, _)| code == 0);
        if !alive {
            session = SessionUse::New(slate_core::agents::new_session_id());
        }
    }
    if let SessionUse::Resume(id) = &session
        && let Some(configure) = t3_configure(&req.settings, id, req.model.as_deref(), &req.path)
    {
        match runner.output(&configure) {
            Ok((0, _)) => {}
            Ok((_, out)) => {
                return Err(format!(
                    "T3 Code didn't switch the thread's model: {}",
                    out.trim()
                ));
            }
            Err(e) => return Err(format!("T3 Code didn't switch the thread's model: {e}")),
        }
    }
    if let (SessionUse::New(_), Some(dir)) = (&session, &req.worktree) {
        let add = t3_project_add(&req.settings, dir, req.title.as_deref(), &req.path);
        let out = match runner.output(&add) {
            Ok((_, out)) => out,
            Err(e) => e,
        };
        if !project_there(&out) {
            let why = out.lines().next().unwrap_or("").trim();
            return Err(format!(
                "T3 Code couldn't add the worktree {} as a project: {why}",
                dir.display()
            ));
        }
    }
    Ok(session)
}

/// The panel's line when T3 Code is asking the user something (an
/// approval, a question): it is answered in T3 Code.
pub(super) const T3_WAITING: &str = "T3 Code is waiting on you: answer it in T3 Code";

/// What Stop says about a t3 run: the thread goes on in T3 Code (its
/// CLI has no way to stop one), where it is stopped.
pub(super) const T3_STOPPED: &str =
    "Stopped following: the turn keeps running in T3 Code, stop it there";

/// What the panel's line with a live run's thread link starts with.
pub(super) const T3_THREAD: &str = "Open in T3 Code:";

/// What the panel adds under a t3 line: how to fix a project with no
/// default model (a new thread with no provider and model).
pub(super) fn t3_hint(line: &str) -> Option<&'static str> {
    line.contains("has no default model").then_some(
        "Set T3 Code's provider and model in Settings → Agents (or give the project a default model in T3 Code)",
    )
}
