//! `slate update`: a server's slate replaced with the newest release
//! (`slate_core::update`), and the same from `slate mcp`, once a day and in
//! a process of its own ([`in_background`]). The desktop app updates in its
//! own way (`app/updates.rs`), which is all the command says there.

#[cfg(feature = "desktop")]
use slate_core::spaces::SpacesConfig;

/// `slate update [--check]`; `--auto` is `slate mcp`'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    Install,
    Check,
    Auto,
}

impl Want {
    pub fn parse(args: &[String]) -> Result<Self, String> {
        match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            [] => Ok(Self::Install),
            ["--check"] => Ok(Self::Check),
            ["--auto"] => Ok(Self::Auto),
            _ => Err(format!("not an option: {}", args.join(" "))),
        }
    }
}

#[cfg(feature = "desktop")]
pub fn update(_: &SpacesConfig, _: Want) -> Result<(), String> {
    Err(crate::app::app_install().how().to_string())
}

#[cfg(not(feature = "desktop"))]
pub use server::{in_background, update};

#[cfg(not(feature = "desktop"))]
mod server {
    use std::io::Write;
    use std::process::Stdio;

    use slate_core::runner::SystemRunner;
    use slate_core::spaces::SpacesConfig;
    use slate_core::sw_plugin::SwPlugin;
    use slate_core::update::{
        AutoUpdate, Checked, RELEASES, ServerInstall, Source, UpdateError, Version, auto_due, check,
    };

    use super::Want;

    pub fn update(config: &SpacesConfig, want: Want) -> Result<(), String> {
        if want == Want::Auto {
            auto(config);
            return Ok(());
        }
        let (source, current) = (Source::from_env(), Version::here());
        let runner = SystemRunner::default();
        let release = match check(&source, current, &runner).map_err(|e| e.to_string())? {
            Checked::Newest => {
                println!("slate {current} is the newest");
                return Ok(());
            }
            Checked::Newer(release) => release,
        };
        let new = release.version;
        println!(
            "slate {new} is out (this is {current}). What's new: {}",
            new.page()
        );
        if want == Want::Check {
            println!("`slate update` installs it");
            return Ok(());
        }
        let install = install(config).ok_or_else(by_hand)?;
        println!("Downloading slate {new}");
        install
            .install(&source, &release, &runner)
            .map_err(|e| format!("{e}\nslate {current} is still installed"))?;
        refresh_skills(config, &install);
        println!(
            "Installed slate {new} in {}\nAgent sessions that are running keep slate {current} until they end.",
            install.dir().display()
        );
        Ok(())
    }

    /// The slate this is, if the install script made it.
    fn install(config: &SpacesConfig) -> Option<ServerInstall> {
        ServerInstall::find(config.home(), &std::env::current_exe().ok()?)
    }

    fn by_hand() -> String {
        format!(
            "the install script didn't put this slate here, so it doesn't replace itself. Update it the way you installed it, or see {RELEASES}"
        )
    }

    /// slate's copy of its sw skills, which `slate connect` made and the
    /// agents read, goes with it.
    fn refresh_skills(config: &SpacesConfig, install: &ServerInstall) {
        let copy = config.dirs().sw_plugin_dir();
        if copy.is_dir()
            && let Err(e) = SwPlugin::new(Some(install.dir().join("plugin")), copy).refresh()
        {
            say(&format!(
                "slate: couldn't update the agents' skills ({e}): run `slate connect`"
            ));
        }
    }

    /// A line on stderr, which may be gone: the session that started this
    /// can have ended, and `eprintln!` would panic.
    fn say(line: &str) {
        let _ = writeln!(std::io::stderr(), "{line}");
    }

    /// What `slate mcp` started. Being offline is not worth a word.
    fn auto(config: &SpacesConfig) {
        let Some(install) = install(config) else {
            return;
        };
        match install.auto_update(
            &Source::from_env(),
            config.dirs(),
            Version::here(),
            slate_core::presence::now_seconds(),
            &SystemRunner::default(),
        ) {
            Ok(AutoUpdate::Nothing) | Err(UpdateError::Unreachable { .. }) => {}
            Ok(AutoUpdate::Installed(version)) => {
                refresh_skills(config, &install);
                say(&format!(
                    "slate mcp: installed slate {version}, for the next session"
                ));
            }
            Err(e) => say(&format!("slate mcp: can't update slate: {e}")),
        }
    }

    /// Starts `slate update --auto` when a look for an update is due and
    /// `[updates] install_without_app` is on. A process of its own, in a
    /// group of its own: the session neither waits for it nor ends it, and
    /// its stdout goes nowhere (this one's is the MCP protocol). What it
    /// says goes to stderr, the client's log, while the session lasts.
    pub fn in_background(config: &SpacesConfig) {
        use std::os::unix::process::CommandExt;
        let on = config
            .load_settings()
            .is_ok_and(|s| s.updates.install_without_app);
        let due = on && auto_due(config.dirs(), slate_core::presence::now_seconds());
        let (true, Some(_), Ok(exe)) = (due, install(config), std::env::current_exe()) else {
            return;
        };
        let started = slate_core::platform::command(exe)
            .args(["update", "--auto"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn();
        match started {
            // Waited for on a thread that ends with the session.
            Ok(child) => drop(std::thread::spawn(move || {
                if let Ok(done) = child.wait_with_output() {
                    let _ = std::io::stderr().write_all(&done.stderr);
                }
            })),
            Err(e) => say(&format!("slate mcp: can't look for an update: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_no_options_but_its_own() {
        let parse = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            Want::parse(&args)
        };
        assert_eq!(parse(&[]), Ok(Want::Install));
        assert_eq!(parse(&["--check"]), Ok(Want::Check));
        assert_eq!(
            parse(&["--force"]),
            Err("not an option: --force".to_string())
        );
    }
}
