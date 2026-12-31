//! "Set up my server" (`slate_core::server`) for the UI: the server's
//! fingerprint to confirm, then a Space uploaded to it, or a missing one
//! brought from it, over `crate::server_login`.

use super::*;
pub use crate::server_login::ServerLogin;
use crate::server_login::{files, on_server};
use crate::ssh;
use slate_core::server::{self, Address};

/// A server's fingerprint now, against the one trusted before.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ServerKey {
    pub fingerprint: String,
    /// `None`: not met before.
    pub trusted: Option<String>,
}

pub fn server_key(config: &SpacesConfig, address: &str) -> CommandResult<ServerKey> {
    let at = Address::parse(address).map_err(message)?;
    Ok(ServerKey {
        fingerprint: ssh::fingerprint(&at)?,
        trusted: files(config).trusted(&at),
    })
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
