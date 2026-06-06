# KnowledgeKeeper

[![Platform](https://img.shields.io/badge/platform-macOS-blue)](https://github.com/AthanGeorgoulas/knowledgekeeper)
[![Stack](https://img.shields.io/badge/stack-Tauri%202%20%C2%B7%20Rust%20%C2%B7%20React-orange)](https://github.com/AthanGeorgoulas/knowledgekeeper)

A native macOS menu-bar app that captures selected text from **any** application
and auto-organizes it with a local LLM. Built for people who collect ideas across
ChatGPT, Claude, NotebookLM, browsers, PDFs and native apps and want them
indexed, tagged and merged in one searchable workspace — without sending a byte
to the cloud.

> Highlight in any app → `⌘C` → `⌥C` → it's saved, titled, tagged and filed
> into a notebook in the background by a local Ollama model.

---

## Highlights

- **Universal capture.** A global shortcut grabs whatever you just copied,
  regardless of source app — ChatGPT desktop, Claude, NotebookLM, Safari,
  Chrome, Arc, Preview, Notes, Obsidian, you name it.
- **Source-aware.** Detects the source from the frontmost app and (for
  browsers) the active tab URL — claude.ai, chatgpt.com, notebooklm.google.com,
  `*.pdf`, native AI clients, and so on.
- **Local AI worker.** A background tokio task calls Ollama
  (`llama3.1:8b` by default) to assign a title, summary, category, 3–5 tags
  and a target notebook for every clip.
- **Smart merging.** Same-topic clips captured within a 1-hour window are
  merged into one note, bullet-separated, instead of cluttering the list.
- **Reader mode.** Full-window overlay with serif typography and Markdown
  rendering for distraction-free study; merged notes auto-render as bullets.
- **Ask AI about this note.** Per-clip Q&A panel that grounds the model on
  the clip's content (still 100 % local via Ollama).
- **Full-text search.** SQLite FTS5 across content, notes and tags, combined
  with notebook / source / tag filters.
- **Menu-bar app.** No dock icon by default (`ActivationPolicy::Accessory`).
  Tray menu gives quick access to the workspace, manual capture and settings.
- **Local-first.** All data lives in a single SQLite file under
  `~/Library/Application Support/com.thanasis.knowledgekeeper/`. No cloud
  account, no telemetry.

---

## Architecture

| Layer    | Tech                                                                        |
|----------|-----------------------------------------------------------------------------|
| Shell    | **Tauri 2** — native `.app`, menu-bar via `ActivationPolicy::Accessory`     |
| Backend  | **Rust** — `rusqlite` (bundled, FTS5), `tokio`, `reqwest`, `parking_lot`    |
| Frontend | **React 18 + TypeScript + Vite**, plain CSS, `react-markdown`               |
| DB       | **SQLite** with FTS5 virtual table kept in sync via triggers                |
| AI       | **Ollama** at `localhost:11434`, JSON-format mode for structured suggestions |
| Capture  | AppleScript via `osascript` (pasteboard snapshot + `pbpaste`)               |

### Project layout

```
src-tauri/src/
  main.rs        entry, plugins, tray, global shortcut registration
  state.rs       AppState { db: Mutex<Connection>, ollama_model: RwLock<String> }
  db.rs          schema, migrations, FTS5 triggers, queries
  capture.rs     frontmost_app / browser_tab / capture_selection
  source.rs      classify(ctx) → source code; label(code) → friendly
  ai.rs          Ollama HTTP client + background worker + ask_about_clip
  commands.rs    #[tauri::command] handlers exposed to the frontend
  models.rs      serde structs (Clip, Notebook, ClipFilter, AiSuggestion, …)

src/
  App.tsx        root 3-pane layout (sidebar / list / detail)
  components/    Sidebar, ClipList, ClipCard, ClipDetail, ReaderModal,
                 SearchBar, TagEditor, CaptureToast, Settings
  lib/api.ts     typed wrappers around invoke()
  lib/types.ts   shared TS types
  styles.css     all styling
```

### Data model (SQLite)

- `notebooks(id, name, color, created_at)` — seeded with **Inbox / Research / Ideas**
- `clips(id, title, content, summary, category, notes, source_type,
  source_app, source_url, source_title, notebook_id, created_at, updated_at)`
- `tags(id, name)` + `clip_tags(clip_id, tag_id)`
- `ai_jobs(id, clip_id, status, error, created_at, updated_at)`
- `clips_fts` — FTS5 virtual table over content / notes / tags, kept in sync
  inside transactions
- `settings(key, value)`

---

## Prerequisites

| Tool                  | Install                                                                       |
|-----------------------|-------------------------------------------------------------------------------|
| Node 18+              | `brew install node`                                                           |
| Rust toolchain        | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh`             |
| Xcode CLT             | `xcode-select --install`                                                      |
| **Ollama (app)**      | `brew install --cask ollama-app` (the cask, not the bare `ollama` formula)    |
| Model                 | `ollama pull llama3.1:8b`                                                     |

> **Why the Ollama cask, not the formula?** The Homebrew `ollama` formula
> ships without `llama-server`, so inference fails silently. The `ollama-app`
> cask installs `/Applications/Ollama.app` plus a working `ollama` CLI.

> **Use `npm`, not `pnpm`.** pnpm 11 fails Tauri's dependency check with
> `ERR_PNPM_IGNORED_BUILDS` on first install.

---

## Run from source

```bash
git clone https://github.com/AthanGeorgoulas/knowledgekeeper.git
cd knowledgekeeper
npm install
open -a Ollama          # make sure the local server is up
npm run tauri:dev
```

On first launch macOS will prompt for:

- **Accessibility** — so the global shortcut can deliver `⌥C` system-wide.
- **Automation** — so AppleScript can read the active tab URL/title from
  your browser.

Grant both under *System Settings → Privacy & Security*.

## Bundle a release `.app`

```bash
npm run tauri:build
# → src-tauri/target/release/bundle/macos/KnowledgeKeeper.app
```

After copying to `/Applications/`, ad-hoc sign it once for a stable TCC
identity (so permissions stick between rebuilds):

```bash
codesign --force --deep --sign - /Applications/KnowledgeKeeper.app
```

If you reinstall over a running version, kill the old process first —
otherwise the stale binary keeps serving the old UI:

```bash
pkill -9 -f "MacOS/knowledgekeeper" || true
```

---

## Usage

### Capture
1. Highlight any text in any app.
2. Press **`⌘C`** to copy.
3. Press **`⌥C`** to send it to KnowledgeKeeper.

A toast confirms the save. The clip lands in *Inbox* (or whichever notebook
the AI picks). Within a few seconds the worker fills in title, summary,
category, tags and — if it matches a recent clip on the same topic — merges
it into that existing note.

### Workspace
- Open from the menu-bar tray icon.
- 3 panes: **Sidebar** (notebooks + source / tag filters) · **Clip list**
  (search-on-top) · **Detail** (editable title, content, notes, notebook,
  tags, related clips).
- Click **⤢ Read** or double-click a card to open the **Reader modal**:
  full-window, serif typography, markdown rendering, ESC to close. Merged
  notes render as bullets automatically.
- The Reader has an **Ask AI about this note** panel — the model answers
  grounded on that one clip.
- **`↻ AI`** re-enqueues the clip for the worker if you want a fresh pass.

### Search
Type into the search bar at the top of the clip list — FTS5 ranks across
content, notes and tags. Combine with sidebar filters for narrower queries.

---

## How auto-merge works

The AI prompt includes the **categories used in the last hour**, with an
instruction to strongly prefer reusing one of them rather than inventing a
new label. When the suggestion matches a recent clip's category, the new
content is appended (separated by a blank line) instead of creating a new
row. This is what powers same-topic grouping without embeddings.

A title set by the user is **never** overwritten by the AI — the SQL update
is guarded by `WHERE title IS NULL OR TRIM(title) = ''`.

---

## Known limitations

- macOS only.
- No browser extension — capture relies on the source app supporting `⌘C`.
- Search is FTS5 only; no vector embeddings. Related clips use tag overlap.
- No cloud sync; single device.
- Icons are placeholder colored squares. Regenerate with
  `npx tauri icon path/to/source.png`.

---

## License

Personal project. No license file yet — treat as **all rights reserved**
until one is added.
