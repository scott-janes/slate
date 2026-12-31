//! Runs that open in the agent's own app (Settings → Agents).

use super::agents::{agent_env, put_plan};
use super::*;

/// A run that opens in the agent's app has no session (the app makes one),
/// and the plan's own stays what it was.
#[test]
fn a_run_opens_in_the_agents_app_when_settings_say_so() {
    let root = tempfile::TempDir::new().unwrap();
    let config = config_with_space(root.path());
    let env = agent_env(root.path());
    put_plan(root.path());
    let mut settings = config.load_settings().unwrap();
    settings.agents.claude_opens = slate_core::agents::OpensIn::App;
    config.save_settings(&settings).unwrap();
    let prepare = |page: &str, mode| {
        notes(&config)
            .prepare_run(page, None, mode, RunFor::NextStep, &env)
            .unwrap()
    };

    let build = prepare("plans/v1/tickets/TICK-021.md", None);
    assert_eq!(build.mode, RunMode::App);
    assert_eq!(build.session, None);
    assert!(build.prompt.starts_with("/sw:build "), "{}", build.prompt);

    let grill = prepare("plans/v1/plan.md", None);
    assert_eq!(grill.mode, RunMode::Headless, "the panel's stay there");
    assert!(
        matches!(grill.session, Some(SessionUse::New(_))),
        "the build stored none"
    );
    assert_eq!(
        prepare("plans/v1/plan.md", Some(RunMode::Terminal)).mode,
        RunMode::App
    );
}
