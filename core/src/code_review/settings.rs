//! `[code_review]`: how code reviews open for this user, in the same
//! `config.toml` as every setting (`crate::settings`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::lsp::ServerSettings;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CodeReviewSettings {
    /// As the review's toggle was last left.
    pub view: CodeView,
    /// The style a review opens in.
    pub open_in: OpenIn,
    /// The style last switched to: what `open_in` goes by when it is `last`.
    pub last_style: ReviewStyle,
    /// A change of more than `large` lines, added and removed, opens in the
    /// Tour whatever `open_in` says.
    pub large_in_tour: bool,
    pub large: u32,
    /// Builds are asked for a tour (`Space::with_tour`).
    pub tour: bool,
    /// `[code_review.servers.<name>]`: what the user changed about a language
    /// server, by its name in the table (`crate::lsp`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub servers: BTreeMap<String, ServerSettings>,
}

impl Default for CodeReviewSettings {
    fn default() -> Self {
        Self {
            view: CodeView::default(),
            open_in: OpenIn::default(),
            last_style: ReviewStyle::default(),
            large_in_tour: true,
            large: 300,
            tour: true,
            servers: BTreeMap::new(),
        }
    }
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

/// "Open reviews in". A value slate doesn't know is the default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpenIn {
    Diff,
    Tour,
    /// The style last used.
    Last,
    #[default]
    #[serde(other)]
    Hunks,
}

/// How a review shows the change. A value slate doesn't know is the default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewStyle {
    /// The files, each with its diff.
    Diff,
    /// The steps the build wrote.
    Tour,
    /// One change at a time.
    #[default]
    #[serde(other)]
    Hunks,
}
