//! The sw skill command that carries a Page on to its next step: what a run
//! starts on this computer, `/sw:<command> "<the Page's absolute path>"`.
//! The command comes from the Page's frontmatter `type:` (and a plan's
//! state); Pages in the Inbox that aren't one of those are triaged. Copy
//! for agent gives the same step with the Page's `slate://` link instead
//! (`crate::agents::prompt_with`), which the sw skills resolve through
//! `slate mcp`: a path means nothing on another computer, and a Page moves.

use std::fmt;
use std::path::PathBuf;

use crate::format::Document;
use crate::page_cards::Column;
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
    pub const ALL: [Self; 6] = [
        Self::Grill,
        Self::Spec,
        Self::Build,
        Self::Tickets,
        Self::Pickup,
        Self::Triage,
    ];

    /// The command named `name` (`triage`), as a grill round's `skill:` says it.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name.trim())
    }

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

    /// The step in words, as the run buttons, the Board card's run icon
    /// and the palette say it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Grill => "Grill",
            Self::Spec => "Write spec",
            Self::Build => "Build",
            Self::Tickets => "Make tickets",
            Self::Pickup => "Pick up",
            Self::Triage => "Triage",
        }
    }
}

/// A Page's next step as a run starts it: `/sw:<command> "<file>"`, and after
/// Request changes `/sw:build "<file>" review "<its code review's Page>"`; a
/// build asked to tell of its change has the word for that last ([`AskTour`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForClaude {
    pub command: SwCommand,
    /// The Page's file, absolute.
    pub file: PathBuf,
    /// A code review's own Page, absolute: build acts on its comments.
    pub review: Option<PathBuf>,
    /// What the build tells of its change (`Space::with_tour`).
    pub tour: AskTour,
}

/// What a build writes about its change on the code review's Page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AskTour {
    #[default]
    Nothing,
    /// The tour itself.
    Tour,
    /// Only notes, for the model that writes the tour (`[agents] steps`, `tour`).
    Notes,
}

impl fmt::Display for ForClaude {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "/sw:{} {}",
            self.command.name(),
            self.arguments(&self.file.display().to_string())
        )
    }
}

impl ForClaude {
    /// `command` on the Page at `file`, and nothing more.
    pub fn new(command: SwCommand, file: PathBuf) -> Self {
        Self {
            command,
            file,
            review: None,
            tour: AskTour::Nothing,
        }
    }

    /// The skill's arguments, each in quotes, with the Page named as `page`
    /// (its file, or its link).
    pub fn arguments(&self, page: &str) -> String {
        let review = match &self.review {
            Some(review) => format!(" review \"{}\"", review.display()),
            None => String::new(),
        };
        let tour = match self.tour {
            AskTour::Nothing => "",
            AskTour::Tour => " tour",
            AskTour::Notes => " tour-notes",
        };
        format!("\"{page}\"{review}{tour}")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ForClaudeError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error(
        "Copy for agent has no `/sw:` command for `{page}` ({what}); it knows draft, grilled \
         and ready plans, grill rounds, specs, tickets, handoffs and Inbox Pages"
    )]
    NoCommand { page: String, what: String },
    #[error("`{page}` is a {state} plan: nothing is left for an agent to do with it")]
    Finished { page: String, state: String },
    #[error("`{page}` already has tickets: Build its plan, `{plan}`")]
    Ticketed { page: String, plan: String },
    #[error("`{page}` isn't in a plan and says no `page:`: Send answers has nothing to continue")]
    NothingToContinue { page: String },
    #[error(
        "`{page}` waits for a review: a change to it (or, for a plan, to one of its tickets or specs) nobody reviewed yet; accept it in REVIEW first"
    )]
    ReviewFirst { page: String },
}

impl Space {
    /// [`Space::for_claude`], refusing a Page the review gate holds (one in
    /// `gated`, from [`Space::review_gate`]) with `ReviewFirst`.
    pub fn for_claude_gated(
        &self,
        address: &str,
        gated: &std::collections::BTreeSet<String>,
    ) -> Result<ForClaude, ForClaudeError> {
        let path = self.read(address)?.path().to_string();
        if gated.contains(&path) {
            return Err(ForClaudeError::ReviewFirst { page: path });
        }
        self.for_claude(address)
    }

    /// The `/sw:` command for the Page at `address`.
    /// A plan goes by its `status:` and `stage:` (an old `state:` read
    /// through the table in `status.rs`):
    ///
    /// | Page | command |
    /// |---|---|
    /// | `type: plan`, `status: done` or `stage: moved` | none: an error saying nothing is left to do |
    /// | `type: plan`, `stage: draft`, `grilling` or `proposed` | `grill` |
    /// | `type: plan`, `stage: inbox` or `needs-triage`, in any folder | `triage` |
    /// | `type: plan`, `stage: grilled`, the plan folder has tickets | `build` (the run picks the next ticket), whatever `size:` says |
    /// | `type: plan`, `stage: grilled`, a spec and no tickets | `tickets` |
    /// | `type: plan`, `stage: grilled`, `size: small` | `build`, straight from `## Decisions` (the grill sets `size:`) |
    /// | `type: plan`, `stage: grilled`, `size: large` | `spec` |
    /// | `type: plan`, `stage: grilled`, no `size:` | `spec`; `build` when `plan.md` has a `## Ticket` section (the build skill's fast path) |
    /// | `type: plan`, `stage: specced`, the plan folder has tickets | `build` |
    /// | `type: plan`, `stage: specced`, no tickets | `tickets` |
    /// | `type: grill-round` | `grill` |
    /// | `type: spec`, its plan folder has tickets | none: an error saying to Build its plan |
    /// | `type: spec` | `tickets` |
    /// | `type: ticket` | `build` |
    /// | `type: handoff` | `pickup` |
    /// | any other Page in the Inbox (`inbox/` or `Inbox/`) | `triage` |
    pub fn for_claude(&self, address: &str) -> Result<ForClaude, ForClaudeError> {
        let page = self.read(address)?;
        let path = page.path().to_string();
        let doc = page.document();
        let kind = doc.value("type");
        let read = crate::status::read(&path, doc);
        let finished = match (kind, read.column, read.stage.as_deref()) {
            (Some("plan"), _, Some("moved")) => Some("moved"),
            (Some("plan"), Column::Done, _) => Some("done"),
            _ => None,
        };
        if let Some(state) = finished {
            return Err(ForClaudeError::Finished {
                page: path,
                state: state.to_string(),
            });
        }
        let stage = read.stage.as_deref();
        let command = match (kind, stage) {
            (Some("plan"), Some("draft" | "grilling" | "proposed")) => Some(SwCommand::Grill),
            // Still waiting on triage, wherever the plan was moved to.
            (Some("plan"), Some("inbox" | "needs-triage")) => Some(SwCommand::Triage),
            // The folder outranks the stage: a stage left at `grilled` after
            // the spec and tickets were written never sends it back to Write spec.
            (Some("plan"), Some("grilled")) if self.plan_has(&path, "ticket") => {
                Some(SwCommand::Build)
            }
            (Some("plan"), Some("grilled")) if self.plan_has(&path, "spec") => {
                Some(SwCommand::Tickets)
            }
            (Some("plan"), Some("grilled")) => Some(match doc.value("size") {
                Some("small") => SwCommand::Build,
                Some("large") => SwCommand::Spec,
                _ if has_ticket_section(doc) => SwCommand::Build,
                _ => SwCommand::Spec,
            }),
            (Some("plan"), Some("specced")) if self.plan_has(&path, "ticket") => {
                Some(SwCommand::Build)
            }
            (Some("plan"), Some("specced")) => Some(SwCommand::Tickets),
            (Some("grill-round"), _) => Some(SwCommand::Grill),
            (Some("spec"), _) => match self.plan_md_of(&path) {
                Some(plan) if self.plan_has(&plan, "ticket") => {
                    return Err(ForClaudeError::Ticketed { page: path, plan });
                }
                _ => Some(SwCommand::Tickets),
            },
            (Some("ticket"), _) => Some(SwCommand::Build),
            (Some("handoff"), _) => Some(SwCommand::Pickup),
            _ if in_inbox(&path) => Some(SwCommand::Triage),
            _ => None,
        };
        let command = command.ok_or_else(|| ForClaudeError::NoCommand {
            what: match (kind, stage) {
                (None, _) => "no `type:`".to_string(),
                (Some("plan"), Some(stage)) => format!("a plan with stage `{stage}`"),
                (Some("plan"), None) => "a plan with no stage".to_string(),
                (Some(kind), _) => format!("`type: {kind}`"),
            },
            page: path.clone(),
        })?;
        Ok(ForClaude {
            command,
            file: self.path().join(&path),
            review: None,
            tour: AskTour::Nothing,
        })
    }

    /// The `plan.md` of the plan folder holding the Page at `path`: the
    /// nearest folder above it with one.
    pub fn plan_md_of(&self, path: &str) -> Option<String> {
        let mut folder = path;
        while let Some((up, _)) = folder.rsplit_once('/') {
            folder = up;
            let plan = format!("{folder}/plan.md");
            if self.path().join(&plan).is_file() {
                return Some(plan);
            }
        }
        self.path()
            .join("plan.md")
            .is_file()
            .then(|| "plan.md".to_string())
    }

    /// Whether the plan folder holding `plan` (its `plan.md`) has a Page of
    /// `kind` (`spec` or `ticket`): one with that `type:`, or without a
    /// `type:` in the kind's folder (`spec/`, `tickets/`).
    fn plan_has(&self, plan: &str, kind: &str) -> bool {
        let kind_folder = match kind {
            "ticket" => "tickets/",
            _ => "spec/",
        };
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
                Some(t) => t == kind,
                None => inside.starts_with(kind_folder),
            }
        })
    }
}

impl Space {
    /// What "Send answers" on the grill round at `path` runs, and the Page
    /// the run is for (its session's and live process's): the round's
    /// `skill:` (else `grill`) on its `page:` (`docs/space-format/grill-rounds.md`,
    /// "Grill rounds"); a round without `page:`, the grill on its plan.
    pub fn answers_step(&self, path: &str) -> Result<(ForClaude, String), ForClaudeError> {
        let round = self.read(path)?;
        let doc = round.document();
        let command = doc
            .value("skill")
            .and_then(SwCommand::parse)
            .unwrap_or(SwCommand::Grill);
        let (file, page) = match doc.value("page") {
            Some(page) => {
                let page = self.read(page)?.path().to_string();
                (page.clone(), page)
            }
            None => {
                let plan = self.plan_of(round.path()).ok_or_else(|| {
                    ForClaudeError::NothingToContinue {
                        page: round.path().to_string(),
                    }
                })?;
                (plan, round.path().to_string())
            }
        };
        Ok((
            ForClaude {
                command,
                file: self.path().join(file),
                review: None,
                tour: AskTour::Nothing,
            },
            page,
        ))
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
