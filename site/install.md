# Set up slate

slate runs on macOS, Linux and Windows. Setting it up means installing the
app, making a folder for your notes and connecting your AI coding agent.

## Install the app

Get the installer for your system from the
[latest release](https://github.com/scott-janes/slate/releases/latest):

| System | File |
|---|---|
| macOS (Apple silicon) | `.dmg` |
| Windows | `.exe` |
| Linux | `.deb` or AppImage |

The installers aren't signed with an Apple or Microsoft certificate yet, so
the first start warns you:

- **Windows**: choose **More info → Run anyway**.
- **macOS**: open System Settings → Privacy & Security and choose **Open
  Anyway**.

slate tells you when there is a new version. To build it yourself, see the
[README](https://github.com/scott-janes/slate#quick-start).

## Make your first Space

A Space is a folder of markdown files, kept in git. The first time you open
slate it offers to create one, `~/chalk`. If you already have a Space on a
server or another computer, get it from there instead.

## Connect your agent

Open **Settings → Agents → Connect** and pick your agent. slate shows what is
missing, and **Fix…** then **Run it** sets it up: the slate MCP server, and
the `/sw:` skills that run the workflow. Restart any agent session you
already had open.

If your agent isn't listed, it can still read and edit your notes if it
supports MCP. Add a stdio server to its MCP settings. The command is
`slate mcp`; many agents take it in this form:

```json
{
  "mcpServers": {
    "slate": { "command": "slate", "args": ["mcp"] }
  }
}
```

If the agent can't find `slate`, give the full path to it.

## Set up a server with no desktop

If your agents run on a Linux server, install only slate's commands there:

```sh
curl -fsSL https://github.com/scott-janes/slate/releases/latest/download/install-server.sh | sh
slate get chalk
slate connect
```

`chalk` is your Space's name. If your Space's git server is another computer,
add `--from <address>` to `slate get`.

## Next steps

- [Your first plan](help/your-first-plan.html) takes one idea all the way to
  code.
- [Troubleshooting](help/troubleshooting.html) covers what can go wrong.
- [All the help pages](help/index.html) are also in the app, on `SPC ?`.
