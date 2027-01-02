//! The arguments and results of the tools that make Pages from what they
//! say: `create_tickets` and `create_grill_round`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use slate_core::plans::{MadeTickets, NewQuestion, NewRound, NewTicket};

// Unknown fields are refused, so a misspelt one isn't lost.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateTicketsArgs {
    /// The plan: its folder's name (`2026-01-14-auth`), path, UID or link.
    pub plan: String,
    /// In build order, each after its blockers.
    pub tickets: Vec<TicketArg>,
    /// The spec's id. Only needed when the plan has several.
    pub spec: Option<String>,
    /// Space name; leave out for the default.
    pub space: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketArg {
    /// Without the `TICK-NNN`.
    pub title: String,
    /// A word or two for the file and branch name, e.g. `login-form`; else the title.
    pub topic: Option<String>,
    /// What to build: the end-to-end behaviour, as markdown.
    pub what: String,
    /// Acceptance criteria, one each, without checkboxes.
    pub criteria: Vec<String>,
    /// Tickets to finish first: a position in this call (1 is the first) or an existing id (`TICK-004`).
    #[serde(default)]
    pub blocked_by: Vec<Blocker>,
    /// `feat` (default), `fix` or `chore`: starts the branch name.
    #[serde(rename = "type")]
    pub branch_type: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Blocker {
    Position(u32),
    Id(String),
}

impl From<TicketArg> for NewTicket {
    fn from(t: TicketArg) -> Self {
        Self {
            title: t.title,
            topic: t.topic,
            what: t.what,
            criteria: t.criteria,
            blocked_by: t
                .blocked_by
                .into_iter()
                .map(|b| match b {
                    Blocker::Position(n) => n.to_string(),
                    Blocker::Id(id) => id,
                })
                .collect(),
            branch_type: t.branch_type,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateTicketsResult {
    pub tickets: Vec<MadeTicketInfo>,
    /// The Page whose `## Tickets` lists them.
    pub listed_on: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct MadeTicketInfo {
    pub id: String,
    pub path: String,
    pub branch: String,
}

impl From<MadeTickets> for CreateTicketsResult {
    fn from(made: MadeTickets) -> Self {
        Self {
            tickets: made
                .tickets
                .into_iter()
                .map(|t| MadeTicketInfo {
                    id: t.id,
                    path: t.path,
                    branch: t.branch,
                })
                .collect(),
            listed_on: made.listed_on,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateGrillRoundArgs {
    /// The plan (its folder's name, path, UID or link), or the Page the questions are about.
    pub about: String,
    pub questions: Vec<QuestionArg>,
    /// The sw skill asking (`triage`, `spec`, `tickets`, …), which the answers go back to. Leave out only when grilling a plan.
    pub skill: Option<String>,
    /// For the heading; else the plan's or Page's title.
    pub title: Option<String>,
    /// Markdown shown above the questions, without checkboxes.
    pub intro: Option<String>,
    /// Space name; leave out for the default.
    pub space: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuestionArg {
    /// One line, without the `Q1`.
    pub question: String,
    /// Your recommended answer, which the user can accept with one key. One line.
    pub suggestion: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
    /// Why it matters, in one line.
    pub why: Option<String>,
}

impl From<CreateGrillRoundArgs> for NewRound {
    fn from(args: CreateGrillRoundArgs) -> Self {
        Self {
            about: args.about,
            skill: args.skill,
            title: args.title,
            intro: args.intro,
            questions: args
                .questions
                .into_iter()
                .map(|q| NewQuestion {
                    question: q.question,
                    suggestion: q.suggestion,
                    options: q.options,
                    why: q.why,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateGrillRoundResult {
    /// Pass to `wait_for_answers`.
    pub path: String,
    pub round: u32,
}
