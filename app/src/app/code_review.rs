//! Code reviews (`slate_core::code_review`): the Pages waiting for one and
//! what changed in their project's repository.

use slate_core::runner::CommandRunner;

use super::*;

impl WindowSpace<'_> {
    /// REVIEW's Code entries.
    pub fn code_reviews(&self) -> CommandResult<Vec<CodeEntry>> {
        self.with(|space| space.code_reviews().map_err(message))
    }

    /// Opens the code review of the Page at `path`; runs git.
    pub fn code_review(&self, path: &str, runner: &dyn CommandRunner) -> CommandResult<CodeReview> {
        self.with(|space| {
            space
                .code_review(path, self.config.home(), runner)
                .map_err(message)
        })
    }
}
