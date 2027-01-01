//! `[code_review]`: how code reviews open for this user, in the same
//! `config.toml` as every setting (`crate::settings`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CodeReviewSettings {
    /// As the review's toggle was last left.
    pub view: CodeView,
}

/// What the change is split into.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CodeView {
    /// The files changed, each with all that changed in it.
    #[default]
    ByFile,
    /// The commits, each with the files it changed.
    ByCommit,
}
