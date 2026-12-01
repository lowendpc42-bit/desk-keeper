# Orset

Windows tray app that keeps the top of a watched folder (usually **Downloads**) clear. It files loose files into **numbered drawers inside the same folder**. Normal filing never deletes and never leaves that folder. Mistakes undo from Activity. Duplicate cleanup is optional and explicit.

Built with **Tauri 2 + React + Rust**.

---

## What it does

- Watches one or more folders on this PC
- **Desk** — preview destinations, select, File, Watch, Leave
- Files into drawers like `1. Exe`, `2. Documents`, `4. Unzip`, `9. Others`
- Unpacks **zip / rar / tar / tar.gz** into `4. Unzip`, parks the packed file in `3. Archive`
- **Watch** can ask Accept / Decline before filing, or auto-file after settle
- **Drawers** + **Inside** — what is already shelved
- **Quick** — saved folder shortcuts
- **Rules** — folders, drawers, custom drawers, name rules, ignore, behavior
- **Activity** — journal and Undo
- **Duplicates** — find identical files/folders and delete when you choose
- Explorer context menu **File with Orset**, drag-drop onto the window, close-to-tray

**Core rule:** files stay inside the watched folder. The top of that folder should end up clear.

---

## Quick start

### Installer

1. Build or grab a release:
   - `src-tauri/target/release/bundle/nsis/Orset_0.1.0_x64-setup.exe`
   - `src-tauri/target/release/bundle/msi/Orset_0.1.0_x64_en-US.msi`
   - or run `src-tauri/target/release/orset.exe` directly
2. Launch **Orset**, complete setup, open **Desk** → **File**.

### From source

Requirements: Windows 10/11, Node.js 18+, Rust (stable), MSVC Build Tools.

```bash
npm install
npm run tauri dev
```

Production build:

```bash
npm run tauri build
```

Output: `src-tauri/target/release/orset.exe` and installers under `src-tauri/target/release/bundle/`.

---

## First-run setup

1. **Folder** — pick the inbox (Downloads is the usual choice).
2. **Drawers** — confirm which categories are on, then **Done**.

Watch starts off. File manually from Desk until you turn Watch on.

---

## Screens

| Screen | Job |
| --- | --- |
| **Desk** | Inbox preview. Watch, File, Leave, search, filter, sort. |
| **Drawers** | Shelf ledger: counts, newest names, Open in Explorer. |
| **Inside** | Every file already inside each drawer. |
| **Quick** | Save and open frequent folders. |
| **Rules** | Watched folders, drawers, custom drawers, ignore, settle, ask-before-file, login, tray. |
| **Activity** | Journal. Undo / Undo last. |
| **Duplicates** | Scan a folder for identical items; delete selected. |

Closing the window leaves Orset in the **tray** (Open / Pause·Resume / Quit).

---

## Default drawers

Folder names on disk (and in the app):

| Drawer | Typical contents |
| --- | --- |
| `1. Exe` | `.exe` only |
| `2. Documents` | PDF, Office, txt, md, csv, … |
| `3. Archive` | Packed zip/rar/… after unpack |
| `4. Unzip` | Unpacked archives + loose folders |
| `5. Code` | Source / project manifests |
| `6. Images` | Pictures and design files |
| `7. Video` | Video clips |
| `8. Audio` | Music / sound |
| `9. Others` | Catch-all (iso, msi, unknown, …) |

`9. Others` stays on. Custom drawers and prefix/suffix/extension rules live under **Rules**.

---

## Filing rules

| Kind | Action |
| --- | --- |
| Images | → `6. Images` |
| Documents | → `2. Documents` |
| Video | → `7. Video` |
| Audio | → `8. Audio` |
| Code + project manifests | → `5. Code` |
| `.exe` | → `1. Exe` |
| Zip / RAR / tar / tar.gz | Unpack → `4. Unzip/<name>`, pack → `3. Archive` |
| Loose folders (not drawers) | → `4. Unzip` |
| Everything else | → `9. Others` |

Left alone on purpose:

- Partial downloads (`.crdownload`, `.part`, `.tmp`, …)
- Hidden / system junk (`.…`, `desktop.ini`, `Thumbs.db`)
- Drawer folders themselves
- Paths on the Leave / ignore lists
- Password-protected archives (skipped with a reason)

Name collisions become `name (2).ext`. Normal filing does **not** delete.

---

## Typical workflow

1. Downloads pile up at the top of the folder.
2. Open Desk → see destinations.
3. Select → **File**, or turn **Watch** on (Accept/Decline or auto after settle).
4. Top of the folder is clear; everything lives in drawers inside it.
5. Wrong move? **Activity → Undo**.
6. Optional: **Duplicates** to remove identical copies.

---

## Project layout

```
src/                 React UI (Desk, Drawers, Inside, Quick, Rules, Activity, Duplicates, Setup)
src/fonts/           Satoshi
src-tauri/           Rust backend (watcher, classify, archive, journal, duplicates, toast)
PRODUCT.md           Product intent / constraints
DESIGN.md            Visual design system
```

```bash
npm run tauri dev    # Full desktop app
npm run tauri build  # Production bundles
npm run build        # Typecheck + Vite only
```

Config / journal: `%APPDATA%\Orset\` (migrates older Desk Keeper data when present).

---

## Privacy & safety

- Local-only. No cloud, no account.
- Organizes inside the folder you choose.
- Normal filing does not delete; **Duplicates** is the only delete path and requires an explicit confirm.
- Undo from Activity when the destination is still intact.

---

## License

Private project unless otherwise stated by the author.
