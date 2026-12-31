//! Asking a server for something over SSH (`crate::ssh`), for "Set up my
//! server" in the app and `slate get --from`.

use slate_core::server::{self, Address, Ask, ServerFiles};
use slate_core::spaces::SpacesConfig;

use crate::ssh::{self, Ssh};

/// The form: who to log in as, on the server whose fingerprint was
/// confirmed. No `Debug`: the password is in it.
#[derive(serde::Deserialize)]
pub struct ServerLogin {
    pub address: String,
    pub user: String,
    pub password: String,
    pub fingerprint: String,
}

/// What slate keeps here for its servers.
pub fn files(config: &SpacesConfig) -> ServerFiles {
    ServerFiles::new(config.dirs().server_dir())
}

/// This computer's name, as `hostname` says it.
pub fn computer() -> String {
    slate_core::platform::command("hostname")
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "computer".to_string())
}

/// Logs in and hands `work` what it needs to ask the server; its server is
/// trusted from then on.
pub fn on_server(
    config: &SpacesConfig,
    login: ServerLogin,
    work: impl FnOnce(&Ask<'_>) -> Result<(), server::ServerError>,
) -> Result<(), String> {
    let at = Address::parse(&login.address).map_err(|e| e.to_string())?;
    let user = login.user.trim().to_string();
    if user.is_empty() {
        return Err("A username on the server is needed".to_string());
    }
    let files = files(config);
    let public_key = files.public_key(ssh::new_key).map_err(|e| e.to_string())?;
    // Confirmed by the user, whatever comes of the rest.
    files
        .trust(&at, &login.fingerprint)
        .map_err(|e| e.to_string())?;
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
    .map_err(|e| e.to_string())
}
