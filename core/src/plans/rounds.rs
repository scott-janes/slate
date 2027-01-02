//! A grill round made from its questions ("Making a round from its
//! questions" in `docs/space-format/grill-rounds.md`): slate finds where it
//! goes, numbers it and writes it in the form `grill` reads back.

use super::{PlanError, one_line, prefix};
use crate::board::heading;
use crate::pages::{Author, PageError, Written};
use crate::spaces::Space;

/// A question to ask.
#[derive(Debug, Clone, Default)]
pub struct NewQuestion {
    pub question: String,
    pub suggestion: Option<String>,
    pub options: Vec<String>,
    pub why: Option<String>,
}

/// A round to make.
#[derive(Debug, Clone, Default)]
pub struct NewRound {
    /// What the questions are about: a plan (see [`Space::find_plan`]) or a Page.
    pub about: String,
    /// The sw skill asking (`spec`, `triage`, …); `None` or `grill` for the grill.
    pub skill: Option<String>,
    /// In the heading; the plan's or Page's title when `None`.
    pub title: Option<String>,
    /// Text above the questions.
    pub intro: Option<String>,
    pub questions: Vec<NewQuestion>,
}

#[derive(Debug, Clone)]
pub struct MadeRound {
    pub round: u32,
    pub written: Written,
}

#[derive(Debug, thiserror::Error)]
pub enum RoundError {
    #[error(transparent)]
    Plan(#[from] PlanError),
    #[error(transparent)]
    Page(#[from] PageError),
    #[error("no questions given")]
    None,
    #[error("question {position} is empty")]
    Empty { position: usize },
    #[error("the intro has a task line, which would read as a question; ask it as one")]
    TaskInIntro,
    #[error("`{skill}` isn't a skill's name, e.g. `triage`")]
    BadSkill { skill: String },
    #[error("`{page}` isn't a plan, so give `skill`: the one its answers go back to")]
    NoSkill { page: String },
}

impl Space {
    /// Makes the next grill round about `new.about`, its questions open.
    pub fn create_grill_round(&self, new: &NewRound, by: Author) -> Result<MadeRound, RoundError> {
        let skill = new.skill.as_deref().map(str::trim);
        let skill = skill.filter(|s| !s.is_empty() && *s != "grill");
        if let Some(skill) = skill
            && !skill.chars().all(|c| c.is_ascii_lowercase() || c == '-')
        {
            return Err(RoundError::BadSkill {
                skill: skill.to_string(),
            });
        }
        // The plan the round belongs to, if any, and the Page it is about.
        let (plan, page) = match self.find_plan(&new.about) {
            Ok(plan) => {
                let page = self.read(&plan.path)?;
                (Some(plan), page)
            }
            Err(PlanError::NoPlan { plan: about }) => {
                let page = match self.read(&new.about) {
                    Err(PageError::NotFound { .. }) => {
                        return Err(PlanError::NoPlan { plan: about }.into());
                    }
                    read => read?,
                };
                let plan = self.plan_md_of(page.path());
                let plan = plan.map(|p| self.find_plan(&p)).transpose()?;
                (plan, page)
            }
            Err(e) => return Err(e.into()),
        };
        let about_plan = plan.as_ref().is_some_and(|p| p.path == page.path());
        if skill.is_none() && !about_plan {
            return Err(RoundError::NoSkill {
                page: page.path().to_string(),
            });
        }

        let (folder, name) = page.name().rsplit_once('/').unwrap_or(("", page.name()));
        let grill = match &plan {
            Some(plan) => format!("{}grill", prefix(plan)),
            None if folder.is_empty() => format!("grill/{name}"),
            None => format!("{folder}/grill/{name}"),
        };
        let round = self.next_round(&grill);
        let title = new.title.as_deref().map(one_line).filter(|t| !t.is_empty());
        let title = title
            .or_else(|| heading(page.document()))
            .unwrap_or_else(|| name.to_string());

        let mut text = String::from("---\ntype: grill-round\n");
        let mut key = |name: &str, value: &str| {
            if !value.is_empty() {
                text.push_str(&format!("{name}: {value}\n"));
            }
        };
        key("project", &self.project_of(page.path()).unwrap_or_default());
        if let Some(plan) = &plan {
            key("plan", plan.folder.rsplit('/').next().unwrap_or_default());
        }
        key("round", &round.to_string());
        if let Some(skill) = skill {
            key("page", page.path());
            key("skill", skill);
        }
        key("status", "awaiting-you");
        text.push_str(&format!(
            "---\n# Grill — round {round} ({title})\n\n\
             Answer here: tick to accept the suggestion, or type your own on the\n\
             `answer:` line first, then tick.\n\n"
        ));
        let intro = new.intro.as_deref().map(str::trim).unwrap_or_default();
        if !intro.is_empty() {
            text.push_str(&format!("{intro}\n\n"));
            if !crate::grill::questions(&text).is_empty() {
                return Err(RoundError::TaskInIntro);
            }
        }
        text.push_str(&questions(&new.questions)?);

        let path = format!("{grill}/round-{round:02}.md");
        let written = self.create_page(&path, &text, by)?;
        Ok(MadeRound { round, written })
    }
}

fn questions(questions: &[NewQuestion]) -> Result<String, RoundError> {
    if questions.is_empty() {
        return Err(RoundError::None);
    }
    let mut text = String::new();
    for (i, q) in questions.iter().enumerate() {
        let position = i + 1;
        let question = one_line(&q.question);
        let question = bare(&question);
        if question.is_empty() {
            return Err(RoundError::Empty { position });
        }
        text.push_str(&format!("* [ ] **Q{position} — {question}**\n"));
        let mut bullet = |name: &str, value: &str| {
            let value = one_line(value);
            if !value.is_empty() {
                text.push_str(&format!("  * {name}: {value}\n"));
            }
        };
        bullet("options", &q.options.join(" · "));
        bullet("why", q.why.as_deref().unwrap_or_default());
        bullet("suggestion", q.suggestion.as_deref().unwrap_or_default());
        text.push_str("  * answer:\n");
    }
    Ok(text)
}

/// A question without the bold and the `Q1 —` an agent may have given it.
fn bare(question: &str) -> &str {
    let text = match question.strip_prefix("**") {
        Some(rest) => rest.strip_suffix("**").unwrap_or(question),
        None => question,
    };
    let numbered = text.strip_prefix('Q').and_then(|rest| {
        let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        [" — ", " - ", ": "]
            .iter()
            .find_map(|s| rest.strip_prefix(s))
    });
    numbered.unwrap_or(text).trim()
}
