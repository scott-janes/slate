//! BOARD and TODAY: the Board, plans, Cards, grill rounds, todos, the
//! plan sidebar's writes, Today and INSIGHTS across Spaces.

use super::*;

/// The Board, plans, Cards, grill rounds.
impl WindowSpace<'_> {
    /// The Board: the Space's Page cards (Agent view), todos (Personal) or
    /// both (All) matching `filter`, in columns.
    pub fn board(&self, filter: &BoardFilter, today: Date) -> CommandResult<PageBoard> {
        let gated = self.review_gate();
        let activity = self.activity();
        self.with(|space| {
            space
                .page_board_guarded(filter, today, &gated, &activity)
                .map_err(message)
        })
    }

    /// Moves the Page card at `path`, sets its priority or ticks it, in its
    /// frontmatter; returns it as it is now.
    pub fn set_page(&self, path: &str, edit: &PageEdit, today: Date) -> CommandResult<PageCard> {
        self.with(|space| {
            let edited = space
                .set_page(path, edit, Author::User, today)
                .map_err(message)?;
            self.wrote(&edited.written);
            Ok(edited.card)
        })
    }

    /// WRITE's type pill: the Page's `type:` (plan, spec, ticket or note), that line only.
    pub fn set_page_type(&self, path: &str, kind: &str) -> CommandResult<()> {
        self.with(|space| {
            let written = space.set_type(path, kind, Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(())
        })
    }

    /// WRITE's stage pill: the Page's `stage:` from its type's lifecycle, that line only.
    pub fn set_page_stage(&self, path: &str, stage: &str) -> CommandResult<()> {
        self.with(|space| {
            let written = space
                .set_stage(path, stage, Author::User)
                .map_err(message)?;
            self.wrote(&written);
            Ok(())
        })
    }

    /// Approves the spec at `path` (`status: todo`, `stage: ready`; a `grilled`
    /// plan goes to `specced`); returns the spec as it is now.
    pub fn approve_spec(&self, path: &str, today: Date) -> CommandResult<PageCard> {
        self.with(|space| {
            let edited = space
                .approve_spec(path, Author::User, today)
                .map_err(message)?;
            self.wrote(&edited.written);
            if let Some(plan) = &edited.plan {
                self.wrote(plan);
            }
            Ok(edited.card)
        })
    }

    /// The Board's `a` (Agent view): a new Page card in the Inbox; returns its path.
    pub fn add_page_card(&self, title: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let written = space
                .add_page_card(title, Author::User, today)
                .map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }

    /// The plans tree (every folder holding a `plan.md`), each saying whether it is still on the Board with
    /// Done window `done` as of `today`.
    pub fn plans_on_board(&self, done: DoneWindow, today: Date) -> CommandResult<Vec<Plan>> {
        self.with(|space| space.plans_on_board(done, today).map_err(message))
    }

    /// The pipeline of the plan holding the Page at `path`.
    pub fn pipeline(&self, path: &str) -> CommandResult<Pipeline> {
        self.with(|space| space.pipeline(path).map_err(message))
    }

    /// The tickets of the plan holding the Page at `path`, in stack order.
    pub fn stack(&self, path: &str) -> CommandResult<Vec<StackTicket>> {
        self.with(|space| space.stack(path).map_err(message))
    }

    /// `SPC t w`: writes this week's review page unless it is there already.
    pub fn weekly_review(&self, today: Date) -> CommandResult<WeeklyReview> {
        self.with(|space| {
            let review = space
                .write_weekly_review(today, &TimeZone::system())
                .map_err(message)?;
            if let Some(written) = &review.written {
                self.wrote(written);
            }
            Ok(review)
        })
    }

    /// The Inbox's plans and notes, not filed to a project yet.
    pub fn unfiled(&self) -> CommandResult<Vec<Unfiled>> {
        self.with(|space| space.unfiled().map_err(message))
    }

    /// The folders in `projects/`, with their plan counts.
    pub fn projects(&self) -> CommandResult<Vec<Project>> {
        self.with(|space| space.projects().map_err(message))
    }

    /// Files the plan at `plan` to `project` (its folder moves to
    /// `projects/<project>/plans/<name>/`); returns its `plan.md`'s new path.
    pub fn file_plan(&self, plan: &str, project: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let filed = self
                .config
                .file_plan(space, plan, project, Author::User, today)
                .map_err(message)?;
            for written in &filed.written {
                self.wrote(written);
            }
            if let Some(watcher) = self.watcher {
                for moved in &filed.moved {
                    watcher.removed(&moved.from);
                }
            }
            Ok(filed.plan)
        })
    }

    /// The `limit` most recently modified Pages.
    pub fn recent_pages(&self, limit: usize) -> CommandResult<Vec<RecentPage>> {
        self.with(|space| space.recent_pages(limit).map_err(message))
    }

    /// Changes the Card `id` (its status, priority or box), rewriting only
    /// its line; returns the Card as it is now.
    pub fn set_card(&self, id: &str, edit: &CardEdit, today: Date) -> CommandResult<Card> {
        self.with(|space| {
            let edited = space
                .set_card(id, edit, Author::User, today)
                .map_err(message)?;
            self.wrote(&edited.written);
            Ok(edited.card)
        })
    }

    /// The questions of the grill round at `path`.
    pub fn grill_questions(&self, path: &str) -> CommandResult<Vec<Question>> {
        self.with(|space| {
            let page = space.read(path).map_err(message)?;
            if slate_core::grill::parse_round(page.text()).is_none() {
                return Err(format!(
                    "`{}` isn't a grill round (frontmatter `type: grill-round`)",
                    page.path()
                ));
            }
            Ok(slate_core::grill::questions(page.text()))
        })
    }

    /// Answers `question` of the grill round at `path` (no `answer`:
    /// accepts its suggestion); returns the round's questions as they are now.
    pub fn answer_grill(
        &self,
        path: &str,
        question: &str,
        answer: Option<&str>,
        today: Date,
    ) -> CommandResult<Vec<Question>> {
        self.with(|space| {
            let written = space
                .answer_grill(path, question, answer, Author::User, today)
                .map_err(message)?;
            self.wrote(&written);
            Ok(slate_core::grill::questions(written.text()))
        })
    }

    /// Reopens ticked `question` of the grill round at `path` (an answered
    /// round goes back to awaiting you); returns the round's questions.
    pub fn reopen_grill(&self, path: &str, question: &str) -> CommandResult<Vec<Question>> {
        self.with(|space| {
            let written = space
                .reopen_grill(path, question, Author::User)
                .map_err(message)?;
            self.wrote(&written);
            Ok(slate_core::grill::questions(written.text()))
        })
    }

    /// Asks Claude to reword open `question` of the grill round at `path`
    /// (a `rephrase: please` bullet); returns the round's questions.
    pub fn rephrase_grill(&self, path: &str, question: &str) -> CommandResult<Vec<Question>> {
        self.with(|space| {
            let written = space
                .request_rephrase(path, question, Author::User)
                .map_err(message)?;
            self.wrote(&written);
            Ok(slate_core::grill::questions(written.text()))
        })
    }

    /// Adds a Card titled `title`, awaiting you, to the Space's
    /// `<inbox>/cards.md`; returns that Page's path.
    pub fn add_card(&self, title: &str) -> CommandResult<String> {
        self.with(|space| {
            let written = space.add_inbox_card(title, Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }
}

impl WindowSpace<'_> {
    /// Appends a plain task titled `title` to the Space's `todo.md` (made
    /// if missing); returns `todo.md`.
    pub fn add_todo(&self, title: &str) -> CommandResult<String> {
        self.with(|space| {
            let written = space.add_todo(title, Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }

    /// Sets the todo `id` due tomorrow; returns it as it is now.
    pub fn push_todo(&self, id: &str, today: Date) -> CommandResult<Card> {
        self.with(|space| {
            let edited = space
                .push_to_tomorrow(id, Author::User, today)
                .map_err(message)?;
            self.wrote(&edited.written);
            Ok(edited.card)
        })
    }

    /// Deletes the todo `id` (only its line).
    pub fn delete_todo(&self, id: &str) -> CommandResult<()> {
        self.with(|space| {
            let written = space.delete_todo(id, Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(())
        })
    }

    /// Makes an Inbox plan from the todo `id` and ticks the todo, its text
    /// now a link to the plan; returns the plan's path.
    pub fn make_plan(&self, id: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let made = space.make_plan(id, Author::User, today).map_err(message)?;
            self.wrote(&made.plan_written);
            self.wrote(&made.todo_written);
            Ok(made.plan)
        })
    }
}

impl WindowSpace<'_> {
    /// BOARD's sidebar `a`: a ticket titled `title` in the plan in `plan`
    /// (its folder), from the Ticket template; returns its path.
    pub fn add_ticket(&self, plan: &str, title: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let written = space
                .add_ticket(plan, title, Author::User, today)
                .map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }

    /// BOARD's sidebar `g`: the plan's next grill round; returns its path.
    pub fn add_grill_round(&self, plan: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let written = space
                .add_grill_round(plan, Author::User, today)
                .map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }

    /// BOARD's sidebar `s`: the next state of the plan or ticket at `path`;
    /// returns the state.
    pub fn cycle_state(&self, path: &str, today: Date) -> CommandResult<String> {
        self.with(|space| {
            let cycled = space
                .cycle_state(path, Author::User, today)
                .map_err(message)?;
            self.wrote(&cycled.written);
            Ok(cycled.state)
        })
    }
}

/// Every Space's todos: today's, upcoming and done today.
pub fn todos(config: &SpacesConfig, today: Date) -> CommandResult<Vec<TodoList>> {
    load(config)?.todos(today).map_err(message)
}

/// INSIGHTS over every Space, or the one named, for the last `days` days.
pub fn insights(
    config: &SpacesConfig,
    days: u32,
    space: Option<String>,
    today: Date,
) -> CommandResult<Insights> {
    let query = InsightsQuery {
        days,
        space,
        stale_days: DEFAULT_STALE_DAYS,
    };
    load(config)?
        .insights(&query, today, &TimeZone::system())
        .map_err(message)
}

/// Today: every Space's open Cards waiting on someone, by Space.
pub fn today(config: &SpacesConfig, today: Date) -> CommandResult<Vec<SpaceToday>> {
    load(config)?.today(today).map_err(message)
}

/// TODAY as the view shows it: with the in-progress guard from what agent
/// sessions are doing (the presence folder), as the Board has it.
pub fn today_guarded(config: &SpacesConfig, today: Date) -> CommandResult<Vec<SpaceToday>> {
    let activity =
        slate_core::activity::read(&config.presence_dir(), slate_core::presence::now_seconds());
    load(config)?
        .today_guarded(today, &activity)
        .map_err(message)
}

/// A grill round as WRITE's grill form shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GrillRoundView {
    /// `awaiting-you` or `answered` (frontmatter, else inferred).
    pub status: String,
    pub questions: Vec<Question>,
}

/// The grill round in `text`, or `None` when it isn't `type: grill-round`.
pub fn grill_round(text: &str) -> Option<GrillRoundView> {
    slate_core::grill::parse_round(text).map(|r| GrillRoundView {
        status: r.status,
        questions: r.questions,
    })
}
