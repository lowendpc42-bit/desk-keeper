# Orset — full project context

For humans and agents. Keep this aligned with `PRODUCT.md`, `DESIGN.md`, and the code.

## Identity

- **Name:** Orset (formerly Desk Keeper)
- **Platform:** Windows 10/11 desktop (Tauri 2)
- **UI:** React 19 + TypeScript + Vite 6 + Satoshi
- **Backend:** Rust (`src-tauri`), tray, watcher, classify, archive, journal, duplicates, toast
- **Version:** 0.1.0 · identifier `orset.app`
- **Data:** `%APPDATA%\Orset\` (`config.json`, journal, stats). Migrates `%APPDATA%\DeskKeeper` when present.

## Job

Keep the **top of a watched folder** clear by filing loose files into **numbered drawers inside that same folder**. No separate library. Normal filing does not delete. Undo from Activity. Duplicates can delete when the user chooses.

## Screens (`src/App.tsx`)

| View | File | Purpose |
| --- | --- | --- |
| Setup | `pages/Setup.tsx` | First run: Folder → Drawers |
| Desk | `pages/Desk.tsx` | Inbox preview, File, Watch, Leave, search/filter/sort |
| Drawers | `pages/Drawers.tsx` | Shelf counts + newest + Open |
| Inside | `pages/Inside.tsx` | Files already inside drawers |
| Quick | `pages/Quick.tsx` | Saved folder shortcuts (`quickPaths`) |
| Rules | `pages/Presets.tsx` | Folders, drawers, custom, ignore, behavior |
| Activity | `pages/Activity.tsx` | Journal, Undo, Undo last |
| Duplicates | `pages/Duplicates.tsx` | Scan + permanent delete |

Rail shows Watching/Paused and a task count. Close → tray.

## Backend map (`src-tauri/src`)

| Module | Owns |
| --- | --- |
| `lib.rs` | Bootstrap, tray, single-instance, close-to-tray, commands |
| `commands.rs` | IPC surface |
| `config.rs` | Config load/save, migrations, numbered drawer names |
| `classify.rs` | Preview, filing plan, shelf, ignore/leave/partial |
| `actions.rs` | Perform move/extract; undo |
| `archive.rs` | Zip/RAR/tar inspect + extract |
| `watcher.rs` | Non-recursive watch, settle, auto-file or Accept/Decline |
| `journal.rs` | Activity journal + task stats |
| `duplicates.rs` | SHA-256 / folder-tree scan + delete |
| `toast.rs` | WinRT toasts |
| `paths.rs` | Path helpers |

**Commands:** `get_config`, `suggest_paths`, `save_config`, `preview`, `preview_paths`, `apply`, `shelf`, `reveal`, `activity`, `task_count`, `undo`, `undo_last`, `set_waiting`, `take_launch_file`, `find_duplicates`, `delete_duplicates`.

## Default drawers (on disk)

`1. Exe` · `2. Documents` · `3. Archive` · `4. Unzip` · `5. Code` · `6. Images` · `7. Video` · `8. Audio` · `9. Others`

## Config highlights

- `watchFolders[]`, categories with `enabled` / `subpath` / `rules[]`
- `customDrawers[]`, `ignore[]`, `leftFiles[]`, `quickPaths[]`
- `settleSeconds`, `watchEnabled`, `askBeforeWatch`, `launchAtLogin`, `startInTray`, `setupComplete`
- Name rules: `prefix` | `suffix` | `extension`

## Design (see `DESIGN.md`)

Light neutral shell. Ground `#F2F2F2`, plates white, ink `#111111`. Olive `#A6C23F` only for live signals (Watching, ready File ring). Black pills for primary press. No charcoal theme. No olive fills.

## Build

```bash
npm install
npm run tauri dev
npm run tauri build
```

Exe: `src-tauri/target/release/orset.exe`  
Installers: `src-tauri/target/release/bundle/{nsis,msi}/`

## Principles

1. Top of watched folder ends clear.
2. Files never leave the watched folder on normal filing.
3. Disk folder names = app names.
4. Catch-all `9. Others` stays on.
5. Show where a file went; undo when possible.
6. Delete only via explicit Duplicates confirm.
