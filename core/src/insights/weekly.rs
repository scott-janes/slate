//! The weekly review page (`reviews/weekly/<YYYY>-W<NN>.md`).

use std::collections::HashSet;

use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::history::By;
use crate::page_cards::PageCard;
use crate::pages::{Author, PageError};
use crate::spaces::Space;

use super::gather::*;
use super::*;

impl Space {
    /// Where this week's review page goes (`reviews/weekly/<YYYY>-W<NN>.md`,
    /// the ISO week holding `today`) and what slate writes there: the
    /// week's Cards done, grill rounds answered, Pages created and Claude's
    /// and your changes.
    pub fn weekly_review_page(
        &self,
        today: Date,
        tz: &TimeZone,
    ) -> Result<(String, String), InsightsError> {
        let monday = monday_of(today);
        let sunday = monday.saturating_add(days(6));
        let week = today.iso_week_date();
        let name = format!("{:04}-W{:02}", week.year(), week.week());
        let path = format!("reviews/weekly/{name}.md");
        let g = self.gather(monday, today)?;
        let link = |path: &str, title: Option<&str>| {
            let target = path.strip_suffix(".md").unwrap_or(path);
            match title {
                Some(t) => format!("[[{target}|{t}]]"),
                None => format!("[[{target}]]"),
            }
        };
        let list = |rows: Vec<String>| {
            if rows.is_empty() {
                "- None.\n".to_string()
            } else {
                rows.iter().map(|r| format!("- {r}\n")).collect()
            }
        };

        let mut done: Vec<&Work> = g
            .work
            .iter()
            .filter(|w| !w.grill && w.done_in(monday, sunday))
            .collect();
        done.sort_by_key(|w| std::cmp::Reverse(w.done_date));
        let done_rows: Vec<String> = done
            .iter()
            .map(|w| {
                let day = w.done_date.map(weekday_label).unwrap_or_default();
                format!("{} · {day}", link(&w.path, Some(&w.title)))
            })
            .collect();

        let mut rounds: Vec<&PageCard> = g
            .cards
            .iter()
            .filter(|c| {
                c.kind.as_deref() == Some("grill")
                    && c.done()
                    && c.done_date.is_some_and(|d| d >= monday && d <= sunday)
            })
            .collect();
        rounds.sort_by_key(|c| std::cmp::Reverse(c.done_date));
        let round_rows: Vec<String> = rounds
            .iter()
            .map(|c| {
                let (questions, accepted) = self.round_counts(&c.path);
                let s = if questions == 1 { "" } else { "s" };
                let a = if accepted == 1 { "" } else { "s" };
                format!(
                    "{} · {questions} question{s}, {accepted} suggestion{a} accepted",
                    link(&c.path, Some(&c.title))
                )
            })
            .collect();

        let in_week =
            |c: &&LogCommit| date_of(c.time, tz).is_some_and(|d| d >= monday && d <= sunday);
        let mut created: Vec<String> = g
            .log
            .iter()
            .filter(in_week)
            .flat_map(|c| c.created.iter().cloned())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        created.sort();
        let created_rows: Vec<String> = created.iter().map(|p| link(p, None)).collect();

        let tally = |by: By| {
            let commits: Vec<&LogCommit> = g
                .log
                .iter()
                .filter(in_week)
                .filter(|c| c.by == by)
                .collect();
            let lines: usize = commits.iter().flat_map(|c| &c.files).map(|(_, n)| n).sum();
            let n = commits.len();
            let ls = if lines == 1 { "" } else { "s" };
            let cs = if n == 1 { "" } else { "s" };
            format!("{lines} line{ls} in {n} commit{cs}")
        };

        let range = format!(
            "{} – {}, {}",
            weekday_label(monday),
            weekday_label(sunday),
            sunday.year()
        );
        let text = format!(
            "---\ntype: review\nreview: weekly\nweek: {name}\ncreated: {today}\n---\n\
             # Weekly review: {name}\n\n\
             {range} in `{space}`. slate wrote this from Done dates, grill rounds and History; \
             edit it as you like. `/sw:retro` reads it.\n\n\
             ## Done ({nd})\n\n{done}\n\
             ## Grill rounds answered ({nr})\n\n{rounds}\n\
             ## Pages created ({nc})\n\n{created}\n\
             ## Claude vs you\n\n- Claude: {claude}\n- You: {you}\n\n\
             ## Notes\n\n- \n",
            space = self.name(),
            nd = done_rows.len(),
            done = list(done_rows),
            nr = round_rows.len(),
            rounds = list(round_rows),
            nc = created_rows.len(),
            created = list(created_rows),
            claude = tally(By::Claude),
            you = tally(By::You),
        );
        Ok((path, text))
    }

    /// Writes this week's review page ([`Space::weekly_review_page`]) unless
    /// it is there already: it is never written over, so what you added
    /// stays. Either way, says where it is.
    pub fn write_weekly_review(
        &self,
        today: Date,
        tz: &TimeZone,
    ) -> Result<WeeklyReview, InsightsError> {
        let (path, text) = self.weekly_review_page(today, tz)?;
        if self.path().join(&path).exists() {
            return Ok(WeeklyReview {
                path,
                created: false,
                written: None,
            });
        }
        match self.create_page(&path, &text, Author::User) {
            Ok(written) => Ok(WeeklyReview {
                path,
                created: true,
                written: Some(written),
            }),
            Err(PageError::PageExists { .. }) => Ok(WeeklyReview {
                path,
                created: false,
                written: None,
            }),
            Err(e) => Err(e.into()),
        }
    }
}
