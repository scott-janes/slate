//! "Set up my server" (`slate_core::server`) for the UI: the server's
//! fingerprint to confirm, then a Space uploaded to it, or a missing one
//! brought from it, over `crate::ssh`.

use super::*;
use crate::ssh::{self, Ssh};
use slate_core::server::{self, Address, Ask, ServerFiles};

/// The form: who to log in as, on the server whose fingerprint was
/// confirmed. No `Debug`: the password is in it.
#[derive(serde::Deserialize)]
pub struct ServerLogin {
    pub address: String,
    pub user: String,
    pub password: String,
    pub fingerprint: String,
}

/// A server's fingerprint now, against the one trusted before.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ServerKey {
    pub fingerprint: String,
    /// `None`: not met before.
    pub trusted: Option<String>,
}

fn files(config: &SpacesConfig) -> ServerFiles {
    ServerFiles::new(config.dirs().server_dir())
}

pub fn server_key(config: &SpacesConfig, address: &str) -> CommandResult<ServerKey> {
    let at = Address::parse(address).map_err(message)?;
    Ok(ServerKey {
        fingerprint: ssh::fingerprint(&at)?,
        trusted: files(config).trusted(&at),
    })
}

/// This computer's name, as `hostname` says it.
fn computer() -> String {
    slate_core::platform::command("hostname")
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "computer".to_string())
}

/// Logs in and hands `work` what it needs to ask the server; its server is
/// trusted from then on.
fn on_server(
    config: &SpacesConfig,
    login: ServerLogin,
    work: impl FnOnce(&Ask<'_>) -> Result<(), server::ServerError>,
) -> CommandResult<()> {
    let at = Address::parse(&login.address).map_err(message)?;
    let user = login.user.trim().to_string();
    if user.is_empty() {
        return Err("A username on the server is needed".to_string());
    }
    let files = files(config);
    let public_key = files.public_key(ssh::new_key).map_err(message)?;
    // Confirmed by the user, whatever comes of the rest.
    files.trust(&at, &login.fingerprint).map_err(message)?;
    let shell = Ssh {
        at: at.clone(),
        user,
        password: login.password,
        fingerprint: login.fingerprint,
        home: config.home().to_path_buf(),
    };
    work(&Ask {
        at: &at,
        shell: &shell,
        files: &files,
        public_key: &public_key,
        computer: &computer(),
    })
    .map_err(message)
}

/// Sets the server up and uploads the Space `name`, no sync of it running.
pub fn upload_to_server(
    config: &SpacesConfig,
    syncs: &Syncs,
    name: &str,
    login: ServerLogin,
    open_web: bool,
    step: &mut dyn FnMut(&str),
) -> CommandResult<()> {
    with_space(config, name, |space| {
        syncs.alone(name, || {
            on_server(config, login, |ask| {
                server::upload(space, ask, open_web, step)
            })
        })
    })
}

/// Brings what the server calls `from` to `folder` and adds it as the new
/// Space `name`. The name is checked first, as in `clone_space`.
pub fn get_new_from_server(
    config: &SpacesConfig,
    name: &str,
    folder: &std::path::Path,
    from: &str,
    login: ServerLogin,
    step: &mut dyn FnMut(&str),
) -> CommandResult<Vec<SpaceInfo>> {
    config.check_new_space(name, folder).map_err(message)?;
    on_server(config, login, |ask| server::get(folder, from, ask, step))?;
    add_space(config, name, &folder.display().to_string())
}

/// Brings what the server calls `from` as the Space `name`'s folder, which
/// isn't there yet.
pub fn get_from_server(
    config: &SpacesConfig,
    name: &str,
    from: &str,
    login: ServerLogin,
    step: &mut dyn FnMut(&str),
) -> CommandResult<()> {
    with_space(config, name, |space| {
        on_server(config, login, |ask| {
            server::get(space.path(), from, ask, step)
        })
    })
}
