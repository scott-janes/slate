//! "Copy for Claude": the sw skill command that carries a Page on to its
//! next step in Claude Code, `/sw:<command> "<the Page's absolute path>"`.
//! The command comes from the Page's frontmatter `type:` (and a plan's
//! state); Pages in the Inbox that aren't one of those are triaged. The sw
//! skills read Pages by path, not `slate://` links, so the path is the
//! Page's file.

use std::fmt;
use std::path::PathBuf;

use crate::format::Document;
use crate::pages::PageError;
use crate::spaces::Space;

/// The sw skill a Page goes to next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwCommand {
    Grill,
    Spec,
    Build,
    Tickets,
    Pickup,
    Triage,
}

impl SwCommand {
    pub fn name(self) -> &'static str {
        match self {
            Self::Grill => "grill",
            Self::Spec => "spec",
            Self::Build => "build",
            Self::Tickets => "tickets",
            Self::Pickup => "pickup",
            Self::Triage => "triage",
        }
    }
}

/// What Copy for Claude copies: `/sw:<command> "<file>"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForClaude {
    pub command: SwCommand,
    /// The Page's file, absolute.
    pub file: PathBuf,
}

impl fmt::Display for ForClaude {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "/sw:{} \"{}\"", self.command.name(), self.file.display())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ForClaudeError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error(
        "Copy for Claude has no `/sw:` command for `{page}` ({what}); it knows draft and \
         grilled plans, grill rounds, specs, tickets, handoffs and Inbox Pages"
    )]
    NoCommand { page: String, what: String },
}

impl Space {
    /// The `/sw:` command for the Page at `address`:
    ///
    /// | Page | command |
    /// |---|---|
    /// | `type: plan`, `state: draft` | `grill` |
    /// | `type: plan`, `state: grilled` | `spec`; `build` when `plan.md` has a `## Ticket` section and the plan has no spec (the build skill's fast path) |
    /// | `type: grill-round` | `grill` |
    /// | `type: spec` | `tickets` |
    /// | `type: ticket` | `build` |
    /// | `type: handoff` | `pickup` |
    /// | any other Page in the Inbox (`inbox/` or `Inbox/`) | `triage` |
    pub fn for_claude(&self, address: &str) -> Result<ForClaude, ForClaudeError> {
        let page = self.read(address)?;
        let path = page.path().to_string();
        let doc = page.document();
        let kind = doc.value("type");
        let state = doc.value("state").or_else(|| doc.value("status"));
        let command = match (kind, state) {
            (Some("plan"), Some("draft")) => Some(SwCommand::Grill),
            (Some("plan"), Some("grilled")) => {
                Some(if has_ticket_section(doc) && !self.plan_has_spec(&path) {
                    SwCommand::Build
                } else {
                    SwCommand::Spec
                })
            }
            (Some("grill-round"), _) => Some(SwCommand::Grill),
            (Some("spec"), _) => Some(SwCommand::Tickets),
            (Some("ticket"), _) => Some(SwCommand::Build),
            (Some("handoff"), _) => Some(SwCommand::Pickup),
            _ if in_inbox(&path) => Some(SwCommand::Triage),
            _ => None,
        };
        let command = command.ok_or_else(|| ForClaudeError::NoCommand {
            what: match (kind, state) {
                (None, _) => "no `type:`".to_string(),
                (Some("plan"), Some(state)) => format!("a plan with state `{state}`"),
                (Some("plan"), None) => "a plan with no state".to_string(),
                (Some(kind), _) => format!("`type: {kind}`"),
            },
            page: path.clone(),
        })?;
        Ok(ForClaude {
            command,
            file: self.path().join(&path),
        })
    }

    /// Whether the plan folder holding `plan` (its `plan.md`) has a spec:
    /// a Page with `type: spec`, or in a `spec/` folder.
    fn plan_has_spec(&self, plan: &str) -> bool {
        let folder = plan.rsplit_once('/').map_or("", |(folder, _)| folder);
        let Ok(paths) = self.page_paths(folder) else {
            return false;
        };
        paths.iter().any(|path| {
            let inside = path
                .strip_prefix(folder)
                .unwrap_or(path)
                .trim_start_matches('/');
            let text = std::fs::read_to_string(self.path().join(path)).unwrap_or_default();
            let doc = Document::parse(text);
            match doc.value("type") {
                Some(kind) => kind == "spec",
                None => inside.starts_with("spec/"),
            }
        })
    }
}

fn has_ticket_section(doc: &Document) -> bool {
    doc.as_str()
        .lines()
        .any(|line| line.trim_end() == "## Ticket")
}

/// A Page in the Space's Inbox folder (`inbox/` or `Inbox/`).
fn in_inbox(path: &str) -> bool {
    matches!(path.split_once('/'), Some(("inbox" | "Inbox", _)))
}
