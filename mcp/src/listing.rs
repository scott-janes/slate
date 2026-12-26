//! What `tasks`/`set_task` and `cards` share with their deprecated aliases
//! (`set_card`, `page_cards`, and `cards` called the old way): listing
//! tasks, editing one, and listing the Board's cards.

use rmcp::RoleServer;
use rmcp::service::RequestContext;
use slate_core::cards::{CardEdit, CardFilter, CardStatus};
use slate_core::page_cards::Column;
use slate_core::spaces::Space;

use crate::space;
use crate::{CardOrTask, CardsArgs, SetTaskArgs, SlateServer, TaskInfo, TasksArgs, WriteResult};

impl SlateServer {
    pub(crate) fn list_tasks(&self, args: TasksArgs) -> Result<Vec<TaskInfo>, String> {
        let spaces = self.load_spaces()?;
        let filter = CardFilter {
            status: args.status,
            project: args.project,
            agent: args.agent,
            kind: args.kind,
            priority: args.priority,
            done: args.done.map(Into::into),
            personal: args.personal,
        };
        let today = self.clock.today();
        let tasks = match args.space.as_deref() {
            Some(name) => space(&spaces, Some(name))?.cards(&filter, today),
            None => spaces.cards(&filter, today),
        }
        .map_err(|e| e.to_string())?;
        Ok(tasks.into_iter().map(Into::into).collect())
    }

    /// Changes one task's line; what was written and the task as it is now.
    pub(crate) fn edit_task(
        &self,
        args: SetTaskArgs,
        context: &RequestContext<RoleServer>,
    ) -> Result<(WriteResult, TaskInfo), String> {
        let spaces = self.load_spaces()?;
        let space = space(&spaces, args.space.as_deref())?;
        self.writable(space)?;
        let status = args
            .status
            .as_deref()
            .map(str::parse::<CardStatus>)
            .transpose()
            .map_err(|e| e.to_string())?;
        let edit = CardEdit {
            status,
            priority: args.priority,
            done: args.done,
            due: None,
        };
        let today = self.clock.today();
        let edited = spaces
            .set_card(
                Some(space.name()),
                &args.id,
                &edit,
                self.agent(context),
                today,
            )
            .map_err(|e| e.to_string())?;
        self.seen(context, &edited.written);
        Ok((edited.written.into(), edited.card.into()))
    }

    /// The Board's cards, by the Board rule, filtered by column, project and kind.
    pub(crate) fn list_cards(&self, args: CardsArgs) -> Result<Vec<CardOrTask>, String> {
        let spaces = self.load_spaces()?;
        let column = args
            .status
            .as_deref()
            .map(str::parse::<Column>)
            .transpose()
            .map_err(|e| e.to_string())?;
        let list: Vec<&Space> = match args.space.as_deref() {
            Some(name) => vec![space(&spaces, Some(name))?],
            None => spaces.list().iter().filter(|s| s.path().is_dir()).collect(),
        };
        let mut cards = Vec::new();
        for s in list {
            cards.extend(
                s.board_cards(self.clock.today(), args.rolled_up.unwrap_or(false))
                    .map_err(|e| e.to_string())?,
            );
        }
        let eq = |want: &Option<String>, got: Option<&str>| {
            want.as_deref().is_none_or(|w| Some(w) == got)
        };
        Ok(cards
            .into_iter()
            .filter(|c| {
                column.is_none_or(|col| c.column == col)
                    && eq(&args.project, c.project.as_deref())
                    && eq(&args.kind, c.kind.as_deref())
            })
            .map(|c| CardOrTask::Card(c.into()))
            .collect())
    }
}
