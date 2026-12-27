//! Personal todos (see "Todos" in `docs/space-format/tasks.md`): a Space's
//! `todo.md` and its Cards with `status: todo`. Today's list, pushing a
//! todo to tomorrow, adding one (the call quick capture makes too) and
//! making a plan from one. Every edit rewrites only the todo's line.

use jiff::civil::Date;
use serde::Serialize;

use crate::board::one_line_title;
use crate::cards::{
    Card, CardEdit, CardError, CardFilter, CardId, EditedCard, TODO_PAGE, Task, line_hash, parse,
    set_attribute, set_mark,
};
use crate::format::Document;
use crate::pages::{Author, PageError, Written};
use crate::spaces::{Space, Spaces};
use crate::templates::{NewPage, TemplateError};

/// One Space's todos as TODAY shows them.
#[derive(Debug, Clone, Serialize)]
pub struct TodoList {
    pub space: String,
    /// The todo list Page, `todo.md` (it may not exist yet).
    pub path: String,
    /// Open todos with no due date or due today or earlier: `todo.md`'s
    /// in file order, then other personal Cards.
    pub today: Vec<Card>,
    /// Open todos due after today, soonest first.
    pub upcoming: Vec<Card>,
    /// Todos ticked with today's Done date.
    pub done_today: Vec<Card>,
}

/// A plan made from a todo by [`Space::make_plan`].
#[derive(Debug, Clone)]
pub struct MadePlan {
    /// The new plan Page's path.
    pub plan: String,
    /// The todo as it is now: ticked, its text a link to the plan.
    pub card: Card,
    pub plan_written: Written,
    pub todo_written: Written,
}

#[derive(Debug, thiserror::Error)]
pub enum MakePlanError {
    #[error(transparent)]
    Card(#[from] CardError),
    #[error(transparent)]
    Template(#[from] TemplateError),
    #[error("Task `{id}` isn't a todo; Make plan works on todos (on `todo.md`, or `status: todo`)")]
    NotATodo { id: String },
}

impl From<PageError> for MakePlanError {
    fn from(e: PageError) -> Self {
        Self::Card(e.into())
    }
}

impl Space {
    /// This Space's todos on `today`: today's, upcoming and done today.
    pub fn todos(&self, today: Date) -> Result<TodoList, CardError> {
        let personal = CardFilter {
            personal: Some(true),
            ..Default::default()
        };
        let mut cards = self.cards(&personal, today)?;
        // `todo.md` first, each Page in file order (`cards` sorts by priority).
        cards.sort_by(|a, b| {
            (a.path != TODO_PAGE, &a.path, a.line).cmp(&(b.path != TODO_PAGE, &b.path, b.line))
        });
        let (open, done): (Vec<Card>, Vec<Card>) = cards.into_iter().partition(|c| !c.done);
        let (today_list, mut upcoming): (Vec<Card>, Vec<Card>) = open
            .into_iter()
            .partition(|c| c.due.is_none_or(|d| d <= today));
        upcoming.sort_by_key(|c| c.due);
        Ok(TodoList {
            space: self.name().to_string(),
            path: TODO_PAGE.to_string(),
            today: today_list,
            upcoming,
            done_today: done
                .into_iter()
                .filter(|c| c.done_date == Some(today))
                .collect(),
        })
    }

    /// Sets the todo `id`'s `[due: …]` to the day after `today`.
    pub fn push_to_tomorrow(
        &self,
        id: &str,
        by: Author,
        today: Date,
    ) -> Result<EditedCard, CardError> {
        let tomorrow = today.tomorrow().expect("a day after today");
        let edit = CardEdit {
            due: Some(tomorrow),
            ..Default::default()
        };
        self.set_card(id, &edit, by, today)
    }

    /// Appends `* [ ] <title>` to `todo.md`, making it if it isn't there.
    pub fn add_todo(&self, title: &str, by: Author) -> Result<Written, CardError> {
        let title = one_line_title(title)?;
        self.append_line(TODO_PAGE, &format!("* [ ] {title}"), by)
    }

    /// Deletes the todo `id`: removes only its line (with its line ending).
    /// Changes nothing if the line changed since it was read.
    pub fn delete_todo(&self, id: &str, by: Author) -> Result<Written, CardError> {
        let card_id = CardId::parse(id)?;
        let page = self.read(card_id.path)?;
        let card = parse(self.name(), page.path(), page.text())
            .into_iter()
            .find(|c| c.line == card_id.line && line_hash(&c.text) == card_id.hash)
            .ok_or_else(|| CardError::Changed {
                page: page.path().to_string(),
                line: card_id.line,
            })?;
        if card.round.is_some() || !card.personal() {
            return Err(CardError::NotATodo { id: id.to_string() });
        }
        let text: String = page
            .text()
            .split_inclusive('\n')
            .enumerate()
            .filter(|(i, _)| i + 1 != card.line)
            .map(|(_, l)| l)
            .collect();
        Ok(self.write_over(page.path(), page.text(), &text, by)?)
    }

    /// Makes a plan from the todo `id`: a Page from the Plan template in the
    /// Inbox titled with the todo's title and given its project; then the
    /// todo's line (only it) has its text replaced by a link to the plan,
    /// keeps its attributes, and is ticked with today's Done date. Changes
    /// nothing if the line changed since it was read or the plan exists;
    /// if `todo.md` changed meanwhile (or can't be written), the plan is
    /// deleted again.
    pub fn make_plan(&self, id: &str, by: Author, today: Date) -> Result<MadePlan, MakePlanError> {
        let card_id = CardId::parse(id)?;
        let page = self.read(card_id.path)?;
        let changed = || CardError::Changed {
            page: page.path().to_string(),
            line: card_id.line,
        };
        let card = parse(self.name(), page.path(), page.text())
            .into_iter()
            .find(|c| c.line == card_id.line && line_hash(&c.text) == card_id.hash)
            .ok_or_else(changed)?;
        if card.round.is_some() || !card.personal() {
            return Err(MakePlanError::NotATodo { id: id.to_string() });
        }

        let plan_path = self.plan_path_for(&card.title)?;
        let line = &card.text;
        let task = Task::parse(line).expect("a Card is a task line");
        let mut new = format!(
            "{}[[{}]]",
            &line[..task.text_start],
            plan_path.trim_end_matches(".md")
        );
        for a in task.attributes(line) {
            new.push(' ');
            new.push_str(&line[a.range]);
        }
        if !card.done {
            new = set_mark(&new, 'x');
            new = set_attribute(&new, "done", &today.to_string());
        }
        let mut doc = Document::parse(page.text());
        let body_line = doc
            .body_lines()
            .into_iter()
            .find(|l| l.number == card.line)
            .expect("a Card is on a body line");
        doc.replace_line(body_line.line, &new);

        let plan_written = self.create_from_template(
            &NewPage {
                template: "Plan".to_string(),
                title: card.title.clone(),
                project: card.project.clone(),
                path: Some(plan_path),
                ..Default::default()
            },
            today,
            by.clone(),
        )?;
        let plan = plan_written.path().to_string();
        // Only over the text the todo was read from; else the plan goes again.
        let todo_written = match self.write_over(page.path(), page.text(), doc.as_str(), by) {
            Ok(written) => written,
            Err(e) => {
                let _ = self.delete_page(&plan);
                return Err(match e {
                    PageError::ChangedOnDisk { .. } => changed().into(),
                    e => e.into(),
                });
            }
        };
        let card = parse(self.name(), page.path(), doc.as_str())
            .into_iter()
            .find(|c| c.line == card.line)
            .expect("the todo keeps its line");
        Ok(MadePlan {
            plan,
            card,
            plan_written,
            todo_written,
        })
    }
}

impl Space {
    /// Where Make plan puts the plan for a todo titled `title`: the Inbox's
    /// `<title>.md`, as the Plan template would name it.
    fn plan_path_for(&self, title: &str) -> Result<String, MakePlanError> {
        let name = crate::templates::file_name(title);
        if name.is_empty() {
            return Err(TemplateError::NoTitle.into());
        }
        Ok(format!("{}/{name}.md", self.inbox()))
    }
}

impl Spaces {
    /// Every Space's todos, in config order; Spaces whose folder doesn't
    /// exist are skipped.
    pub fn todos(&self, today: Date) -> Result<Vec<TodoList>, CardError> {
        self.list()
            .iter()
            .filter(|s| s.path().is_dir())
            .map(|s| s.todos(today))
            .collect()
    }
}
