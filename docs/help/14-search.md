# Search

Full-text search finds Pages by the words in them, across the whole Space.
It is instant and stays current: when you, Claude or git change a file,
the next search sees it.

## Search all Pages

Press `SPC f g`. Type, and the Pages that match list as you go, best first.
Each shows the line that best matches, with the words marked, and the
preview on the right opens at that line.

| Keys | Does |
|---|---|
| `SPC f g` | a new search |
| `SPC f r` | resume the last search: the same words, the same result selected |
| `<C-j>` `<C-k>` | move between results |
| `<cr>` | open the Page at the matching line (in WRITE) |
| `<tab>` then `<C-q>` | open the marked Pages (or all of them) as the Buffers list |
| `<C-u>` `<C-d>` | scroll the preview |
| `<C-c>`, or `<esc>` twice | close |

Both are in the command palette too (`SPC :`).

## What to type

| Type | Finds |
|---|---|
| `garden cat` | Pages with both words, in any case |
| `gard` | while you type, the last word matches the start of words (`garden`, `gardening`); a space after it means the word is done |
| `"for the cat"` | the words together, in that order |
| `TICK-013` | a word with parts matches as a phrase: `TICK` then `013` |
| `tantivy -garden` | leave out Pages that say `garden` (`-"a phrase"` works too) |
| `title:ideas` | only the Page's title: its first `# ` heading, or its file name |
| `path:plans` | only the Page's path |

A match in the title counts most, then one in the path, then the text;
a Page that says it more ranks higher.

## Where the index lives

Each Space has its own index, in slate's cache
(`~/Library/Caches/slate/<space>/search`), never in the Space. Your files
are the only source of truth: delete the cache and slate builds the index
again from the Pages the next time it opens the Space. Changes made while
slate wasn't running are caught up then too.

## From Claude

Claude searches the same index through slate's MCP server: the `search`
tool, with `mode: text`. See [Driving from Claude](10-driving-from-claude.md).
