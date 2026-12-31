//! Many objects of a Space's repository read by one `git cat-file --batch`
//! instead of a git each: Pages at a revision ([`Space::pages_at`]), and
//! blobs and commits by their id ([`Space::read_objects`]).

use std::io::{BufRead, Read, Write};

use super::private::PrivateRepo;
use super::{HistoryError, git_cmd, git_ok};
use crate::pages::PagePath;
use crate::spaces::Space;

/// What to read of the repository a Page is in.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Spec {
    /// The Page at a revision (`HEAD`, a hash, `<hash>^`).
    At(String),
    /// The object with this full id.
    Id(String),
}

/// An object as git has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Object {
    /// `blob`, `commit`, …
    pub kind: String,
    pub text: String,
}

impl Space {
    /// [`Space::page_at`] for many Pages at once: the text of each
    /// `(path, rev)` (`None` where it didn't exist).
    pub fn pages_at(
        &self,
        wanted: &[(String, String)],
    ) -> Result<Vec<Option<String>>, HistoryError> {
        let wanted: Vec<(String, Spec)> = wanted
            .iter()
            .map(|(path, rev)| (path.clone(), Spec::At(rev.clone())))
            .collect();
        let read = self.read_objects(&wanted)?;
        // A folder (a tree) holds no Page.
        Ok(read
            .into_iter()
            .map(|o| o.filter(|o| o.kind == "blob").map(|o| o.text))
            .collect())
    }

    /// Each `(path, spec)`: `spec` in the repository the Page at `path` is
    /// in, `None` where there is no such thing. One git for each repository.
    pub(crate) fn read_objects(
        &self,
        wanted: &[(String, Spec)],
    ) -> Result<Vec<Option<Object>>, HistoryError> {
        let mut found: Vec<Option<Object>> = vec![None; wanted.len()];
        let mut own: Vec<(usize, &str)> = Vec::new();
        let mut private: Vec<(PrivateRepo, Vec<(usize, &str)>)> = Vec::new();
        for (at, (path, spec)) in wanted.iter().enumerate() {
            if matches!(spec, Spec::At(_)) {
                PagePath::parse(path)?;
            }
            let Some((repo, inside)) = self.private_repo(path) else {
                own.push((at, path));
                continue;
            };
            match private.iter_mut().find(|(r, _)| r.prefix == repo.prefix) {
                Some((_, asked)) => asked.push((at, inside)),
                None => private.push((repo, vec![(at, inside)])),
            }
        }
        for (repo, asked) in private {
            repo.space.batch(wanted, &asked, &mut found)?;
            // What is older may be the Space's, from before it was private.
            let head = Spec::At("HEAD".to_string());
            let left = asked.iter().map(|(at, _)| *at);
            own.extend(
                left.filter(|at| found[*at].is_none() && wanted[*at].1 != head)
                    .map(|at| (at, wanted[at].0.as_str())),
            );
        }
        self.batch(wanted, &own, &mut found)?;
        Ok(found)
    }

    /// Reads, from this repository, the specs of `wanted` at the places in
    /// `asked`, each with its Page's path here, into the same places of `found`.
    fn batch(
        &self,
        wanted: &[(String, Spec)],
        asked: &[(usize, &str)],
        found: &mut [Option<Object>],
    ) -> Result<(), HistoryError> {
        if asked.is_empty() {
            return Ok(());
        }
        let dir = self.repo()?;
        // `<rev>:<path>` is from the repository's root: the Space may be a
        // folder inside it, so its paths take the Space's prefix.
        let prefix = git_ok(dir, &["rev-parse", "--show-prefix"])?;
        let prefix = prefix.trim();
        let specs: String = asked
            .iter()
            .map(|(at, path)| match &wanted[*at].1 {
                Spec::At(rev) => format!("{rev}:{prefix}{path}\n"),
                Spec::Id(id) => format!("{id}\n"),
            })
            .collect();
        let failed = |problem: String| HistoryError::Git {
            args: "cat-file --batch".to_string(),
            problem,
        };
        let mut child = git_cmd(dir)
            .args(["cat-file", "--batch"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| failed(e.to_string()))?;
        let stdin = child.stdin.take();
        let writer = std::thread::spawn(move || stdin.map(|mut s| s.write_all(specs.as_bytes())));
        let read = (|| -> Result<(), HistoryError> {
            let stdout = child
                .stdout
                .take()
                .ok_or_else(|| failed("git cat-file gave no output".to_string()))?;
            let mut out = std::io::BufReader::new(stdout);
            for (at, _) in asked {
                let mut header = String::new();
                if out
                    .read_line(&mut header)
                    .map_err(|e| failed(e.to_string()))?
                    == 0
                {
                    return Err(failed("git cat-file stopped answering".to_string()));
                }
                // `<spec> missing`: there is no such thing (a path in the
                // spec may have spaces).
                if header.trim_end().ends_with(" missing") {
                    continue;
                }
                let fields: Vec<&str> = header.split_whitespace().collect();
                if let [_, kind, size] = fields.as_slice() {
                    let size: usize = size.parse().map_err(|_| failed(header.clone()))?;
                    // Its bytes, then a newline.
                    let mut body = vec![0; size + 1];
                    out.read_exact(&mut body)
                        .map_err(|e| failed(e.to_string()))?;
                    body.truncate(size);
                    found[*at] = Some(Object {
                        kind: kind.to_string(),
                        text: String::from_utf8_lossy(&body).into_owned(),
                    });
                }
            }
            Ok(())
        })();
        // Close our ends and reap git, whatever happened above.
        let _ = writer.join();
        let status = child.wait().map_err(|e| failed(e.to_string()))?;
        read?;
        if !status.success() {
            return Err(failed(format!("git cat-file exited with {status}")));
        }
        Ok(())
    }
}

impl Space {
    /// The id git gives each of `texts` as a blob of this repository;
    /// nothing is added to it.
    pub(crate) fn hash_objects(&self, texts: &[String]) -> Result<Vec<String>, HistoryError> {
        let args = ["hash-object", "--no-filters", "--stdin-paths"];
        let failed = |e: std::io::Error| HistoryError::Git {
            args: args.join(" "),
            problem: e.to_string(),
        };
        let dir = tempfile::tempdir().map_err(failed)?;
        let mut names = String::new();
        for (n, text) in texts.iter().enumerate() {
            let file = dir.path().join(n.to_string());
            std::fs::write(&file, text).map_err(failed)?;
            names.push_str(&format!("{}\n", file.display()));
        }
        let list = dir.path().join("names");
        std::fs::write(&list, names).map_err(failed)?;
        let out = git_cmd(self.path())
            .args(args)
            .stdin(std::fs::File::open(&list).map_err(failed)?)
            .output()
            .map_err(failed)?;
        let ids: Vec<String> = super::said(&args, out)?
            .lines()
            .map(str::to_string)
            .collect();
        match ids.len() == texts.len() {
            true => Ok(ids),
            false => Err(failed(std::io::Error::other("it named fewer than asked"))),
        }
    }

    /// The commit checked out in the repository the Page at `path` is in.
    pub(crate) fn head_of(&self, path: &str) -> Option<String> {
        let private = self.private_repo(path);
        let dir = private
            .as_ref()
            .map_or(self.path(), |(r, _)| r.space.path());
        let out = git_ok(dir, &["rev-parse", "--verify", "--quiet", "HEAD"]).ok()?;
        Some(out.trim().to_string()).filter(|id| !id.is_empty())
    }
}
