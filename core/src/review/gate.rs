//! The review gate ([`Space::review_gate`]): the specs and tickets whose
//! next step waits until you have reviewed what changed in them.

use super::{Review, ReviewState, Uncommitted};
use crate::format::Document;
use crate::spaces::{Space, SpacesConfig};

impl Space {
    /// The review gate: the specs and tickets not done with a change REVIEW
    /// lists as pending (as of `now`, with the watcher's `uncommitted` changes), in
    /// projects whose `_config.md` row doesn't say `Review gate: off`, and
    /// the `plan.md` of each one's plan.
    /// Their next step waits until they are reviewed
    /// ([`Space::linked_page_cards_gated`], [`Space::for_claude_gated`]).
    pub fn review_gate(
        &self,
        config: &SpacesConfig,
        now: i64,
        uncommitted: &[Uncommitted],
    ) -> std::collections::BTreeSet<String> {
        let Ok(review) = Review::of(config, self) else {
            return Default::default();
        };
        let map = self.project_map();
        let gated_page = |path: &str| -> bool {
            let text = std::fs::read_to_string(self.path().join(path)).unwrap_or_default();
            let doc = Document::parse(text.as_str());
            let kind = doc.value("type");
            let gated_kind = matches!(kind, Some("spec" | "ticket"))
                || (kind.is_none() && (path.contains("/spec/") || path.contains("/tickets/")));
            // A done one is built: its code was reviewed in the build, and
            // its Outcome waits in REVIEW without holding anything.
            let done = crate::status::read(path, &doc).column == crate::page_cards::Column::Done;
            // So is one waiting for its code review: that review is the gate.
            if !gated_kind || done || self.waits_for_code_review(&map, path, &text) {
                return false;
            }
            let project = path
                .strip_prefix("projects/")
                .and_then(|rest| rest.split('/').next())
                .map(str::to_string)
                .or_else(|| doc.value("project").map(str::to_string));
            project
                .and_then(|slug| crate::repo_status::project_row(&map, &slug))
                .is_none_or(|row| row.review_gate)
        };
        // Only the candidates are diffed (each reads git): a busy week of
        // other changes costs one `git log`.
        let pending: std::collections::BTreeSet<String> = review
            .list_where(now, uncommitted, gated_page)
            .into_iter()
            .filter(|e| e.state == ReviewState::Pending)
            .map(|e| e.path)
            .collect();
        // Their plans wait too: a To do ticket or an approved spec is counted
        // on its plan's card, whose Build or Make tickets would run it.
        let plans: Vec<String> = pending.iter().filter_map(|p| self.plan_md_of(p)).collect();
        pending.into_iter().chain(plans).collect()
    }
}
