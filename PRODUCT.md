# Product

## Platform

windows

## Users

One person on this Windows PC. Downloads (or another inbox folder) fills up while they work. They want the top of that folder clear without sending files somewhere else.

## Product Purpose

Orset files the top of a watched folder into drawers that stay inside it. Success means the top of the folder is clear, every file sits in the folder the app names, and a normal filing can be undone.

## Positioning

Files never leave the watched folder. There is no separate library. Default drawers are numbered on disk so they sort together: `1. Exe`, `2. Documents`, `3. Archive`, `4. Unzip`, `5. Code`, `6. Images`, `7. Video`, `8. Audio`, `9. Others`. Zip and RAR unpack into `4. Unzip`, and the packed file goes to `3. Archive`. Anything left over goes to `9. Others`. Normal filing does not delete; duplicate cleanup can delete when the user chooses.

## Operating Context

A Windows desktop app that lives in the tray. One or more folders can be watched. Drawers are created inside each watched folder, and files stay there. Watching can ask Accept or Decline before filing a new file, or file on its own after a settle period. Files already sitting in the inbox are filed from the desk when asked. Closing the window leaves the app in the tray. Explorer can send a file with “File with Orset”. Drag-and-drop onto the window pins those paths on Desk.

## Capabilities and Constraints

- Default drawers: `1. Exe`, `2. Documents`, `3. Archive`, `4. Unzip`, `5. Code`, `6. Images`, `7. Video`, `8. Audio`, `9. Others`.
- `9. Others` is the catch-all and stays on. Disc images, system files, non-exe installers, and unknown types go there.
- Custom drawers with prefix / suffix / extension name rules. Ignore list. Leave list for paths that should stay put.
- Loose folders go to `4. Unzip`. The drawer folders themselves stay put.
- Partial downloads stay put until they finish.
- Desk: preview, select, File, Watch, Leave, search, filter, sort.
- Drawers: shelf counts and newest names. Inside: every file already in each drawer. Quick: saved folder shortcuts.
- Rules: watched folders, drawers, custom drawers, ignore, behavior (settle, ask before filing, launch at login, start in tray).
- Activity: journal and undo. Duplicates: scan and permanently delete identical files or folders.
- English interface. Each watched folder gets its own drawers. A file in Desktop does not go into Downloads drawers.
- Data lives in `%APPDATA%\Orset`. Migrates older Desk Keeper data when present.

## Brand Commitments

The name is Orset. The interface is English. Formerly Desk Keeper.

## Evidence on Hand

The working Windows app, this PC’s Downloads folder, and the numbered drawers already created there.

## Product Principles

- The top of the watched folder should end up clear.
- A file with no drawer of its own still gets a home, in `9. Others`.
- The folder names on disk and the names in the app are the same names.
- Normal filing does not delete, and a filing can be undone.
- The app shows where a file went.
- Olive marks only what is live (Watching, ready File). Black is what you press.
