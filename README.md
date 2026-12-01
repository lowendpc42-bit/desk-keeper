# Desk Keeper

Windows desktop app that keeps the top of a watched folder (usually **Downloads**) clear. It files loose files into named drawers **inside the same folder**. Nothing is deleted, nothing is sent elsewhere, and every move can be undone.

Built with **Tauri 2 + React + Rust**. Lives in the system tray.

---

## What it does

- Watches one or more folders on this PC
- Shows a preview of what will move where (**Desk**)
- Files selected items into drawers like `exe`, `Documents`, `Images`, `unzip`, `others`
- Unpacks **zip / rar / tar / tar.gz** into `unzip`, then parks the packed file in `archive`
- Can auto-file new downloads when **Watch** is on
- Keeps a journal so you can **Undo** from **Activity**

**Core rule:** files never leave the watched folder. The top of that folder should end up clear.

---

## Quick start (users)

### Option A — Installer

1. Grab a build from the `release` folder (or a GitHub Release if published):
   - `Desk Keeper_0.1.0_x64-setup.exe` (NSIS installer)
   - or `Desk Keeper_0.1.0_x64_en-US.msi`
2. Install and launch **Desk Keeper**.
3. Complete setup (choose your inbox folder, confirm drawers).
4. On **Desk**, review the list → **File**.

### Option B — Run from source

Requirements:

- Windows 10/11
- [Node.js](https://nodejs.org/) 18+
- [Rust](https://rustup.rs/) (stable)
- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (for Tauri)

```bash
npm install
npm run tauri dev
```

Production build:

```bash
npm run tauri build
```

Installer / exe outputs land under `src-tauri/target/release/bundle/` (and often copied to `release/`).

---

## First-run setup

On first launch you get a short setup:

1. **Folder** — pick the inbox (default idea: your Downloads folder).
2. **Places** — see where drawers will live (`archive`, `unzip`, `exe`, `others`, …). They stay **inside** that folder.
3. **Drawers** — turn categories on/off, then **Done**.

Watch starts **off**. You file manually from Desk until you turn Watch on.

---

## How to use

### Desk

Main screen. Lists loose files/folders sitting at the top of the watched folder.

| Control | What it does |
| --- | --- |
| **Watch** | Auto-file new arrivals after they finish downloading / settle |
| **Refresh** | Re-scan the inbox |
| **File** | Move/extract the selected ready items |
| Search + filters | Narrow the list by name or category |
| Select all / checkboxes | Choose what to file |

Tips:

- Shortcut: **Ctrl+Enter** files the current selection
- Rows that are not ready stay held (partial download, drawer off, password-protected archive, etc.)
- Closing the window leaves the app in the **tray**

### Drawers

Ledger of drawer folders: name, recent items, counts. **Open** reveals that folder in Explorer.

Default drawers (folder names on disk):

| Drawer | Typical contents |
| --- | --- |
| `exe` | `.exe` installers only |
| `Documents` | PDF, Office, txt, md, csv, … |
| `archive` | The packed zip/rar/… after unpack |
| `unzip` | Unpacked archives + loose folders |
| `Code` | Source files / project manifests |
| `Images` | Pictures and design files |
| `Video` | Video clips |
| `Audio` | Music / sound |
| `others` | Catch-all (iso, msi, unknown types, …) |

`others` is the catch-all and should stay on. Drawer folder names in the app match the folder names on disk.

### Rules

Settings:

- **Folders** — add/remove watched folders
- **Drawers** — rename subpaths and enable/disable categories
- **Settle** — seconds to wait after a file stops growing before Watch files it (default-friendly for downloads)
- **Launch at login** — start with Windows

Remember to hit **Save**.

### Activity

History of moves and extracts.

- Search by file name / destination
- **Undo** puts a filed item back when still possible
- Failed rows show why

---

## Filing rules (what goes where)

| Kind | Action |
| --- | --- |
| Images (jpg, png, webp, svg, psd, …) | → `Images` |
| Documents (pdf, docx, xlsx, txt, md, …) | → `Documents` |
| Video (mp4, mkv, mov, …) | → `Video` |
| Audio (mp3, wav, flac, …) | → `Audio` |
| Code (py, js, ts, rs, go, …) + project manifests | → `Code` |
| `.exe` | → `exe` |
| Zip / RAR / tar / tar.gz | Unpack → `unzip/<name>`, packed file → `archive` |
| Loose folders (not drawer folders) | Move → `unzip` |
| Everything else (iso, msi, sys, unknown, …) | → `others` |

Left alone on purpose:

- Partial downloads (`.crdownload`, `.part`, `.tmp`, …) until finished
- Hidden / system junk (`.…`, `desktop.ini`, `Thumbs.db`)
- The drawer folders themselves
- Password-protected archives (skipped with a reason)
- Very large archives may be moved packed without unpacking

Name collisions become `name (2).ext`, etc. **Nothing is deleted.**

---

## Typical workflow

1. Downloads pile up at the top of the folder.
2. Open Desk → see destinations.
3. Select what you want → **File** (or turn **Watch** on for new arrivals).
4. Top of the folder is clear; everything lives in drawers inside it.
5. Mistaken move? **Activity → Undo**.

---

## Project layout

```
src/                 React UI (Desk, Drawers, Rules, Activity, Setup)
src-tauri/           Rust backend (watcher, classify, archive, journal)
PRODUCT.md           Product intent / constraints
```

Useful scripts:

```bash
npm run dev          # Vite UI only
npm run build        # Typecheck + Vite build
npm run tauri dev    # Full desktop app
npm run tauri build  # Production bundles
```

---

## Privacy & safety

- Local-only. No cloud sync, no account.
- Organizes inside the folder you choose.
- No delete path in the product.
- Undo is available from Activity when the destination is still intact.

---

## License

Private project unless otherwise stated by the author.
