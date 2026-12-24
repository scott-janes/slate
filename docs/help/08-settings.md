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
| Editor | Vim keys, wrapping and line numbers |
| Preview | where the preview sits and whether it follows the editor |
| Keybindings | the leader, every leader binding and the global shortcuts |
| Spaces | what Claude may do in each Space through `slate mcp`; History: the auto-commit quiet period, and auto-commit off per Space |
| Startup | which Space opens first, the mode a window starts in, and whether the last session comes back |
| Help | these pages |

Type in **Search** to find a setting by name or by what it does.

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

[keys]
leader = "space"
[keys.leader_bindings]
board = "bb"
```

Eight themes ship with slate: Tokyo Night Moon, Storm, Night and Day,
Catppuccin Mocha and Latte, and Slate Dark and Light. Every one keeps text at
4.5:1 contrast or more.

Next: [Troubleshooting](09-troubleshooting.md).
