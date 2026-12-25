# Search

Full-text search finds Pages by the words in them, across the whole Space.
It is instant and stays current: when you, Claude or git change a file,
the next search sees it. Semantic search, if you turn it on, finds Pages
by what they mean, even when they use other words.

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
| `<C-s>` | switch between text and semantic search (or click **Text** / **Semantic** in the prompt) |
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

## Semantic search

Semantic search finds Pages by meaning: type a question or a few words
(`how do we store embeddings`) and the Pages closest to it list first,
each at the paragraph that comes closest, even if it says it in other
words. It is off until you turn it on.

**Turn it on** in Settings → Search (`SPC ,`), with the **Semantic
search** switch. The first time, slate downloads its model,
all-MiniLM-L6-v2 (about 91 MB), and shows the download as it comes. The
model runs inside slate, on your Mac: no Ollama, no cloud, and your Pages
never leave the machine. Turning it off keeps the model, so turning it on
again is instant.

**Search by meaning:** `SPC f g`, then `<C-s>` (or click **Semantic** in
the prompt). `<C-s>` again goes back to text. `SPC f r` resumes in the mode
you left. While it is off, the list says how to turn it on.

**Similar pages:** in WRITE's sidebar (`SPC e`), the **Similar** source
(`<` `>`, or click its tab) lists the Pages most like the open one, each
with its closest paragraph; `<cr>` or a click opens it there. While
semantic search is off it has a button to turn it on.

**How it works:** each Page is cut into chunks, one per paragraph (a
heading goes with the paragraph under it, a code block stays whole). Each
chunk becomes a vector, and a Page ranks by its closest chunk to what you
typed. Similar pages compares the open Page as a whole with every other
Page's chunks. Pages are embedded again only when they change, from the
same file watching as full-text search.

## Where things live

| What | Where |
|---|---|
| A Space's full-text index | `~/Library/Caches/slate/<space>/search` |
| A Space's semantic vectors | `~/Library/Caches/slate/<space>/semantic` |
| The semantic model | `~/Library/Caches/slate/.models` |

None of it is in your Spaces: your files are the only source of truth.
Delete the cache and slate builds the indexes again from the Pages the
next time it opens the Space (the model downloads again the next time
semantic search is turned on). Changes made while slate wasn't running are
caught up then too.

## From Claude

Claude searches the same indexes through slate's MCP server: the `search`
tool, with `mode: text` (the default) or `mode: semantic`. While semantic
search is off, `mode: semantic` tells Claude it is off and how you turn it
on; Claude can't turn it on. See [Driving from Claude](10-driving-from-claude.md).
