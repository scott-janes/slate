# Search

`⌘P` finds a Page by its name. **Search all Pages** (`SPC f g`) finds
Pages by the words in them, across the Space, and stays current as files
change. `SPC f r` resumes the last search.

## Search all Pages

Type, and matching Pages list as you go, best first: each shows its
title, then its path, then its best line. The preview opens at that line, and `<cr>` opens the Page there.

| Type | Finds |
|---|---|
| `garden cat` | Pages with both words |
| `gard` | while you type, words that start so |
| `"for the cat"` | the words together, in order |
| `tantivy -garden` | leaves out Pages that say `garden` |
| `title:ideas` | only titles |
| `path:plans` | only paths |
| `fm:blocked` | only the frontmatter |

A match in the title counts most, then the path, then the text. Plain
words never match the frontmatter: use `fm:` for that. The preview draws
the Page as WRITE's preview does, diagrams included.

## Semantic search

Semantic search finds Pages by meaning: type a question and the closest
Pages list first, even when they use other words.

- **Turn it on** in Settings → Search, with the model to use: six run
  on your computer, from the small default (all-MiniLM-L6-v2, about 91 MB) up
  to mxbai-embed-large-v1 (about 1.34 GB). Your Pages never leave it.
- Settings → Search also **Download**s a model into slate's cache (each
  shows its size) and **Delete**s one (never the model in use). Picking a
  different model re-embeds every Page the next time the index opens.
- `<c-s>` in the search switches between text and semantic.
- **Similar** in WRITE's sidebar lists the Pages most like the open one.

Agents search the same way through slate's `search` tool.
