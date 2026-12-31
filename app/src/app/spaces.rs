//! The configured Spaces as the app lists and shows them: a window's
//! Space (`space`), the switcher's list, adding and creating one.

use super::*;

/// A window's Space as the file tree shows it.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct SpaceView {
    pub name: String,
    /// The Space's folder.
    pub path: PathBuf,
    /// Whether the folder is there; if not, the UI offers to create it.
    pub exists: bool,
    pub pages: Vec<String>,
    /// Every folder, empty ones included (the sidebar shows them).
    pub folders: Vec<String>,
    /// The private projects' folders (`projects/<name>`).
    pub private: Vec<String>,
    /// The Page to open: the one the window had open last session.
    pub page: Option<String>,
    /// The window's app mode (kept in the session).
    pub mode: AppMode,
}

/// A configured Space, for the switcher and Settings.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct SpaceInfo {
    pub name: String,
    pub path: PathBuf,
    pub default: bool,
    pub mcp: McpAccess,
    pub exists: bool,
}

/// The Space `name` and its Pages (none if its folder is missing), for a
/// window with `page` open in `mode`.
pub fn space(
    config: &SpacesConfig,
    name: &str,
    page: Option<&str>,
    mode: AppMode,
) -> CommandResult<SpaceView> {
    with_space(config, name, |space| {
        let exists = space.exists();
        Ok(SpaceView {
            name: space.name().to_string(),
            path: space.path().to_path_buf(),
            exists,
            pages: if exists {
                space.pages().map_err(message)?
            } else {
                Vec::new()
            },
            folders: if exists {
                space.folders().map_err(message)?
            } else {
                Vec::new()
            },
            private: space.private_folders(),
            page: page.map(str::to_string),
            mode,
        })
    })
}

pub fn spaces(config: &SpacesConfig) -> CommandResult<Vec<SpaceInfo>> {
    Ok(infos(&load(config)?))
}

pub(super) fn infos(spaces: &Spaces) -> Vec<SpaceInfo> {
    spaces
        .list()
        .iter()
        .map(|s| SpaceInfo {
            name: s.name().to_string(),
            path: s.path().to_path_buf(),
            default: s.is_default(),
            mcp: s.mcp_access(),
            exists: s.exists(),
        })
        .collect()
}

/// Adds the folder `path` as the Space `name`, saved to the config.
pub fn add_space(config: &SpacesConfig, name: &str, path: &str) -> CommandResult<Vec<SpaceInfo>> {
    let spaces = config
        .add_space(name, std::path::Path::new(path))
        .map_err(message)?;
    Ok(infos(&spaces))
}

/// Creates the Space `name`'s folder and `git init`s it.
pub fn create_space(config: &SpacesConfig, name: &str) -> CommandResult<()> {
    with_space(config, name, |space| space.create().map_err(message))
}

/// Clones `url` into the Space `name`'s folder, which isn't there yet (a new
/// machine, a Space that lives on a remote).
pub fn clone_missing_space(config: &SpacesConfig, name: &str, url: &str) -> CommandResult<()> {
    with_space(config, name, |space| {
        Space::clone_into(space.path(), url).map_err(message)
    })
}

pub fn set_mcp_access(
    config: &SpacesConfig,
    name: &str,
    access: McpAccess,
) -> CommandResult<Vec<SpaceInfo>> {
    Ok(infos(
        &config.set_mcp_access(name, access).map_err(message)?,
    ))
}
