//! A plan's pipeline (its Pages in seven stages, idea to done, each with its
//! state), its stack (its tickets in `blocked_by` order) and the Jira badge
//! of a plan with a `ticket:`. See "Pipeline, stack and repo status" in
//! `docs/space-format/pipeline.md`.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::board::heading;
use crate::claim::Claim;
use crate::format::Document;
use crate::grill;
use crate::page_cards::{Column, tasks};
use crate::pages::PageError;
use crate::spaces::Space;
use crate::waves::{Wave, WaveIssue, WaveTicket, waves};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StageId {
    Idea,
    Grill,
    Spec,
    Tickets,
    Build,
    Check,
    Done,
}

impl StageId {
    pub const ALL: [StageId; 7] = [
        Self::Idea,
        Self::Grill,
        Self::Spec,
        Self::Tickets,
        Self::Build,
        Self::Check,
        Self::Done,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Idea => "Idea",
            Self::Grill => "Grill",
            Self::Spec => "Spec",
            Self::Tickets => "Tickets",
            Self::Build => "Build",
            Self::Check => "Check",
            Self::Done => "Done",
        }
    }
}

/// Where a stage is (see the format doc for each stage's rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StageState {
    /// Work is in it now.
    Active,
    /// It is finished.
    Done,
    /// It holds nothing, but a later stage does.
    Skipped,
    /// It holds nothing and nothing after it does yet.
    Waiting,
}

/// One Page in a stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StageItem {
    pub path: String,
    pub title: String,
    /// A ticket's id, else the file name without `.md` (the plan: its title).
    pub label: String,
    /// Its stage, else its `status:` (a grill round's status), as written
    /// (`status::label`).
    pub state: Option<String>,
    /// A grill round's open questions, a review's open fixes.
    pub open: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stage {
    pub id: StageId,
    pub label: &'static str,
    pub state: StageState,
    pub items: Vec<StageItem>,
}

/// A plan's Jira issue, from its frontmatter and `## Ticket` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Jira {
    pub key: String,
    /// `ticket_type:` (Story, Bug, …).
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub url: Option<String>,
}

/// A plan's tickets counted as its card counts them (the Board rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TicketCount {
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pipeline {
    /// The plan's `plan.md`.
    pub plan: String,
    pub title: String,
    pub state: Option<String>,
    pub jira: Option<Jira>,
    pub stages: Vec<Stage>,
    /// Its tickets, done of all; None without any.
    pub tickets: Option<TicketCount>,
}

/// One ticket in a plan's stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StackTicket {
    pub path: String,
    pub id: String,
    pub title: String,
    pub state: Option<String>,
    /// Its Board column, from its `status:` (or an old `state:`): its dot's colour.
    pub column: Column,
    /// The computer that builds it, while it is Doing (`crate::claim`).
    pub building: Option<String>,
    /// Frontmatter `branch:`.
    pub branch: Option<String>,
    /// The ids in its `blocked_by` that are tickets of the plan.
    pub blocked_by: Vec<String>,
    /// The ids in its `blocked_by` no ticket of the plan has.
    pub missing: Vec<String>,
    /// 0 with no blockers, else one more than its deepest blocker.
    pub depth: usize,
    /// Its wave (1 first) while open; none when done or when it can't have one.
    pub wave: Option<u32>,
    /// Why an open ticket has no wave.
    pub wave_issue: Option<WaveIssue>,
}

#[derive(Debug, thiserror::Error)]
pub enum PipelineError {
    #[error("`{page}` isn't in a plan (a folder holding a plan.md)")]
    NoPlan { page: String },
    #[error(transparent)]
    Page(#[from] PageError),
}

/// A Jira badge for a plan: `ticket:` is the key, `ticket_type:` the type,
/// and the link the first one in `## Ticket` whose text is the key, else
/// its first `http(s)` link. `None` without `ticket:`.
pub fn jira_of(doc: &Document) -> Option<Jira> {
    let key = doc.value("ticket")?.to_string();
    let section = ticket_section(doc.as_str());
    let url = keyed_link(&section, &key).or_else(|| first_url(&section));
    Some(Jira {
        kind: doc.value("ticket_type").map(str::to_string),
        url,
        key,
    })
}

/// The lines of the `## Ticket` section, outside code fences.
fn ticket_section(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && line.starts_with("## ") {
            inside = line.trim_end() == "## Ticket";
            continue;
        }
        if !fenced && line.starts_with("# ") {
            inside = false;
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The target of the first `[key](url)` link.
fn keyed_link(text: &str, key: &str) -> Option<String> {
    let start = format!("[{key}](");
    let at = text.find(&start)? + start.len();
    let rest = &text[at..];
    let url = rest[..rest.find(')')?].trim();
    is_web(url).then(|| url.to_string())
}

/// The first `http://` or `https://` address, up to a space or a closing
/// `)`, `>` or `]`.
fn first_url(text: &str) -> Option<String> {
    let at = text
        .match_indices("http")
        .map(|(i, _)| i)
        .find(|&i| is_web(&text[i..]))?;
    let url: String = text[at..]
        .chars()
        .take_while(|c| !c.is_whitespace() && !matches!(c, ')' | '>' | ']' | '"'))
        .collect();
    Some(url)
}

fn is_web(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

/// `[TICK-001, TICK-002]` (or a single id) as ids.
pub(crate) fn id_list(value: &str) -> Vec<String> {
    value
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|s| s.trim().trim_matches(['"', '\'']).trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// What a Page of a plan is.
enum Part {
    Round { status: String, open: usize },
    Ticket { id: String },
    Spec,
    Review { open: usize },
}

struct PlanPage {
    path: String,
    title: String,
    stem: String,
    doc: Document,
    part: Part,
}

/// A Page's file name without `.md`.
fn stem_of(path: &str) -> String {
    path.rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".md")
        .to_string()
}

/// The word shown for a Page: its stage, else its status.
fn state_of(path: &str, doc: &Document) -> Option<String> {
    crate::status::label(path, doc)
}

impl Space {
    /// The plan holding the Page at `path` (its `plan.md`), and that plan's
    /// rounds, tickets, specs and reviews in path order.
    fn plan_parts(&self, path: &str) -> Result<(String, Document, Vec<PlanPage>), PipelineError> {
        let plan = self.plan_of(path).ok_or_else(|| PipelineError::NoPlan {
            page: path.to_string(),
        })?;
        let plan_doc = self.read(&plan)?.document().clone();
        let folder = plan.strip_suffix("plan.md").unwrap_or("");
        let mut paths = self
            .page_paths(folder.trim_end_matches('/'))
            .map_err(|source| PageError::Read {
                space: self.name().to_string(),
                page: folder.to_string(),
                source,
            })?;
        paths.sort();
        let mut parts = Vec::new();
        for p in paths {
            if p == plan || self.plan_of(&p).as_deref() != Some(plan.as_str()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(self.path().join(&p)) else {
                continue;
            };
            let doc = Document::parse(text);
            let inside = &p[folder.len()..];
            let in_folder = |name: &str| inside.starts_with(&format!("{name}/"));
            let stem = stem_of(&p);
            let kind = doc.value("type");
            let part = if let Some(round) = grill::round_of(&doc) {
                Part::Round {
                    open: round.open(),
                    status: round.status,
                }
            } else if kind == Some("spec") || (kind.is_none() && in_folder("spec")) {
                Part::Spec
            } else if kind == Some("review") || (kind.is_none() && in_folder("reviews")) {
                Part::Review {
                    open: tasks(&doc).open,
                }
            } else {
                continue;
            };
            parts.push(PlanPage {
                title: heading(&doc).unwrap_or_else(|| stem.clone()),
                path: p,
                stem,
                doc,
                part,
            });
        }
        // The plan's tickets as its card counts them: in its `tickets/`, or
        // tied in by `plan:` from anywhere (the Board rule).
        for card in self.linked_cards()? {
            if card.kind.as_deref() != Some("ticket") || card.plan.as_deref() != Some(&plan) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(self.path().join(&card.path)) else {
                continue;
            };
            let stem = stem_of(&card.path);
            parts.push(PlanPage {
                title: card.title.clone(),
                part: Part::Ticket {
                    id: card.ticket_id.clone().unwrap_or_else(|| stem.clone()),
                },
                path: card.path,
                stem,
                doc: Document::parse(text),
            });
        }
        parts.sort_by(|a, b| a.path.cmp(&b.path));
        Ok((plan, plan_doc, parts))
    }

    /// The pipeline of the plan holding the Page at `path` (the plan's
    /// `plan.md` or any Page in its folder).
    pub fn pipeline(&self, path: &str) -> Result<Pipeline, PipelineError> {
        let (plan, plan_doc, parts) = self.plan_parts(path)?;
        let plan_state = state_of(&plan, &plan_doc);
        let plan_done = crate::status::read(&plan, &plan_doc).column == Column::Done;
        let folder_name = plan
            .trim_end_matches("plan.md")
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_string();
        let title = heading(&plan_doc).unwrap_or(folder_name);

        let mut items: HashMap<StageId, Vec<StageItem>> = HashMap::new();
        items.entry(StageId::Idea).or_default().push(StageItem {
            path: plan.clone(),
            title: title.clone(),
            label: title.clone(),
            state: plan_state.clone(),
            open: None,
        });
        let mut tickets = 0;
        let mut specs_ready = true;
        for page in &parts {
            let state = state_of(&page.path, &page.doc);
            let read = crate::status::read(&page.path, &page.doc);
            let (stage, label, state, open) = match &page.part {
                Part::Round { status, open } => (
                    StageId::Grill,
                    page.stem.clone(),
                    Some(status.clone()),
                    Some(*open),
                ),
                Part::Spec => {
                    specs_ready &= read.named && read.column != Column::AwaitingYou;
                    (StageId::Spec, page.stem.clone(), state, None)
                }
                Part::Review { open } => (StageId::Check, page.stem.clone(), state, Some(*open)),
                Part::Ticket { id } => {
                    tickets += 1;
                    let stage = match read.column {
                        Column::Done => StageId::Done,
                        Column::Doing | Column::AwaitingYou => StageId::Build,
                        _ => StageId::Tickets,
                    };
                    (stage, id.clone(), state, None)
                }
            };
            items.entry(stage).or_default().push(StageItem {
                path: page.path.clone(),
                title: page.title.clone(),
                label,
                state,
                open,
            });
        }

        let holds = |id: StageId| items.get(&id).is_some_and(|v| !v.is_empty());
        let later_holds = |id: StageId| {
            StageId::ALL
                .iter()
                .skip_while(|s| **s != id)
                .skip(1)
                .any(|s| holds(*s))
        };
        let empty = |id: StageId| {
            if later_holds(id) {
                StageState::Skipped
            } else {
                StageState::Waiting
            }
        };
        let open_in = |id: StageId| {
            items
                .get(&id)
                .is_some_and(|v| v.iter().any(|i| i.open.unwrap_or(0) > 0))
        };
        let done_tickets = items.get(&StageId::Done).map_or(0, Vec::len);

        let states: Vec<(StageId, StageState)> = StageId::ALL
            .iter()
            .map(|&id| {
                let state = match id {
                    StageId::Idea if later_holds(id) || plan_done => StageState::Done,
                    StageId::Idea => StageState::Active,
                    _ if !holds(id) && id != StageId::Done => {
                        if matches!(id, StageId::Tickets | StageId::Build)
                            && tickets > 0
                            && later_holds(id)
                        {
                            StageState::Done
                        } else {
                            empty(id)
                        }
                    }
                    StageId::Grill | StageId::Check if open_in(id) => StageState::Active,
                    StageId::Grill | StageId::Check => StageState::Done,
                    StageId::Spec if specs_ready => StageState::Done,
                    StageId::Spec | StageId::Tickets | StageId::Build => StageState::Active,
                    StageId::Done => {
                        if plan_done || (tickets > 0 && done_tickets == tickets) {
                            StageState::Done
                        } else if done_tickets > 0 {
                            StageState::Active
                        } else {
                            StageState::Waiting
                        }
                    }
                };
                (id, state)
            })
            .collect();
        let stages = states
            .into_iter()
            .map(|(id, state)| Stage {
                id,
                label: id.label(),
                state,
                items: items.remove(&id).unwrap_or_default(),
            })
            .collect();

        Ok(Pipeline {
            jira: jira_of(&plan_doc),
            plan,
            title,
            state: plan_state,
            stages,
            tickets: (tickets > 0).then_some(TicketCount {
                done: done_tickets,
                total: tickets,
            }),
        })
    }

    /// The tickets of the plan holding the Page at `path`, each after its
    /// blockers (`blocked_by`), otherwise in path order.
    pub fn stack(&self, path: &str) -> Result<Vec<StackTicket>, PipelineError> {
        let (_, _, parts) = self.plan_parts(path)?;
        let tickets: Vec<StackTicket> = parts
            .iter()
            .filter_map(|p| match &p.part {
                Part::Ticket { id } => Some(StackTicket {
                    path: p.path.clone(),
                    id: id.clone(),
                    title: p.title.clone(),
                    state: state_of(&p.path, &p.doc),
                    column: crate::status::read(&p.path, &p.doc).column,
                    building: Claim::of(&p.path, &p.doc).map(|c| c.computer),
                    branch: p.doc.value("branch").map(str::to_string),
                    blocked_by: p.doc.value("blocked_by").map(id_list).unwrap_or_default(),
                    missing: Vec::new(),
                    depth: 0,
                    wave: None,
                    wave_issue: None,
                }),
                _ => None,
            })
            .collect();
        let index: HashMap<String, usize> = tickets
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id.clone(), i))
            .collect();

        // Depth-first: a ticket's blockers go out before it; a loop is cut
        // where it comes back to a ticket being visited.
        fn visit(
            i: usize,
            tickets: &[StackTicket],
            index: &HashMap<String, usize>,
            visiting: &mut HashSet<usize>,
            depth: &mut HashMap<usize, usize>,
            order: &mut Vec<usize>,
        ) {
            if depth.contains_key(&i) || !visiting.insert(i) {
                return;
            }
            let mut d = 0;
            for b in &tickets[i].blocked_by {
                if let Some(&j) = index.get(b) {
                    visit(j, tickets, index, visiting, depth, order);
                    if let Some(bd) = depth.get(&j) {
                        d = d.max(bd + 1);
                    }
                }
            }
            visiting.remove(&i);
            depth.insert(i, d);
            order.push(i);
        }
        let waves = waves(
            &tickets
                .iter()
                .map(|t| WaveTicket {
                    id: &t.id,
                    done: t.column == Column::Done,
                    blocked_by: &t.blocked_by,
                })
                .collect::<Vec<_>>(),
        );
        let mut depth = HashMap::new();
        let mut order = Vec::new();
        for i in 0..tickets.len() {
            visit(
                i,
                &tickets,
                &index,
                &mut HashSet::new(),
                &mut depth,
                &mut order,
            );
        }
        Ok(order
            .into_iter()
            .map(|i| {
                let mut t = tickets[i].clone();
                let (known, missing): (Vec<String>, Vec<String>) = t
                    .blocked_by
                    .into_iter()
                    .partition(|b| index.contains_key(b));
                t.blocked_by = known;
                t.missing = missing;
                t.depth = depth[&i];
                (t.wave, t.wave_issue) = Wave::split(waves.get(&t.id));
                t
            })
            .collect())
    }
}
