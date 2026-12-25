# Settings

`SPC ,`, `⌘,` or the gear in the title bar opens Settings. It takes the
whole window (the sidebar hides; the title bar says Settings, or Help). Every
change saves straight away to
`~/.config/slate/config.toml`, the same file as your Spaces; there is no Save
button. `<esc>` or **Done** closes it, and **Reset to defaults** puts the
section you are on back as slate ships it.

| Section | Holds |
|---|---|
| Appearance | the theme and the editor font, and its size (a stepper: `−` and `+`, or type it) |
| Editor | Vim keys, wrapping, line numbers and showing the frontmatter |
| Preview | where the preview sits and whether it follows the editor |
| Keybindings | the leader, every leader binding and the global shortcuts |
| Spaces | what Claude may do in each Space through `slate mcp`; History: the auto-commit quiet period, and auto-commit off per Space |
| Agents | running Claude Code or OpenCode from slate |
| Notifications | macOS notifications: on or off, finished agent runs, priority 1 only, quiet hours, which Spaces notify |
| Startup | which Space opens first, the mode a window starts in, and whether the last session comes back |
| Help | these pages |

Type in **Search** to find a setting by name or by what it does.

## Notifications

slate sends a macOS notification when a card or task lands in Awaiting you in any
Space, from Claude, git or another editor (not your own edits). It also sends
one when an agent run slate started finishes or stops. Clicking a
notification opens its Page. The first one asks macOS for permission.
If none appear, check System Settings → Notifications → slate.

- **Notify me** turns all of it on or off.
- **When an agent run finishes** covers the runs only.
- **Priority 1 only** limits notifications to `[priority: 1]` and
  `priority: 1` Pages. The rest still wait in TODAY.
- **Quiet hours** (22:00 to 08:00 unless you change them, and they may
  cross midnight) send nothing. What arrives meanwhile isn't sent later.
- **Spaces that notify**: untick a Space to silence it.

Cards and tasks already waiting when slate starts don't notify. One that leaves
Awaiting you and comes back notifies again.

## Toasts

Messages inside slate are toasts in the bottom right, stacked. Errors are red
and stay ten seconds; notices stay five. A toast waits while the pointer is
on it, and × dismisses it. Errors include a failed save or a refused tick.
Notices include a Page changed or deleted outside slate, or where a dropped
side was kept.

## The file

```toml
[appearance]
theme = "tokyo-night-moon"
font_size = 14

[editor]
vim = true
line_width = "full"         # or a column, 40 to 240
line_numbers = "relative"   # absolute, relative, off

[preview]
layout = "side-by-side"     # hidden, preview-only
scroll_sync = true

[startup]
restore_session = true
mode = "today"

[notifications]
enabled = true
agent_runs = true
priority_one_only = false
quiet_hours = false
quiet_from = "22:00"
quiet_to = "08:00"
muted_spaces = []           # Space names that never notify

[keys]
leader = "space"
[keys.leader_bindings]
board = "bb"
```

Eight themes ship with slate: Tokyo Night Moon, Storm, Night and Day,
Catppuccin Mocha and Latte, and Slate Dark and Light. Every one keeps text at
4.5:1 contrast or more.

Next: [Troubleshooting](09-troubleshooting.md).
