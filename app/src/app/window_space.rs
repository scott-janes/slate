//! `WindowSpace`: the calling window's Space, through which every Page
//! command reaches slate-core. Every write goes through `wrote`/`removed`
//! so the Space's watcher marks it as slate's own. Pages, links, images
//! and templates here; other areas add their own `impl WindowSpace` blocks.

use super::*;
use slate_core::claude::{ForClaude, SwCommand};

/// A task line after the preview ticked or unticked it.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ToggledTask {
    /// The box is now ticked.
    pub done: bool,
    /// The Page's whole text as written, for the editor to show.
    pub text: String,
}

/// A template as the "New from template" picker lists it.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct TemplateView {
    pub name: String,
    /// `built-in` or `space`.
    pub source: &'static str,
    /// A Space template's Page.
    pub path: Option<String>,
    pub text: String,
}

/// What became of a save.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Saved {
    Saved,
    /// The Page changed on disk since the text the save was based on, so
    /// nothing was written: `disk` is its text now.
    Changed {
        disk: String,
    },
}

/// A window's Space as its commands act on it: the config, the Space's
/// name, and the window's watcher (told of slate's own writes, so they
/// don't come back as outside changes).
pub struct WindowSpace<'a> {
    pub(super) config: &'a SpacesConfig,
    pub(super) space: &'a str,
    pub(super) watcher: Option<&'a Watcher>,
    /// The watcher's outside changes not yet committed (see
    /// `with_uncommitted`), for the review gate; empty unless given.
    pub(super) uncommitted: Vec<Uncommitted>,
    /// How the tickets it builds are claimed (see `claiming`).
    pub(super) claiming: Option<claims::Claiming<'a>>,
    /// The other computers couldn't be asked: they aren't again.
    pub(super) alone: std::cell::Cell<bool>,
}

impl<'a> WindowSpace<'a> {
    pub fn new(config: &'a SpacesConfig, space: &'a str, watcher: Option<&'a Watcher>) -> Self {
        Self {
            config,
            space,
            watcher,
            uncommitted: Vec::new(),
            claiming: None,
            alone: std::cell::Cell::new(false),
        }
    }

    /// The same, knowing the outside changes not committed yet (agents'
    /// writes wait up to two minutes for the auto-commit), so the review
    /// gate holds a Page as soon as REVIEW lists it.
    pub fn with_uncommitted(mut self, uncommitted: Vec<Uncommitted>) -> Self {
        self.uncommitted = uncommitted;
        self
    }

    pub(super) fn with<T>(&self, f: impl FnOnce(&Space) -> CommandResult<T>) -> CommandResult<T> {
        let run = || with_space(self.config, self.space, f);
        match self.watcher {
            Some(watcher) => watcher.during(run),
            None => run(),
        }
    }

    pub(super) fn wrote(&self, written: &slate_core::pages::Written) {
        if let Some(watcher) = self.watcher {
            watcher.wrote(written);
        }
    }

    /// "link it": that one unlinked mention of the Page at `target` becomes a wiki link to it.
    pub fn link_mention(&self, mention: &Mention, target: &str) -> CommandResult<()> {
        self.with(|space| {
            let written = space
                .link_mention(mention, target, Author::User)
                .map_err(message)?;
            self.wrote(&written);
            Ok(())
        })
    }

    pub fn read_page(&self, path: &str) -> CommandResult<String> {
        self.with(|space| Ok(space.read(path).map_err(message)?.text().to_string()))
    }

    /// Writes `text` as the Page at `path`, unless the disk no longer
    /// reads `base`, the text it was made from (see `Saved::Changed`).
    pub fn save_page(&self, path: &str, base: &str, text: &str) -> CommandResult<Saved> {
        self.with(
            |space| match space.write_over(path, base, text, Author::User) {
                Ok(written) => {
                    self.wrote(&written);
                    Ok(Saved::Saved)
                }
                Err(PageError::ChangedOnDisk { disk, .. }) => Ok(Saved::Changed { disk }),
                Err(e) => Err(e.to_string()),
            },
        )
    }

    /// Makes a new, empty Page at `path` (never over one that is there).
    pub fn create_page(&self, path: &str) -> CommandResult<()> {
        self.with(|space| {
            let written = space.create_page(path, "", Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(())
        })
    }

    /// Renames or moves the Page at `from` to `to` (never over a Page); its
    /// pin follows it.
    pub fn move_page(&self, from: &str, to: &str) -> CommandResult<()> {
        self.with(|space| {
            let moved = self
                .config
                .move_page(space, from, to, Author::User)
                .map_err(message)?;
            self.wrote(&moved.written);
            if let Some(watcher) = self.watcher {
                // `from` may be a UID or link: the watcher knows the Page by its path.
                watcher.removed(moved.from.as_str());
            }
            Ok(())
        })
    }

    /// The Space's Harpoon pins, in order.
    pub fn pins(&self) -> CommandResult<Vec<String>> {
        self.with(|space| self.config.pins(space).map_err(message))
    }

    /// Pins the Page at `path` after the others (at most four).
    pub fn pin_page(&self, path: &str) -> CommandResult<Vec<String>> {
        self.with(|space| self.config.pin(space, path).map_err(message))
    }

    /// Replaces the Space's pins (reordered or some removed).
    pub fn set_pins(&self, pins: &[String]) -> CommandResult<Vec<String>> {
        self.with(|space| self.config.set_pins(space, pins).map_err(message))
    }

    /// Deletes the Page at `path`, keeping a copy in the Space's data
    /// folder (`trash/`) first; returns where the copy is.
    pub fn delete_page(&self, path: &str, at: DateTime) -> CommandResult<PathBuf> {
        self.with(|space| {
            let trashed = self.config.trash_page(space, path, at).map_err(message)?;
            if let Some(watcher) = self.watcher {
                watcher.removed(trashed.path.as_str());
            }
            Ok(trashed.copy)
        })
    }

    pub fn create_folder(&self, path: &str) -> CommandResult<()> {
        self.with(|space| space.create_folder(path).map_err(message))
    }

    /// Ticks or unticks the task on 1-based `line` of the Page at `path`,
    /// which must still read `expected` (Cards get their Done date).
    pub fn toggle_task(
        &self,
        path: &str,
        line: usize,
        expected: &str,
        today: Date,
    ) -> CommandResult<ToggledTask> {
        self.with(|space| {
            let toggled = space
                .toggle_task(path, line, expected, Author::User, today)
                .map_err(message)?;
            self.wrote(&toggled.written);
            Ok(ToggledTask {
                done: toggled.done,
                text: toggled.text,
            })
        })
    }

    /// Keeps `text`, the side of a conflict on `path` about to be dropped,
    /// in the Space's data folder; returns where.
    pub fn keep_conflict(&self, path: &str, text: &str, at: DateTime) -> CommandResult<PathBuf> {
        self.with(|space| {
            self.config
                .keep_conflict(space, path, text, at)
                .map_err(message)
        })
    }

    /// The Space's git branch and uncommitted Pages; `None` when it isn't
    /// a git repository.
    pub fn git_state(&self) -> CommandResult<Option<GitState>> {
        self.with(|space| Ok(space.git_state()))
    }
}

/// Links and Copy for agent.
impl WindowSpace<'_> {
    /// "Copy link": gives the Page at `path` a UID if it has none (see
    /// "Page UIDs" in the format doc) and returns `slate://<space>/page/<uid>`.
    pub fn copy_link(&self, path: &str) -> CommandResult<String> {
        self.with(|space| {
            let ensured = space
                .ensure_uid(path, &mut RandomUids, Author::User)
                .map_err(message)?;
            if let Some(written) = &ensured.written {
                self.wrote(written);
            }
            Ok(ensured.link.to_string())
        })
    }

    /// "Copy for agent": the prompt that carries the Page at `path` to its
    /// next step (`slate_core::claude`), or to `step` when given, in the
    /// agent that step runs with. It names the Page by its `slate://` link,
    /// so the Page gets a UID if it has none, as [`Self::copy_link`] does.
    pub fn copy_for_agent(
        &self,
        path: &str,
        step: Option<&str>,
        env: &super::AgentEnv,
    ) -> CommandResult<String> {
        let all = self.config.load_settings().map_err(message)?;
        let (settings, reviews) = (all.agents, all.code_review);
        let next = match step {
            Some(step) => {
                let command =
                    SwCommand::parse(step).ok_or_else(|| format!("no sw step `{step}`"))?;
                let file = self.with(|space| Ok(space.path().join(path)))?;
                ForClaude::new(command, file)
            }
            None => {
                let gated = self.review_gate();
                self.with(|space| space.for_claude_gated(path, &gated).map_err(message))?
            }
        };
        let next = self.with(|space| Ok(space.with_tour(next, &reviews, &settings)))?;
        let prompt = |link: &str| {
            slate_core::agents::prompt_with(
                settings.agent_for_step(next.command.name()),
                &next,
                link,
                &settings,
                &env.home,
                env.sw_plugin.skills().as_deref(),
            )
            .map_err(message)
        };
        // Refused before the Page is given a UID for nothing.
        prompt("")?;
        prompt(&self.copy_link(path)?)
    }

    /// The review gate (slate-core `Space::review_gate`): the specs and
    /// tickets (and their plans) whose next step waits for a review, from
    /// what REVIEW lists, uncommitted changes included when given. The
    /// Board, Run, the run buttons' label and Copy for agent all use it.
    /// A Space that can't be read gates nothing: the command itself then
    /// fails with why.
    pub fn review_gate(&self) -> std::collections::BTreeSet<String> {
        let now = slate_core::presence::now_seconds();
        self.with(|space| Ok(space.review_gate(self.config, now, &self.uncommitted)))
            .unwrap_or_default()
    }

    /// What agent sessions are doing (`slate_core::activity`), from the
    /// presence folder: the in-progress guard reads it.
    pub fn activity(&self) -> Vec<slate_core::activity::Activity> {
        slate_core::activity::read(
            &self.config.presence_dir(),
            slate_core::presence::now_seconds(),
        )
    }

    /// Saves a pasted or dropped image (`data`, base64) of kind `ext` beside
    /// the Page at `path` (`slate_core::assets`); returns its link from the
    /// Page, `assets/<page-slug>-<n>.<ext>`.
    pub fn save_image(&self, path: &str, ext: &str, data: &str) -> CommandResult<String> {
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data.trim())
            .map_err(|e| format!("the pasted image isn't readable: {e}"))?;
        self.with(|space| Ok(space.save_image(path, ext, &bytes).map_err(message)?.link))
    }

    /// The image `link` of the Page at `path` as a `data:` URL, for the
    /// preview (the core keeps it to image files inside the Space).
    pub fn page_image(&self, path: &str, link: &str) -> CommandResult<String> {
        use base64::Engine as _;
        self.with(|space| {
            let image = space.read_image(path, link).map_err(message)?;
            Ok(format!(
                "data:{};base64,{}",
                image.mime,
                base64::engine::general_purpose::STANDARD.encode(&image.bytes)
            ))
        })
    }
}

impl WindowSpace<'_> {
    /// The Space's templates: the built-ins (or their overrides), then its own.
    pub fn templates(&self) -> CommandResult<Vec<TemplateView>> {
        self.with(|space| {
            Ok(space
                .templates()
                .map_err(message)?
                .into_iter()
                .map(|t| TemplateView {
                    name: t.name().to_string(),
                    source: match t.source() {
                        TemplateSource::BuiltIn => "built-in",
                        TemplateSource::Space => "space",
                    },
                    path: t.path().map(str::to_string),
                    text: t.text().to_string(),
                })
                .collect())
        })
    }

    /// A Page titled `title` from template `template`, in the Inbox (or at
    /// `path`: a `.md` path or a folder); returns its path.
    pub fn create_from_template(
        &self,
        template: &str,
        title: &str,
        path: Option<String>,
        today: Date,
    ) -> CommandResult<String> {
        self.with(|space| {
            let new = NewPage {
                template: template.to_string(),
                title: title.to_string(),
                path,
                ..NewPage::default()
            };
            let written = space
                .create_from_template(&new, today, Author::User)
                .map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }

    /// A new Space template `templates/<name>.md`; returns its path.
    pub fn create_template(&self, name: &str) -> CommandResult<String> {
        self.with(|space| {
            let written = space.create_template(name, Author::User).map_err(message)?;
            self.wrote(&written);
            Ok(written.path().to_string())
        })
    }
}
