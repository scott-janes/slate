//! Code reviews (`slate_core::code_review`): the Pages waiting for one,
//! what changed in their project's repository, and the review's own Page.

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

    /// The comments and viewed files of the code review of the Page at `path`.
    pub fn code_review_page(&self, path: &str) -> CommandResult<ReviewPage> {
        self.with(|space| space.code_review_page(path).map_err(message))
    }

    /// Changes the code review of the Page at `path`, making its own Page if
    /// it has none.
    pub fn edit_code_review(
        &self,
        path: &str,
        edit: &ReviewEdit,
        today: Date,
    ) -> CommandResult<ReviewPage> {
        self.with(|space| {
            let edited = space
                .edit_code_review(path, edit, Author::User, today)
                .map_err(message)?;
            if let Some(written) = &edited.written {
                self.wrote(written);
            }
            Ok(edited.page)
        })
    }
}
