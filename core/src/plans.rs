//! Changing plans from BOARD's sidebar (see "Plans" in
//! `docs/space-format/plans.md`): a plan's next ticket and grill round from the
//! built-in (or the Space's) templates, and the next `status:` of a plan or
//! a ticket. Finding plans is [`Space::plans`](crate::spaces::Space::plans).
//! What an agent makes in one call: a plan's tickets (`tickets`) and a grill
//! round from its questions (`rounds`).

use std::collections::BTreeMap;

use jiff::civil::Date;

use crate::board::Plan;
use crate::cards::CardError;
use crate::pages::{Author, PageError, Written};
use crate::spaces::Space;
use crate::templates::{NewPage, TemplateError};

mod rounds;
mod tickets;

pub use rounds::{MadeRound, NewQuestion, NewRound, RoundError};
pub use tickets::{BRANCH_TYPES, MadeTicket, MadeTickets, NewTicket, TicketsError};

/// A plan's `status:` words, in the order `s` cycles them.
pub const PLAN_STATES: [&str; 4] = ["awaiting-you", "doing", "blocked", "done"];

/// A ticket's `status:` words, in the order `s` cycles them.
pub const TICKET_STATES: [&str; 4] = ["todo", "doing", "awaiting-you", "done"];

#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error(transparent)]
    Page(#[from] PageError),
    #[error(transparent)]
    Template(#[from] TemplateError),
    #[error(transparent)]
    Card(#[from] CardError),
    #[error("`{folder}` isn't a plan: a plan is a folder holding a plan.md")]
    NotAPlan { folder: String },
    #[error("no plan `{plan}`; give its folder's name, or its path")]
    NoPlan { plan: String },
    #[error("`{plan}` is the name of several plans ({}); give the path of one", folders.join(", "))]
    ManyPlans { plan: String, folders: Vec<String> },
    #[error("`{page}` isn't a plan or a ticket, so it has no status to cycle")]
    NoState { page: String },
}

/// A plan or ticket after [`Space::cycle_state`]: its new `status:` and the write.
#[derive(Debug, Clone)]
pub struct CycledState {
    pub state: String,
    pub written: Written,
}

impl Space {
    /// The plan whose folder is `folder` (Space-relative, `""` for the root).
    fn plan(&self, folder: &str) -> Result<Plan, PlanError> {
        let folder = folder.trim_end_matches('/');
        self.plans()?
            .into_iter()
            .find(|p| p.folder == folder)
            .ok_or_else(|| PlanError::NotAPlan {
                folder: folder.to_string(),
            })
    }

    /// The plan `address` names: its folder or `plan.md` (a path, UID or
    /// link), or just its folder's name when only one plan has it.
    pub fn find_plan(&self, address: &str) -> Result<Plan, PlanError> {
        let address = address.trim().trim_end_matches('/');
        let located = self.locate(address).ok();
        let located = located.as_ref().map(|p| p.as_str());
        let mut plans = self.plans()?;
        let at =
            |p: &Plan| p.folder == address || Some(p.path.as_str()) == located || p.path == address;
        if let Some(i) = plans.iter().position(at) {
            return Ok(plans.swap_remove(i));
        }
        plans.retain(|p| p.folder.rsplit('/').next() == Some(address));
        match plans.len() {
            1 => Ok(plans.remove(0)),
            0 => Err(PlanError::NoPlan {
                plan: address.to_string(),
            }),
            _ => Err(PlanError::ManyPlans {
                plan: address.to_string(),
                folders: plans.into_iter().map(|p| p.folder).collect(),
            }),
        }
    }

    /// The template values every Page made in `plan` gets: `{{plan}}` (its
    /// folder's name) and its `plan.md`'s project.
    fn plan_page(&self, plan: &Plan, template: &str, title: &str, path: String) -> NewPage {
        let project = self
            .read(&plan.path)
            .ok()
            .and_then(|p| p.document().value("project").map(str::to_string))
            .filter(|p| !p.is_empty());
        let name = plan.folder.rsplit('/').next().unwrap_or(&plan.folder);
        NewPage {
            template: template.to_string(),
            title: title.to_string(),
            project,
            values: BTreeMap::from([("plan".to_string(), name.to_string())]),
            path: Some(path),
        }
    }

    /// Adds a ticket titled `title` to the plan in `folder`: the Ticket
    /// template at `<plan>/tickets/TICK-<NNN>-<slug>.md`, `NNN` one more
    /// than the plan's highest ticket id.
    pub fn add_ticket(
        &self,
        folder: &str,
        title: &str,
        by: Author,
        today: Date,
    ) -> Result<Written, PlanError> {
        let title = crate::board::one_line_title(title)?;
        let plan = self.plan(folder)?;
        let next = next_ticket(&plan);
        let id = format!("TICK-{next:03}");
        let path = format!("{}tickets/{id}-{}.md", prefix(&plan), slug(title));
        let mut new = self.plan_page(&plan, "Ticket", title, path);
        new.values.insert("id".to_string(), id);
        Ok(self.create_from_template(&new, today, by)?)
    }

    /// Adds the next grill round to the plan in `folder`: the Grill round
    /// template at `<plan>/grill/round-<NN>.md`, titled with the plan's title.
    pub fn add_grill_round(
        &self,
        folder: &str,
        by: Author,
        today: Date,
    ) -> Result<Written, PlanError> {
        let plan = self.plan(folder)?;
        let grill = format!("{}grill", prefix(&plan));
        let next = self.next_round(&grill);
        let path = format!("{grill}/round-{next:02}.md");
        let mut new = self.plan_page(&plan, "Grill round", &plan.title, path);
        new.values.insert("round".to_string(), next.to_string());
        Ok(self.create_from_template(&new, today, by)?)
    }

    /// One more than the highest `round-<digits>.md` in the folder `grill`.
    fn next_round(&self, grill: &str) -> u32 {
        self.page_paths(grill)
            .unwrap_or_default()
            .iter()
            .filter_map(|p| {
                let rest = p.strip_prefix(&format!("{grill}/"))?;
                number_after(rest.strip_suffix(".md")?, "round-")
            })
            .max()
            .unwrap_or(0)
            + 1
    }

    /// Sets the next `status:` of the plan (`plan.md`) or ticket at `path`,
    /// changing only that line (or adding it; an old `state:` line is
    /// rewritten as `slate migrate-status` would first), and `since: today`
    /// as any change of column does.
    pub fn cycle_state(
        &self,
        path: &str,
        by: Author,
        today: Date,
    ) -> Result<CycledState, PlanError> {
        let page = self.read(path)?;
        let doc = page.document();
        let file = page.path().rsplit('/').next().unwrap_or(page.path());
        let in_tickets = page
            .path()
            .rsplit('/')
            .nth(1)
            .is_some_and(|folder| folder == "tickets");
        let cycle: &[&str] = match doc.value("type") {
            Some("plan") => &PLAN_STATES,
            Some("ticket") => &TICKET_STATES,
            None if file == "plan.md" => &PLAN_STATES,
            None if in_tickets => &TICKET_STATES,
            _ => {
                return Err(PlanError::NoState {
                    page: page.path().to_string(),
                });
            }
        };
        let read = crate::status::read(page.path(), doc);
        let now = read.named.then(|| read.column.as_str());
        let state = match now.and_then(|s| cycle.iter().position(|c| *c == s)) {
            Some(i) => cycle[(i + 1) % cycle.len()],
            None => cycle[0],
        };
        let mut new = crate::status::migrate(page.path(), doc).unwrap_or_else(|| doc.clone());
        new.set("status", state);
        if let Some(to) = crate::status::column_of_status(state) {
            crate::status::entered(&mut new, read.named.then_some(read.column), to, today);
        }
        let written = self.write_over(page.path(), page.text(), new.as_str(), by)?;
        Ok(CycledState {
            state: state.to_string(),
            written,
        })
    }
}

/// `plan`'s folder with a trailing `/`, or `""` for a plan at the root.
fn prefix(plan: &Plan) -> String {
    if plan.folder.is_empty() {
        String::new()
    } else {
        format!("{}/", plan.folder)
    }
}

/// One more than the plan's highest ticket id.
fn next_ticket(plan: &Plan) -> u32 {
    plan.tickets
        .iter()
        .filter_map(|t| number_after(&t.id, "TICK-"))
        .max()
        .unwrap_or(0)
        + 1
}

/// `text` as one line: every run of spaces and line breaks one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The number right after `lead` (`TICK-012-x` → 12).
fn number_after(text: &str, lead: &str) -> Option<u32> {
    let digits: String = text
        .strip_prefix(lead)?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// `title` in lower case, runs of anything but `a`-`z` and `0`-`9` one `-`.
pub(crate) fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}
