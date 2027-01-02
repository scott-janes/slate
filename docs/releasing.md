# Releasing

For whoever makes slate's releases. What an update does on a user's
computer is in `docs/architecture.md`; how to try one is in
`docs/manual-checks.md`.

## A release

1. `make version V=<X.Y.Z>`, the CHANGELOG's `Unreleased` under that
   version, a pull request, merged.
2. Tag that commit on `main` `vX.Y.Z` and push the tag.
3. CI (`.github/workflows/ci.yml`) checks everything, then waits for you
   twice: on the run's page, **Review deployments → release → Approve**, once
   before it builds and signs each system's files, and once before it signs
   the server's, writes `latest.json` and publishes the release. It is a
   draft until every file is uploaded, because installed slates look at the
   newest release.
4. It then publishes the website with that version's Help. To fix the website
   between releases, run **Actions → Website** by hand on `main`.

It fails, and publishes nothing, when the tag isn't slate's version, when
there is no signing key, or when `scripts/latest-json.sh` finds a platform
missing, signed by another key or signed for another version.

A run by hand (**Build the installers too**) and `make app` / `make release`
need no key: they make installers with no signature, whose slate only links
to the downloads.

## What an installed slate looks at

`https://github.com/scott-janes/slate/releases/latest/download/latest.json`:
the version, and for each platform a file and its signature. GitHub's
"latest" leaves out drafts and pre-releases, so a pre-release reaches nobody
by itself.

| In `latest.json` | File |
|---|---|
| `darwin-aarch64` | `slate_<version>_aarch64.app.tar.gz` |
| `windows-x86_64` | `slate_<version>_x64-setup.exe` |
| `linux-x86_64` | `slate_<version>_amd64.AppImage` |
| `slate-server-linux-x64`, `slate-server-linux-arm64` | the server's `.tar.gz` |

slate never goes back to an older version. **A bad release** is replaced by a
newer one. Until that is out, delete the bad release or mark it a
pre-release: "latest" is then the one before, and nobody else gets it.

## The signing key

Every update is signed (minisign), and slate installs nothing that its
public key doesn't match. The signature says which version it is for, so an
old file can't be offered as a new one.

- **The public key** is in `app/tauri.conf.json` (the app) and
  `core/src/update.rs` (the server's slate); a test keeps the two the same.
- **The private key** is the secret `TAURI_SIGNING_PRIVATE_KEY` of the
  `release` environment (Settings → Environments), not of the repository: a
  job gets it only on a `v*` tag and after the owner approves, so a changed
  workflow on a branch can't read it. It has no password, and only the steps
  that sign use it. Before approving, check the tag is a commit on `main`.
  GitHub never shows a secret again, so keep a
  copy somewhere safe and offline, never in the repository.

**If the key is lost,** no installed slate can update itself again: it
refuses whatever another key signed. Make a new one (`pnpm tauri signer
generate` in `app/`), put the public half in both places and the private one
in the secret, and release. Everybody then has to install that release by
hand, once; say so in its notes.

**If the key gets out,** whoever has it can sign a file every slate would
accept, though they would also have to get it into this repository's
releases. Replace the key as above. While the old one still exists, first
make a release signed with the *old* key that carries the *new* public one:
slates that update to it move over by themselves. `scripts/latest-json.sh`
refuses a release whose key isn't the public one it carries, so it needs the
old public key for that one release.

This is not the same as the certificates of Apple and Microsoft, which slate
doesn't have. Those are why the first start of a downloaded installer warns.
