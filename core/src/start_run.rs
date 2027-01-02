//! Starting a run on the computer it was sent to. The computer that starts
//! it sends a prompt with no path in it ([`StartRun::prompt`]), since its
//! own paths mean nothing elsewhere; the agent there asks its `slate mcp`
//! (`start_run`), which waits until the newest ticket is there and says
//! where things are on that computer ([`StartRun::start`]). Nothing here
//! writes a Page.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::claim::Claim;
use crate::claude::SwCommand;
use crate::history::HistoryError;
use crate::links::Link;
use crate::pages::PageError;
use crate::repo_status::Flow;
use crate::settings::History;
use crate::spaces::{Space, Spaces, SpacesConfig};

/// How long a run waits for its ticket to arrive.
pub const ARRIVES_WITHIN: Duration = Duration::from_secs(60);
/// How often it looks whether an app here has brought it in.
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// How often it asks the remote itself.
const SYNC_EVERY: Duration = Duration::from_secs(2);
/// A sync isn't begun with less time than this left.
const SHORTEST_SYNC: Duration = Duration::from_secs(1);

/// A step to start on a Page, as it is sent to another computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StartRun {
    /// `slate://page/<uid>`: whatever the Space is called there.
    pub page: String,
    /// [`SwCommand::name`].
    pub step: String,
    /// The Space's commit the run needs. None: whatever is there will do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The id of the claim the ticket must carry (`crate::claim`). None: a
    /// run that isn't a Build has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim: Option<String>,
}

/// Where a run's things are on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    pub space: String,
    pub folder: PathBuf,
    /// The Page's Space-relative path.
    pub path: String,
    /// The step's `SKILL.md`.
    pub skill: PathBuf,
    /// The skill's argument: the Page's file.
    pub argument: PathBuf,
    /// The slug of the Page's project (else its plan's), if it is in one.
    pub project: Option<String>,
    /// The project's repo folder on this computer, when it is here.
    pub repo: Option<PathBuf>,
    /// The project's base branch, when the Space's `_config.md` names one.
    pub base_branch: Option<String>,
    /// How the project ships, when `_config.md` has it.
    pub flow: Option<Flow>,
    pub version: &'static str,
}

/// Why a run can't start here. Each says to change nothing: the agent that
/// reads it would otherwise try to help.
#[derive(Debug, thiserror::Error)]
#[error("{0} Change nothing: reply with this error and stop.")]
pub struct StartRunError(String);

fn refuse(e: impl std::fmt::Display) -> StartRunError {
    StartRunError(format!("{e}."))
}

/// What stands between a look and the start.
enum Not {
    /// A sync may still bring it.
    Yet(String),
    Ever(String),
}

impl StartRun {
    /// The prompt that starts the run on another computer.
    pub fn prompt(&self) -> String {
        let call = serde_json::to_string(self).unwrap_or_default();
        format!(
            "You are starting a slate step. First call slate's tool `start_run` with\n\
             {call}.\n\
             Then read the skill file it names and follow it with the argument it gives.\n\
             If you have no such tool, or it returns an error, change nothing: reply with the error and stop."
        )
    }

    /// Finds the Page and its step's skill on this computer, once its copy
    /// has [`Self::commit`]: for up to `wait`, or until `stop` says nobody
    /// is waiting any more. It asks a remote only where slate syncs with no
    /// app (`[history] sync_without_app`); elsewhere the app is what brings
    /// the commit in, and this looks at the copy that is here.
    pub fn start(
        &self,
        config: &SpacesConfig,
        wait: Duration,
        stop: impl Fn() -> bool,
    ) -> Result<Started, StartRunError> {
        let step = SwCommand::parse(&self.step).ok_or_else(|| {
            let steps: Vec<&str> = SwCommand::ALL.iter().map(|c| c.name()).collect();
            StartRunError(format!(
                "There is no step `{}`: {}.",
                self.step,
                steps.join(", ")
            ))
        })?;
        let by = Instant::now() + wait;
        let history = config.load_settings().map_err(refuse)?.history;
        let spaces = config.load().map_err(refuse)?;
        let named = Link::parse(&self.page).ok();
        let named = named.as_ref().and_then(Link::space);
        let mut trouble = None;
        let mut synced = false;
        loop {
            let found = self.find(&spaces);
            // Where the Page is, or may come to be.
            let places: Vec<&Space> = match &found {
                Ok((space, _)) => vec![space],
                Err(_) => spaces
                    .list()
                    .iter()
                    .filter(|s| named.is_none_or(|n| n == s.name()))
                    .collect(),
            };
            let asks: Vec<&Space> = places
                .iter()
                .copied()
                .filter(|s| syncs(s, &history))
                .collect();
            // With no commit to look for, one sync is what "newest" means.
            let old = self.commit.is_none() && !synced && !asks.is_empty();
            let not = match found {
                Err(not) => Some(not),
                Ok(_) if old => None,
                Ok((space, path)) => match self.ready(space, &path) {
                    Ok(()) => return self.started(config, space, path, step),
                    Err(not) => Some(not),
                },
            };
            let not = match not {
                Some(Not::Ever(why)) => return Err(StartRunError(why)),
                Some(Not::Yet(why)) => Some(why),
                None => None,
            };
            let over = Instant::now() >= by || stop() || !places.iter().any(|s| s.has_remote());
            if let (Some(why), true) = (&not, over) {
                let hint = match (&trouble, asks.is_empty()) {
                    (Some(trouble), _) => format!(" The last sync said: {trouble}."),
                    (None, true) => {
                        " slate doesn't sync by itself here: open slate and sync the Space."
                            .to_string()
                    }
                    (None, false) => String::new(),
                };
                return Err(StartRunError(format!("{why}{hint}")));
            }
            // Right after a sync it looks; before the next one it rests.
            if synced || asks.is_empty() {
                let rest = if asks.is_empty() {
                    LOOK_EVERY
                } else {
                    SYNC_EVERY
                };
                std::thread::sleep(rest.min(by.saturating_duration_since(Instant::now())));
            }
            for space in &asks {
                let left = by.saturating_duration_since(Instant::now());
                // Too little time to learn anything by.
                if left >= SHORTEST_SYNC || !synced {
                    trouble = space.sync_within(left).err().map(|e| e.to_string());
                }
            }
            synced = true;
        }
    }

    /// The Page, if it is here.
    fn find<'s>(&self, spaces: &'s Spaces) -> Result<(&'s Space, String), Not> {
        let found = match spaces.locate(&self.page, None) {
            Ok((space, path)) => Some((space, path.as_str().to_string())),
            Err(PageError::UidNotFound { .. } | PageError::NotFound { .. }) => None,
            Err(e) => return Err(Not::Ever(format!("{e}."))),
        };
        found
            .filter(|(space, path)| space.path().join(path).is_file())
            .ok_or_else(|| {
                let names: Vec<&str> = spaces.list().iter().map(Space::name).collect();
                Not::Yet(format!(
                    "No Space on this computer has the Page {} (Spaces here: {}). Its Space can be brought here with `slate get`.",
                    self.page,
                    names.join(", ")
                ))
            })
    }

    /// Whether the run can start on the Page at `path` in `space`.
    fn ready(&self, space: &Space, path: &str) -> Result<(), Not> {
        if let Some(commit) = &self.commit {
            let missing = || {
                let short = commit.get(..7).unwrap_or(commit);
                Not::Yet(format!(
                    "The newest notes haven't arrived: `{}` on this computer doesn't have commit {short}.",
                    space.name()
                ))
            };
            match space.has_commit(commit) {
                Ok(true) => {}
                Ok(false) | Err(HistoryError::NotARepo(_)) => return Err(missing()),
                Err(e) => return Err(Not::Ever(format!("{e}."))),
            }
        }
        let Some(claim) = &self.claim else {
            return Ok(());
        };
        let page = space.read(path).map_err(|e| Not::Ever(format!("{e}.")))?;
        match Claim::of(path, page.document()) {
            Some(on) if on.id == *claim => Ok(()),
            Some(on) => Err(Not::Ever(format!(
                "{path} is being built by another run now, on {}.",
                on.computer
            ))),
            None => Err(Not::Ever(format!(
                "{path} is no longer claimed for this run."
            ))),
        }
    }

    fn started(
        &self,
        config: &SpacesConfig,
        space: &Space,
        path: String,
        step: SwCommand,
    ) -> Result<Started, StartRunError> {
        let settings = config.load_settings().map_err(refuse)?;
        let ours = config.dirs().sw_plugin_dir().join("skills");
        let skill = crate::agents::skills_folder(&settings.agents, config.home(), Some(&ours))
            .map(|skills| skills.join(step.name()).join("SKILL.md"))
            .filter(|skill| skill.is_file())
            .ok_or_else(|| {
                StartRunError(format!(
                    "slate's `{}` skill isn't on this computer: run `slate connect` there, or start slate once.",
                    step.name()
                ))
            })?;
        // By slug: the map syncs, so its paths may be another computer's.
        let project = space.project_of(&path).or_else(|| {
            let plan = space.plan_of(&path)?;
            space.project_of(&plan)
        });
        let slug = project.as_deref();
        let repo = slug.and_then(|slug| space.repo_dir(slug, config.home()));
        let (base_branch, flow) = match slug.and_then(|slug| space.project_ships(slug)) {
            Some((base, flow)) => (base, Some(flow)),
            None => (None, None),
        };
        Ok(Started {
            space: space.name().to_string(),
            folder: space.path().to_path_buf(),
            argument: space.path().join(&path),
            path,
            skill,
            project,
            repo,
            base_branch,
            flow,
            version: env!("CARGO_PKG_VERSION"),
        })
    }
}

/// Whether slate itself syncs `space` with no app running.
fn syncs(space: &Space, history: &History) -> bool {
    history.sync_without_app && space.auto_syncs(history)
}
