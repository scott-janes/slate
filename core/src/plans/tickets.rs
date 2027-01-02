//! A plan's tickets made in one go from what each says ("Making a plan's
//! tickets" in `docs/space-format/plans.md`): slate numbers them, writes
//! their frontmatter, links and branches, lists them on the spec or plan,
//! and moves those two on.

use jiff::civil::Date;

use super::{PlanError, number_after, prefix, slug};
use crate::board::{Plan, one_line_title};
use crate::format::Document;
use crate::page_cards::Column;
use crate::pages::{Author, PageError, Written};
use crate::spaces::Space;

/// The types of branch a ticket may have; the first is the default.
pub const BRANCH_TYPES: [&str; 3] = ["feat", "fix", "chore"];

/// How often a spec or plan that changes meanwhile is read and changed again.
const TRIES: usize = 3;

/// A ticket to make: only what slate can't work out.
#[derive(Debug, Clone, Default)]
pub struct NewTicket {
    pub title: String,
    /// What its file and branch are named after; the title when `None`.
    pub topic: Option<String>,
    pub what: String,
    pub criteria: Vec<String>,
    /// Ids of the plan's tickets, or 1-based positions among the new ones.
    pub blocked_by: Vec<String>,
    /// One of [`BRANCH_TYPES`].
    pub branch_type: Option<String>,
}

/// What [`Space::create_tickets`] made.
#[derive(Debug, Clone)]
pub struct MadeTickets {
    pub tickets: Vec<MadeTicket>,
    /// The Page whose `## Tickets` lists them: the spec, else `plan.md`.
    pub listed_on: String,
    /// Every write: the tickets, then the spec and the plan.
    pub written: Vec<Written>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeTicket {
    pub id: String,
    pub path: String,
    pub branch: String,
}

#[derive(Debug, thiserror::Error)]
pub enum TicketsError {
    #[error(transparent)]
    Plan(#[from] PlanError),
    #[error(transparent)]
    Page(#[from] PageError),
    #[error("no tickets given")]
    None,
    /// `problem` says what is wrong with ticket `position` (1 is the first).
    #[error("ticket {position}: {problem}; nothing was written")]
    Bad { position: usize, problem: String },
    #[error("the plan has several specs ({}); give `spec`", specs.join(", "))]
    WhichSpec { specs: Vec<String> },
    #[error("the plan has no spec `{spec}`; it has {}", if specs.is_empty() { "none".to_string() } else { specs.join(", ") })]
    NoSpec { spec: String, specs: Vec<String> },
}

/// A spec of the plan: its id and path.
struct Spec {
    id: String,
    path: String,
}

impl Space {
    /// Makes `tickets` in the plan at `plan` (see [`Space::find_plan`]),
    /// numbered in their order, lists them on the spec (`spec`: its id or
    /// path, else the plan's only one) or the plan, and moves the spec to
    /// Done and the plan to `specced`. All are checked before any is
    /// written; if a write fails, the tickets made so far are taken back.
    pub fn create_tickets(
        &self,
        plan: &str,
        spec: Option<&str>,
        tickets: &[NewTicket],
        by: Author,
        today: Date,
    ) -> Result<MadeTickets, TicketsError> {
        if tickets.is_empty() {
            return Err(TicketsError::None);
        }
        let plan = self.find_plan(plan)?;
        let spec = self.spec_of(&plan, spec)?;
        let made = self.name_tickets(&plan, tickets)?;
        let pages = self.ticket_pages(&plan, spec.as_ref(), tickets, &made, today)?;

        let mut written: Vec<Written> = Vec::new();
        let result = self.write_tickets(
            &plan,
            spec.as_ref(),
            &made,
            &pages,
            &by,
            today,
            &mut written,
        );
        if let Err(e) = result {
            for page in written.iter().filter(|w| w.created()) {
                // One someone changed in the meantime stays.
                let _ = self.delete_page_over(page.path(), page.text());
            }
            return Err(e.into());
        }
        Ok(MadeTickets {
            tickets: made,
            listed_on: spec.map_or(plan.path, |s| s.path),
            written,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn write_tickets(
        &self,
        plan: &Plan,
        spec: Option<&Spec>,
        made: &[MadeTicket],
        pages: &[String],
        by: &Author,
        today: Date,
        written: &mut Vec<Written>,
    ) -> Result<(), PageError> {
        for (ticket, text) in made.iter().zip(pages) {
            written.push(self.create_page(&ticket.path, text, by.clone())?);
        }
        // The plan first: if the spec then can't be written, a plan that
        // says `specced` beside its spec does no harm.
        written.extend(self.change(&plan.path, by, |doc| {
            doc.set("stage", "specced");
            if spec.is_none() {
                list(doc, made);
            }
        })?);
        if let Some(spec) = spec {
            written.extend(self.change(&spec.path, by, |doc| {
                let now = crate::status::read(&spec.path, doc);
                doc.set("status", Column::Done.as_str());
                doc.set("stage", "ready");
                if doc.value("done").is_none() {
                    doc.set("done", &today.to_string());
                }
                let from = now.named.then_some(now.column);
                crate::status::entered(doc, from, Column::Done, today);
                list(doc, made);
            })?);
        }
        Ok(())
    }

    /// Changes the Page at `path` as it is now (an old `state:` rewritten
    /// first), again if it changes meanwhile. `None` when nothing changes.
    fn change(
        &self,
        path: &str,
        by: &Author,
        change: impl Fn(&mut Document),
    ) -> Result<Option<Written>, PageError> {
        let mut tries = 1;
        loop {
            let page = self.read(path)?;
            let doc = page.document();
            let mut new = crate::status::migrate(path, doc).unwrap_or_else(|| doc.clone());
            change(&mut new);
            if new.as_str() == page.text() {
                return Ok(None);
            }
            match self.write_over(path, page.text(), new.as_str(), by.clone()) {
                Err(PageError::ChangedOnDisk { .. }) if tries < TRIES => tries += 1,
                done => return done.map(Some),
            }
        }
    }

    fn spec_of(&self, plan: &Plan, wanted: Option<&str>) -> Result<Option<Spec>, TicketsError> {
        let mut specs: Vec<Spec> = Vec::new();
        for spec in &plan.specs {
            let page = self.read(&spec.path)?;
            let stem = page.name().rsplit('/').next().unwrap_or(page.name());
            let id = page
                .document()
                .value("id")
                .map(str::to_string)
                .or_else(|| number_after(stem, "SPEC-").map(|n| format!("SPEC-{n:03}")))
                .unwrap_or_else(|| stem.to_string());
            specs.push(Spec {
                id,
                path: spec.path.clone(),
            });
        }
        let ids = |specs: &[Spec]| specs.iter().map(|s| s.id.clone()).collect();
        let Some(wanted) = wanted.map(str::trim).filter(|w| !w.is_empty()) else {
            return match specs.len() {
                0 | 1 => Ok(specs.pop()),
                _ => Err(TicketsError::WhichSpec { specs: ids(&specs) }),
            };
        };
        let name = wanted.trim_end_matches(".md");
        match specs.iter().position(|s| {
            s.id.eq_ignore_ascii_case(wanted) || s.path.trim_end_matches(".md") == name
        }) {
            Some(i) => Ok(Some(specs.swap_remove(i))),
            None => Err(TicketsError::NoSpec {
                spec: wanted.to_string(),
                specs: ids(&specs),
            }),
        }
    }

    /// Each new ticket's id, path and branch.
    fn name_tickets(
        &self,
        plan: &Plan,
        tickets: &[NewTicket],
    ) -> Result<Vec<MadeTicket>, TicketsError> {
        let next = super::next_ticket(plan);
        let page = self.read(&plan.path)?;
        let branch_ref = branch_ref(plan, page.document());
        tickets
            .iter()
            .enumerate()
            .map(|(i, ticket)| {
                let bad = |problem: String| TicketsError::Bad {
                    position: i + 1,
                    problem,
                };
                let title = one_line_title(&ticket.title).map_err(|e| bad(e.to_string()))?;
                let kind = ticket.branch_type.as_deref().unwrap_or(BRANCH_TYPES[0]);
                if !BRANCH_TYPES.contains(&kind) {
                    return Err(bad(format!(
                        "`{kind}` isn't a branch type: {}",
                        BRANCH_TYPES.join(", ")
                    )));
                }
                let topic = slug(ticket.topic.as_deref().unwrap_or(title));
                let topic = if topic.is_empty() {
                    String::new()
                } else {
                    format!("-{topic}")
                };
                let number = next + i as u32;
                let id = format!("TICK-{number:03}");
                Ok(MadeTicket {
                    path: format!("{}tickets/{id}{topic}.md", prefix(plan)),
                    branch: format!("{kind}/{branch_ref}{number:02}{topic}"),
                    id,
                })
            })
            .collect()
    }

    /// Each new ticket's text.
    fn ticket_pages(
        &self,
        plan: &Plan,
        spec: Option<&Spec>,
        tickets: &[NewTicket],
        made: &[MadeTicket],
        today: Date,
    ) -> Result<Vec<String>, TicketsError> {
        let project = self.project_of(&plan.path).filter(|p| !p.is_empty());
        let plan_name = plan.folder.rsplit('/').next().unwrap_or_default();
        tickets
            .iter()
            .enumerate()
            .map(|(i, ticket)| {
                let bad = |problem: &str| TicketsError::Bad {
                    position: i + 1,
                    problem: problem.to_string(),
                };
                let what = ticket.what.trim();
                if what.is_empty() {
                    return Err(bad("`what` is empty; say what to build"));
                }
                let criteria: Vec<String> = ticket
                    .criteria
                    .iter()
                    .filter_map(|c| criterion(c))
                    .collect();
                if criteria.is_empty() {
                    return Err(bad("no acceptance criteria"));
                }
                let mut blockers: Vec<(&str, &str)> = Vec::new();
                for wanted in &ticket.blocked_by {
                    let found = blocker(wanted, i, plan, made).map_err(|e| bad(&e))?;
                    if !blockers.contains(&found) {
                        blockers.push(found);
                    }
                }
                let MadeTicket { id, branch, .. } = &made[i];
                let ids: Vec<&str> = blockers.iter().map(|(id, _)| *id).collect();
                let links: Vec<String> = blockers.iter().map(|(_, path)| link(path)).collect();

                let mut text = String::from("---\ntype: ticket\n");
                let mut key = |name: &str, value: &str| {
                    if !value.is_empty() {
                        text.push_str(&format!("{name}: {value}\n"));
                    }
                };
                key("project", project.as_deref().unwrap_or_default());
                key("plan", plan_name);
                key("id", id);
                key("spec", spec.map_or("", |s| &s.id));
                key("blocked_by", &format!("[{}]", ids.join(", ")));
                key("branch", branch);
                key("status", Column::Todo.as_str());
                key("created", &today.to_string());
                let blocked_by = if links.is_empty() {
                    "None (can start immediately).".to_string()
                } else {
                    links.join(", ")
                };
                text.push_str(&format!(
                    "---\n# {id}: {}\n\n**What to build:** {what}\n\n\
                     **Blocked by:** {blocked_by}\n\n**Branch:** `{branch}`\n\n",
                    ticket.title.trim()
                ));
                if let Some(spec) = spec {
                    text.push_str(&format!("Spec: {}\n\n", link(&spec.path)));
                }
                for c in &criteria {
                    text.push_str(&format!("- [ ] {c}\n"));
                }
                Ok(text)
            })
            .collect()
    }
}

/// The blocker `wanted` names for the new ticket at `index`: its id and path.
fn blocker<'a>(
    wanted: &str,
    index: usize,
    plan: &'a Plan,
    made: &'a [MadeTicket],
) -> Result<(&'a str, &'a str), String> {
    let wanted = wanted.trim();
    let new = match wanted.parse::<usize>() {
        Ok(position) if (1..=made.len()).contains(&position) => Some(position - 1),
        Ok(position) => {
            return Err(format!(
                "blocked by {position}, but this call has tickets 1 to {}; \
                 for one the plan already has, give its id",
                made.len()
            ));
        }
        Err(_) => made.iter().position(|m| m.id.eq_ignore_ascii_case(wanted)),
    };
    match new {
        Some(at) if at < index => Ok((&made[at].id, &made[at].path)),
        Some(at) if at == index => Err("it is blocked by itself".to_string()),
        Some(at) => Err(format!(
            "blocked by ticket {}, which comes after it; put blockers first",
            at + 1
        )),
        None => plan
            .tickets
            .iter()
            .find(|t| t.id.eq_ignore_ascii_case(wanted))
            .map(|t| (t.id.as_str(), t.path.as_str()))
            .ok_or_else(|| format!("blocked by `{wanted}`, which the plan doesn't have")),
    }
}

/// A criterion as one line, without the box an agent may have put there.
fn criterion(text: &str) -> Option<String> {
    let line = super::one_line(text);
    let bare = ["- [ ]", "* [ ]"]
        .iter()
        .find_map(|b| line.strip_prefix(b))
        .unwrap_or(&line)
        .trim();
    (!bare.is_empty()).then(|| bare.to_string())
}

/// What the plan's branches are named after, with the `-` that follows: its
/// Jira key, else its folder's name without a leading date.
fn branch_ref(plan: &Plan, doc: &Document) -> String {
    let key: String = doc
        .value("ticket")
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .collect();
    let name = plan.folder.rsplit('/').next().unwrap_or_default();
    let undated = match name.get(..10).map(str::parse::<Date>) {
        Some(Ok(_)) => &name[10..],
        _ => name,
    };
    let name = if key.is_empty() { slug(undated) } else { key };
    if name.is_empty() {
        name
    } else {
        format!("{name}-")
    }
}

fn link(path: &str) -> String {
    format!("[[{}]]", path.trim_end_matches(".md"))
}

/// Adds `made` at the end of the Page's `## Tickets` section, which becomes
/// its last one when there is none.
fn list(doc: &mut Document, made: &[MadeTicket]) {
    let eol = doc.line_ending();
    let lines: String = made
        .iter()
        .map(|t| format!("- {} — `{}`{eol}", link(&t.path), t.branch))
        .collect();
    let body: Vec<_> = doc
        .body_lines()
        .into_iter()
        .filter(|l| !l.in_code)
        .collect();
    let heading = body
        .iter()
        .position(|l| doc.line_text(l.line).trim_end() == "## Tickets");
    let Some(heading) = heading else {
        let text = doc.as_str();
        let gap = match text {
            "" => String::new(),
            t if t.ends_with(&format!("{eol}{eol}")) => String::new(),
            t if t.ends_with('\n') => eol.to_string(),
            _ => eol.repeat(2),
        };
        let end = text.len();
        doc.replace(end..end, &format!("{gap}## Tickets{eol}{eol}{lines}"));
        return;
    };
    // The section's last line with text, before the next heading as high.
    let last = body[heading..]
        .iter()
        .enumerate()
        .take_while(|(i, l)| {
            let text = doc.line_text(l.line);
            *i == 0 || !(text.starts_with("# ") || text.starts_with("## "))
        })
        .filter(|(_, l)| !doc.line_text(l.line).trim().is_empty())
        .last()
        .map_or(heading, |(i, _)| heading + i);
    let gap = if last == heading { eol } else { "" };
    let text = doc.line_text(body[last].line).to_string();
    let end = body[last].line.start + text.len();
    let at_end = end >= doc.as_str().len();
    let lines = lines.trim_end_matches(['\r', '\n']);
    let close = if at_end { eol } else { "" };
    doc.replace(end..end, &format!("{eol}{gap}{lines}{close}"));
}
