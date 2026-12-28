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

- **Turn it on** in Settings → Search. The first time, slate downloads a
  small model (about 91 MB) that runs on your Mac: your Pages never leave
  it.
- `<c-s>` in the search switches between text and semantic.
- **Similar** in WRITE's sidebar lists the Pages most like the open one.

Claude searches the same way through slate's `search` tool.
