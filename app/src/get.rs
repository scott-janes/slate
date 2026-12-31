//! `slate get <space>`: a Space brought to this computer from a terminal,
//! for a machine with no app (a server the agents run on). It comes from
//! slate's own Forgejo on this computer, from the user's server at an
//! address (`crate::server_login`), or from any git remote. The Space then
//! syncs by itself: slate turns auto-sync on for it and, in the slate with
//! no app, syncing by `slate mcp`.

use std::io::{BufRead, BufReader, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use slate_core::runner::Ran;
use slate_core::server::{self, Address, Ask, Shell};
use slate_core::spaces::{Space, SpacesConfig};

use crate::server_login::{self, ServerLogin};
use crate::ssh;

/// Where the Space comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum From {
    /// slate's Forgejo, in this computer's Docker.
    Here,
    /// The user's server, at an SSH address.
    Server(String),
    /// A git remote.
    Git(String),
}

/// What `slate get` was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Want {
    space: String,
    from: From,
    user: Option<String>,
    to: Option<PathBuf>,
}

impl Want {
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let (mut space, mut from, mut user, mut to) = (None, From::Here, None, None);
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = || {
                args.next()
                    .filter(|v| !v.starts_with("--"))
                    .cloned()
                    .ok_or_else(|| format!("{arg} needs a value"))
            };
            match arg.as_str() {
                "--from" => {
                    let place = value()?;
                    // `git@host:path` is git's own way to write a remote;
                    // `me@host:2022` is a login and a port.
                    let path = place
                        .split_once('@')
                        .and_then(|(_, at)| at.rsplit_once(':'));
                    let git =
                        place.contains('/') || path.is_some_and(|(_, p)| p.parse::<u16>().is_err());
                    from = if git {
                        From::Git(place)
                    } else {
                        From::Server(place)
                    };
                }
                "--user" => user = Some(value()?),
                "--to" => to = Some(PathBuf::from(value()?)),
                other if other.starts_with('-') => return Err(format!("unknown option {other}")),
                _ if space.is_some() => return Err("give one Space name".to_string()),
                name => space = Some(name.to_string()),
            }
        }
        if let From::Server(place) = &from
            && let Some((name, host)) = place.split_once('@')
        {
            user = user.or_else(|| Some(name.to_string()));
            from = From::Server(host.to_string());
        }
        Ok(Self {
            space: space.ok_or("give the Space's name")?,
            from,
            user,
            to,
        })
    }
}

/// Whoever is asked and told: the terminal, or a test.
pub trait Asked {
    fn say(&mut self, line: &str);
    fn yes(&mut self, question: &str) -> Result<bool, String>;
    /// Typed unseen; empty for none.
    fn password(&mut self, question: &str) -> Result<String, String>;
}

/// The terminal `slate get` runs in.
pub struct Tty;

impl Asked for Tty {
    fn say(&mut self, line: &str) {
        println!("{line}");
    }

    fn yes(&mut self, question: &str) -> Result<bool, String> {
        if !std::io::stdin().is_terminal() {
            return Err(format!(
                "{question} Run this in a terminal, where you can answer"
            ));
        }
        print!("{question} [y/N] ");
        std::io::stdout().flush().map_err(|e| e.to_string())?;
        let mut answer = String::new();
        std::io::stdin()
            .read_line(&mut answer)
            .map_err(|e| e.to_string())?;
        Ok(matches!(
            answer.trim().to_ascii_lowercase().as_str(),
            "y" | "yes"
        ))
    }

    fn password(&mut self, question: &str) -> Result<String, String> {
        rpassword::prompt_password(question).map_err(|e| format!("can't ask for the password: {e}"))
    }
}

/// Brings the Space here, adds it and turns its syncing on. A Space that is
/// here already only has its syncing turned on.
pub fn get(config: &SpacesConfig, want: &Want, asked: &mut dyn Asked) -> Result<(), String> {
    let name = want.space.as_str();
    let text = |e: &dyn std::fmt::Display| e.to_string();
    let spaces = config.load().map_err(|e| text(&e))?;
    let known = spaces.get(Some(name)).ok();
    if let Some(space) = known.filter(|s| s.exists()) {
        asked.say(&format!(
            "{name} is already here, in {}",
            space.path().display()
        ));
        if space.has_remote() {
            return sync_by_itself(config, name, asked);
        }
        return Err(format!(
            "{name} has no remote to sync with. To have the server's notes instead, move its folder away, then run this again"
        ));
    }
    let folder = match (&want.to, known) {
        (Some(to), _) => std::path::absolute(to).map_err(|e| text(&e))?,
        (None, Some(space)) => space.path().to_path_buf(),
        (None, None) => config.home().join(name),
    };
    // A Space the config lists comes back to its folder; any other is new.
    let new = config.check_space_here(name, &folder);
    let listed = new.is_err() && known.is_some_and(|s| s.path() == folder);
    if !listed {
        new.map_err(|e| text(&e))?;
    }
    fetch(config, want, &folder, asked)?;
    if !listed {
        config.add_space_here(name, &folder).map_err(|e| text(&e))?;
    }
    asked.say(&format!("{name} is in {}", folder.display()));
    sync_by_itself(config, name, asked)?;
    asked.say("Next, give it to the agents here: slate connect");
    Ok(())
}

fn fetch(
    config: &SpacesConfig,
    want: &Want,
    folder: &Path,
    asked: &mut dyn Asked,
) -> Result<(), String> {
    let name = want.space.as_str();
    match &want.from {
        From::Git(url) => {
            asked.say(&format!("Getting your notes from {url}"));
            Space::clone_into(folder, url).map_err(|e| e.to_string())
        }
        From::Here => {
            let files = server_login::files(config);
            let public_key = files.public_key(ssh::new_key).map_err(|e| e.to_string())?;
            let ask = Ask {
                // By this name it works with no network.
                at: &Address::parse("localhost").map_err(|e| e.to_string())?,
                shell: &Here,
                files: &files,
                public_key: &public_key,
                computer: &server_login::computer(),
            };
            server::get(folder, name, &ask, &mut |s| asked.say(s)).map_err(|e| {
                format!("{e}\nThat was this computer. If your server is another one: slate get {name} --from <its address>")
            })
        }
        From::Server(address) => {
            let login = log_in(config, address, want.user.as_deref(), asked)?;
            server_login::on_server(config, login, |ask| {
                server::get(folder, name, ask, &mut |s| asked.say(s))
            })
        }
    }
}

/// Asks for the login on the server at `address`, whose fingerprint the user
/// confirms unless they did before.
fn log_in(
    config: &SpacesConfig,
    address: &str,
    user: Option<&str>,
    asked: &mut dyn Asked,
) -> Result<ServerLogin, String> {
    let at = Address::parse(address).map_err(|e| e.to_string())?;
    let user = user
        .map(str::to_string)
        .or_else(|| std::env::var("USER").ok())
        .filter(|u| !u.is_empty())
        .ok_or("say who to log in as: --user <name>")?;
    let fingerprint = ssh::fingerprint(&at)?;
    let trusted = server_login::files(config).trusted(&at);
    if trusted.as_deref() != Some(&fingerprint) {
        let changed = match trusted {
            Some(_) => " This isn't the fingerprint it had before: go on only if you know why.",
            None => "",
        };
        if !asked.yes(&format!(
            "{at} shows the fingerprint {fingerprint}.{changed} Is it your server?"
        ))? {
            return Err("nothing was sent to the server".to_string());
        }
    }
    let password = asked.password(&format!(
        "Password of {user} on {at} (used once, not saved; empty for your SSH key): "
    ))?;
    Ok(ServerLogin {
        address: address.to_string(),
        user,
        password,
        fingerprint,
    })
}

/// Auto-sync on for the Space `name`, run by `slate mcp` when this slate has
/// no app to do it.
fn sync_by_itself(config: &SpacesConfig, name: &str, asked: &mut dyn Asked) -> Result<(), String> {
    let mut settings = config.load_settings().map_err(|e| e.to_string())?;
    let history = &mut settings.history;
    if !history.auto_sync(name) {
        history.auto_sync_spaces.push(name.to_string());
    }
    if !cfg!(feature = "desktop") {
        history.sync_without_app = true;
    }
    config.save_settings(&settings).map_err(|e| e.to_string())?;
    asked.say(if cfg!(feature = "desktop") {
        "It syncs by itself while slate is open"
    } else {
        "It syncs by itself while an agent uses slate"
    });
    Ok(())
}

/// This computer's own `sh`.
struct Here;

impl Shell for Here {
    fn run(&self, script: &str, line: &mut dyn FnMut(&str)) -> Result<Ran, String> {
        let failed = |e: std::io::Error| format!("can't run sh: {e}");
        let mut child = slate_core::platform::command("sh")
            .arg("-s")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let (stdin, stdout, stderr) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let mut out = String::new();
        let err = std::thread::scope(|scope| {
            scope.spawn(move || {
                // A script that stops early closes this: its answer says why.
                stdin.map(|mut to| to.write_all(script.as_bytes()))
            });
            let err = scope.spawn(move || {
                let mut said = Vec::new();
                if let Some(mut from) = stderr {
                    let _ = from.read_to_end(&mut said);
                }
                String::from_utf8_lossy(&said).into_owned()
            });
            for said in stdout
                .map(BufReader::new)
                .into_iter()
                .flat_map(|o| o.lines().map_while(Result::ok))
            {
                line(&said);
                out.push_str(&said);
                out.push('\n');
            }
            err.join().unwrap_or_default()
        });
        let status = child.wait().map_err(failed)?;
        Ok(Ran {
            code: status.code().unwrap_or(-1),
            stdout: out,
            stderr: err,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &str) -> Result<Want, String> {
        let args: Vec<String> = args.split_whitespace().map(str::to_string).collect();
        Want::parse(&args)
    }

    fn from(args: &str) -> From {
        parse(args).unwrap().from
    }

    #[test]
    fn where_a_space_comes_from() {
        assert_eq!(from("chalk"), From::Here);
        assert_eq!(from("chalk --from nas"), From::Server("nas".into()));
        assert_eq!(
            from("chalk --from 10.0.0.5:2022"),
            From::Server("10.0.0.5:2022".into())
        );
        for url in [
            "ssh://git@nas:2222/slate/chalk.git",
            "https://example.com/me/chalk.git",
            "git@example.com:me/chalk.git",
            "git@example.com:chalk.git",
            "/srv/git/chalk.git",
        ] {
            assert_eq!(
                from(&format!("chalk --from {url}")),
                From::Git(url.to_string())
            );
        }
    }

    #[test]
    fn the_login_can_be_in_the_address() {
        let want = parse("chalk --from me@nas").unwrap();
        assert_eq!(want.from, From::Server("nas".into()));
        assert_eq!(want.user.as_deref(), Some("me"));

        let want = parse("chalk --from me@nas:2022").unwrap();
        assert_eq!(want.from, From::Server("nas:2022".into()));

        let want = parse("chalk --from nas --user you --to /srv/chalk").unwrap();
        assert_eq!(want.user.as_deref(), Some("you"));
        assert_eq!(want.to, Some(PathBuf::from("/srv/chalk")));
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        assert_eq!(parse("").unwrap_err(), "give the Space's name");
        assert_eq!(parse("a b").unwrap_err(), "give one Space name");
        assert_eq!(parse("a --from").unwrap_err(), "--from needs a value");
        assert_eq!(
            parse("a --from --user me").unwrap_err(),
            "--from needs a value"
        );
        assert_eq!(parse("a --force").unwrap_err(), "unknown option --force");
    }
}
