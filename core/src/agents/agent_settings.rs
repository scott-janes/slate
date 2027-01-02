//! `[agents]` in config.toml: the settings half of `crate::agents` —
//! each agent's command templates, default model, the per-step overrides,
//! and how often a live t3 run polls. Split out of `agents.rs` for size.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{AgentKind, OpensIn, RunMode, Terminal};
use crate::platform::Os;

/// One agent's command templates: words split on spaces, with
/// [`PROMPT`](crate::agents::PROMPT) where the prompt goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentCommands {
    pub headless: String,
    pub interactive: String,
}

/// One sw step's agent and model (`[agents] steps`, keyed by
/// [`SwCommand::name`](crate::claude::SwCommand::name)): Settings → Agents' per-step row. A step with no
/// row runs [`AgentsSettings::default`]'s agent. `tour`
/// ([`TOUR_STEP`](super::TOUR_STEP)) is no sw step: see
/// [`AgentsSettings::tour_writer`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StepChoice {
    pub agent: AgentKind,
    /// The model for this step; empty: the agent's default model
    /// ([`AgentsSettings::model_for`]). T3 Code's names its provider too,
    /// `codex: gpt-5.2`; one without runs on `t3_provider`.
    pub model: String,
}

/// How a T3 Code run's output reaches the Agent panel (`[agents]
/// t3_output`): polled while it runs, or the reply when it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum T3Output {
    #[default]
    Live,
    Final,
}

/// `[agents]` in config.toml.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentsSettings {
    /// The agent `SPC a a` (and ⌘↵) runs.
    pub default: AgentKind,
    /// What this computer is called on the tickets it builds
    /// (`crate::claim`); empty: the system's name for it.
    pub computer: String,
    /// A live session's process ends after this many idle minutes.
    pub idle_minutes: u32,
    /// Where terminal runs open; unset: WezTerm when installed, else
    /// Terminal ([`AgentsSettings::terminal_for`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal: Option<Terminal>,
    /// Where Claude Code's and OpenCode's interactive runs open: a terminal,
    /// or their own app (T3 Code's are always in T3 Code).
    pub claude_opens: OpensIn,
    pub opencode_opens: OpensIn,
    /// The sw plugin's `skills/` folder, for agents that can't run `/sw:`
    /// commands (OpenCode, T3 Code): their prompt names the skill's
    /// `SKILL.md`.
    pub sw_skills: String,
    /// What a plan's Run does by default (`crate::ticket_runs`).
    pub run_mode: RunModeDefault,
    /// A parallel run's most tickets building at once (that plan's).
    pub max_at_once: u32,
    /// A plan Done more than this many days has its sessions cleaned up
    /// (`crate::cleanup`); 0 never.
    pub cleanup_days: u32,
    /// The session an in-order (continuous) run uses by default: a new one
    /// per ticket, or the plan's (a parallel run's is always per ticket).
    pub in_order_session: crate::ticket_runs::SessionChoice,
    pub claude: AgentCommands,
    pub opencode: AgentCommands,
    /// T3 Code's templates: its CLI drives threads on a running `t3`
    /// server, with no interactive REPL (its runs stay headless).
    pub t3: AgentCommands,
    /// The model each agent runs with when a step doesn't pick one;
    /// empty: the agent's own default.
    pub claude_model: String,
    pub opencode_model: String,
    /// T3 Code's provider instance id (`claudeAgent`, `codex`, …) from
    /// its `settings.json`: t3 takes `--model` only with `--provider`,
    /// so an empty one means the project's default model runs.
    pub t3_provider: String,
    pub t3_model: String,
    /// Per sw-step agent and model overrides, keyed by [`SwCommand::name`](crate::claude::SwCommand::name)
    /// (`grill`, `spec`, …).
    pub steps: BTreeMap<String, StepChoice>,
    /// How a t3 run's output reaches the Agent panel
    /// ([`AgentsSettings::t3_poll_secs`] polls only in [`T3Output::Live`]).
    pub t3_output: T3Output,
    /// How often a live t3 run polls `t3 thread show` (seconds; 1 by
    /// default — each poll is a CLI run of its own, about 0.8s).
    pub t3_poll_secs: u32,
}

/// Settings → Agents' Run mode: `auto` runs a plan's ready tickets in
/// parallel when there are two or more; `one` builds one ticket, as before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunModeDefault {
    #[default]
    Auto,
    One,
}

impl Default for AgentsSettings {
    fn default() -> Self {
        Self {
            default: AgentKind::Claude,
            computer: String::new(),
            idle_minutes: 30,
            terminal: None,
            claude_opens: OpensIn::Terminal,
            opencode_opens: OpensIn::Terminal,
            sw_skills: String::new(),
            run_mode: RunModeDefault::Auto,
            max_at_once: 3,
            cleanup_days: 7,
            in_order_session: crate::ticket_runs::SessionChoice::NewPerTicket,
            claude: AgentCommands {
                headless: "claude -p <prompt>".to_string(),
                interactive: "claude <prompt>".to_string(),
            },
            opencode: AgentCommands {
                headless: "opencode run <prompt>".to_string(),
                interactive: "opencode --prompt <prompt>".to_string(),
            },
            t3: AgentCommands {
                headless: "t3 thread start . <prompt> --json".to_string(),
                interactive: "t3 thread start . <prompt> --json".to_string(),
            },
            claude_model: String::new(),
            opencode_model: String::new(),
            t3_provider: String::new(),
            t3_model: String::new(),
            steps: BTreeMap::new(),
            t3_output: T3Output::Live,
            t3_poll_secs: 1,
        }
    }
}

impl AgentsSettings {
    /// Whether Settings shows `agent`'s settings: Claude Code always;
    /// OpenCode and T3 Code once their CLI is `found`, or while one of
    /// their settings is set (the default agent, its commands; OpenCode's
    /// sw skills folder, T3's provider, model, output mode and poll
    /// interval).
    pub fn shows(&self, agent: AgentKind, found: bool) -> bool {
        let plain = Self::default();
        match agent {
            AgentKind::Claude => true,
            AgentKind::OpenCode => {
                found
                    || self.default == AgentKind::OpenCode
                    || self.sw_skills != plain.sw_skills
                    || self.opencode != plain.opencode
                    || self.opencode_opens != plain.opencode_opens
            }
            AgentKind::T3 => {
                found
                    || self.default == AgentKind::T3
                    || self.t3 != plain.t3
                    || self.t3_provider != plain.t3_provider
                    || self.t3_model != plain.t3_model
                    || self.t3_output != plain.t3_output
                    || self.t3_poll_secs != plain.t3_poll_secs
            }
        }
    }

    /// The terminal runs open in: the one chosen, else WezTerm when it is
    /// installed, else the system's own. One `os` doesn't have (the config
    /// came from another machine) counts as not chosen.
    pub fn terminal_for(&self, os: Os, wezterm_installed: bool) -> Terminal {
        self.terminal
            .filter(|t| Terminal::on(os).contains(t))
            .unwrap_or(if wezterm_installed {
                Terminal::WezTerm
            } else {
                Terminal::Terminal
            })
    }

    /// Where `agent`'s interactive runs and sessions open.
    pub fn opens(&self, agent: AgentKind) -> OpensIn {
        match agent {
            AgentKind::Claude => self.claude_opens,
            AgentKind::OpenCode => self.opencode_opens,
            AgentKind::T3 => OpensIn::App,
        }
    }

    /// `mode`, in the agent's app when an interactive run opens there.
    pub fn run_mode_of(&self, agent: AgentKind, mode: RunMode) -> RunMode {
        match (mode, self.opens(agent)) {
            (RunMode::Terminal, OpensIn::App) => RunMode::App,
            _ => mode,
        }
    }

    pub fn commands(&self, agent: AgentKind) -> &AgentCommands {
        match agent {
            AgentKind::Claude => &self.claude,
            AgentKind::OpenCode => &self.opencode,
            AgentKind::T3 => &self.t3,
        }
    }

    /// The step's override (`grill`, `build`, …), when Settings sets one.
    pub fn step_choice(&self, step: &str) -> Option<&StepChoice> {
        self.steps.get(step)
    }

    /// The agent a sw step runs with: its override, else the default
    /// agent.
    pub fn agent_for_step(&self, step: &str) -> AgentKind {
        self.steps
            .get(step)
            .map(|choice| choice.agent)
            .unwrap_or(self.default)
    }

    /// The model a sw step runs with: the step's own when it names one,
    /// else the chosen agent's default model ([`Self::model_for`]); None:
    /// the agent's or project's default runs.
    pub fn model_for_step(&self, step: &str) -> Option<&str> {
        if let Some(choice) = self.steps.get(step)
            && !choice.model.trim().is_empty()
        {
            return Some(choice.model.trim());
        }
        self.model_for(self.agent_for_step(step))
    }

    /// The agent's default model, trimmed; None when its setting is
    /// empty (the agent's own default runs).
    pub fn model_for(&self, agent: AgentKind) -> Option<&str> {
        let model = match agent {
            AgentKind::Claude => &self.claude_model,
            AgentKind::OpenCode => &self.opencode_model,
            AgentKind::T3 => &self.t3_model,
        };
        (!model.trim().is_empty()).then(|| model.trim())
    }
}
