import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type {
  ActionEvent,
  AppConfig,
  DeleteResult,
  DuplicateScan,
  FileProgress,
  JournalRecord,
  PreviewResult,
  PreviewRow,
  SaveResult,
  ScanProgress,
  ShelfRoot,
  UndoLastResult,
} from "./types";

export function explain(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error && error.message) return error.message;
  return "Something went wrong. Try that again.";
}

export function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function folderName(path: string): string {
  const parts = path.split(/[\\/]/).filter((part) => part.length > 0);
  if (parts.length < 2) return path;
  return parts[parts.length - 2];
}

export function joinPath(root: string, ...parts: string[]): string {
  const slash = root.includes("\\") ? "\\" : "/";
  const head = root.replace(/[\\/]+$/, "");
  return [head, ...parts.filter((part) => part.length > 0)].join(slash);
}

export function tally(files: number, folders: number): string {
  if (files === 0 && folders === 0) return "Empty";
  const bits = [];
  if (files > 0) bits.push(`${files} ${files === 1 ? "file" : "files"}`);
  if (folders > 0) bits.push(`${folders} ${folders === 1 ? "folder" : "folders"}`);
  return bits.join(" · ");
}

export function formatWhen(at: number): string {
  return new Intl.DateTimeFormat("en", {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  }).format(new Date(at));
}

export function formatAge(at: number): string {
  const delta = Math.max(0, Date.now() - at);
  const minutes = Math.round(delta / 60000);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return minutes === 1 ? "1 minute ago" : `${minutes} minutes ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return hours === 1 ? "1 hour ago" : `${hours} hours ago`;
  const days = Math.round(hours / 24);
  if (days < 30) return days === 1 ? "1 day ago" : `${days} days ago`;
  return formatWhen(at);
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = value >= 10 || unit === 0 ? 0 : 1;
  return `${value.toFixed(digits)} ${units[unit]}`;
}

function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const DEMO_ROOT = "C:\\Users\\or\\Downloads";

function demoConfig(): AppConfig {
  return {
    watchFolders: [DEMO_ROOT],
    libraryRoot: DEMO_ROOT,
    categories: {
      code: { enabled: true, subpath: "5. Code", rules: [] },
      images: { enabled: true, subpath: "6. Images", rules: [] },
      documents: { enabled: true, subpath: "2. Documents", rules: [] },
      installers: { enabled: true, subpath: "1. Exe", rules: [] },
      video: { enabled: true, subpath: "7. Video", rules: [] },
      audio: { enabled: true, subpath: "8. Audio", rules: [] },
      archives: { enabled: true, subpath: "3. Archive", rules: [] },
      other: { enabled: true, subpath: "9. Others", rules: [] },
    },
    customDrawers: [],
    unzipCodeProjects: true,
    unzipAllArchives: false,
    settleSeconds: 5,
    watchEnabled: true,
    setupComplete: true,
    launchAtLogin: false,
    ignore: [],
    leftFiles: [],
    startInTray: false,
    askBeforeWatch: true,
    quickPaths: [DEMO_ROOT, "C:\\Users\\or\\Desktop"],
  };
}

function demoRow(
  fileName: string,
  folder: string,
  reason: string,
  category: string,
  action: PreviewRow["action"] = "move",
): PreviewRow {
  const source = joinPath(DEMO_ROOT, fileName);
  return {
    id: source,
    source,
    fileName,
    destination: joinPath(DEMO_ROOT, folder, fileName),
    reason,
    category,
    action,
    ready: true,
    size: 1_048_576,
    modified: Date.now() - 7_200_000,
    renamed: false,
    folder: false,
  };
}

let demo = {
  config: demoConfig(),
  rows: [
    demoRow("GeminiSetup.exe", "1. Exe", "Installer", "Exe"),
    demoRow("loader.txt", "2. Documents", "Document", "Documents"),
    demoRow("Cloudflare_WARP.msi", "9. Others", "Left over", "Others"),
    demoRow("HTTPDebuggerPro.msi", "9. Others", "Left over", "Others"),
    demoRow("linuxmint-22.3-xfce-64bit.iso", "9. Others", "Left over", "Others"),
    demoRow("driver.sys", "9. Others", "Left over", "Others"),
  ] as PreviewRow[],
  journal: [] as JournalRecord[],
  deleted: 0,
};

export async function pickFolder(title: string): Promise<string | null> {
  if (!inTauri()) return null;
  const selected = await open({ directory: true, multiple: false, title });
  return typeof selected === "string" ? selected : null;
}

export function getConfig(): Promise<AppConfig> {
  if (!inTauri()) return Promise.resolve(structuredClone(demo.config));
  return invoke<AppConfig>("get_config").then(normalizeConfig);
}

function normalizeConfig(config: AppConfig): AppConfig {
  const categories = { ...config.categories };
  (Object.keys(categories) as (keyof typeof categories)[]).forEach((key) => {
    categories[key] = { ...categories[key], rules: categories[key].rules ?? [] };
  });
  return {
    ...config,
    categories,
    customDrawers: config.customDrawers ?? [],
    ignore: config.ignore ?? [],
    leftFiles: config.leftFiles ?? [],
    startInTray: config.startInTray ?? false,
    askBeforeWatch: config.askBeforeWatch ?? true,
    quickPaths: config.quickPaths ?? [],
  };
}

export function saveConfig(config: AppConfig): Promise<SaveResult> {
  if (!inTauri()) {
    demo.config = structuredClone(config);
    return Promise.resolve({ autostartWarning: null });
  }
  return invoke<SaveResult>("save_config", { config });
}

export function previewInbox(): Promise<PreviewResult> {
  if (!inTauri()) return Promise.resolve({ rows: structuredClone(demo.rows), warnings: [] });
  return invoke<PreviewResult>("preview");
}

export function previewPaths(paths: string[]): Promise<PreviewResult> {
  if (!inTauri()) {
    const names = new Set(paths.map((path) => baseName(path).toLowerCase()));
    const rows = demo.rows.filter((row) => names.has(row.fileName.toLowerCase()));
    return Promise.resolve({
      rows: rows.length > 0 ? structuredClone(rows) : paths.filter(Boolean).map((path) => demoRow(baseName(path), "others", "Left over", "Others")),
      warnings: [],
    });
  }
  return invoke<PreviewResult>("preview_paths", { paths });
}

export function loadShelf(): Promise<ShelfRoot[]> {
  if (!inTauri()) {
    const root = demo.config.watchFolders[0] || DEMO_ROOT;
    const drawers = [
      ["installers", "Exe", "Programs, .exe only", demo.config.categories.installers.subpath, true, 7, 0, ["GeminiSetup.exe"]],
      ["documents", "Documents", "PDFs, notes, and office files", demo.config.categories.documents.subpath, true, 3, 0, ["loader.txt"]],
      ["archives", "Zip and RAR", "The packed files", demo.config.categories.archives.subpath, true, 24, 0, ["repo-main.zip"]],
      ["unzip", "Unzip", "Unpacked archives and loose folders", "4. Unzip", true, 0, 18, ["repo"]],
      ["code", "Code", "Source files", demo.config.categories.code.subpath, demo.config.categories.code.enabled, 0, 0, []],
      ["images", "Images", "Pictures and design files", demo.config.categories.images.subpath, true, 0, 0, []],
      ["video", "Video", "Clips and screen recordings", demo.config.categories.video.subpath, true, 0, 0, []],
      ["audio", "Audio", "Music and sound files", demo.config.categories.audio.subpath, true, 0, 0, []],
      ["other", "Others", "Anything without a folder of its own", demo.config.categories.other.subpath, demo.config.categories.other.enabled, 4, 0, ["disc.iso", "setup.msi"]],
    ] as const;
    const custom = (demo.config.customDrawers ?? []).map(
      (drawer) =>
        [
          `custom:${drawer.id}`,
          drawer.name,
          drawer.rules.map((rule) => `${rule.kind} ${rule.value}`).join(" · ") || "Custom drawer",
          drawer.name,
          drawer.enabled,
          0,
          0,
          [] as string[],
        ] as const,
    );
    return Promise.resolve([
      {
        path: root,
        drawers: [...drawers, ...custom].map(([key, label, hint, folderName, enabled, files, folders, newest]) => {
          const path = joinPath(root, folderName);
          const entries = newest.map((name) => ({
            name,
            path: joinPath(path, name),
            folder: key === "unzip",
            size: 1_048_576,
            modified: Date.now() - 7_200_000,
          }));
          return {
            key,
            label,
            hint,
            folderName,
            path,
            enabled,
            exists: files + folders > 0 || key === "other",
            files,
            folders,
            newest: [...newest],
            names: [...newest],
            entries,
          };
        }),
      },
    ]);
  }
  return invoke<ShelfRoot[]>("shelf");
}

export function revealPath(path: string): Promise<void> {
  if (!inTauri()) return Promise.resolve();
  return invoke<void>("reveal", { path });
}

export function applyFiles(sources: string[]): Promise<JournalRecord[]> {
  if (!inTauri()) {
    const filed = new Set(sources);
    const records: JournalRecord[] = demo.rows
      .filter((row) => filed.has(row.source))
      .map((row) => ({
        id: row.source,
        at: Date.now(),
        kind: row.action === "extract" ? "extract" : "move",
        source: row.source,
        destination: row.destination,
        archiveDestination: null,
        status: "done" as const,
        message: row.reason,
        canUndo: true,
      }));
    demo.rows = demo.rows.filter((row) => !filed.has(row.source));
    demo.journal = [...records, ...demo.journal];
    return Promise.resolve(structuredClone(records));
  }
  return invoke<JournalRecord[]>("apply", { sources });
}

export function loadActivity(): Promise<JournalRecord[]> {
  if (!inTauri()) return Promise.resolve(structuredClone(demo.journal));
  return invoke<JournalRecord[]>("activity");
}

export function loadTaskCount(): Promise<number> {
  if (!inTauri()) return Promise.resolve(demo.journal.length + demo.deleted);
  return invoke<number>("task_count");
}

export function onTasksChanged(handler: () => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => undefined);
  return listen("tasks-changed", () => handler());
}

export function undoLast(): Promise<UndoLastResult> {
  if (!inTauri()) {
    const done = demo.journal.filter((record) => record.canUndo);
    if (done.length === 0) return Promise.reject("Nothing to undo.");
    const newest = Math.max(...done.map((record) => record.at));
    const batch = done.filter((record) => record.at === newest);
    batch.forEach((record) => {
      record.status = "undone";
      record.canUndo = false;
      record.message = "Restored";
    });
    return Promise.resolve({ records: structuredClone(batch), failed: [] });
  }
  return invoke<UndoLastResult>("undo_last");
}

export function undoRecord(id: string): Promise<JournalRecord> {
  if (!inTauri()) {
    const found = demo.journal.find((record) => record.id === id);
    if (!found) return Promise.reject("That activity entry is gone.");
    found.status = "undone";
    found.canUndo = false;
    found.message = "Restored";
    return Promise.resolve(structuredClone(found));
  }
  return invoke<JournalRecord>("undo", { id });
}

export function onWatchChanged(handler: (enabled: boolean) => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => undefined);
  return listen<{ enabled: boolean }>("watch-changed", (event) => {
    handler(event.payload.enabled);
  });
}

export function onFiled(handler: (event: ActionEvent) => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => undefined);
  return listen<ActionEvent>("action-done", (event) => handler(event.payload));
}

export function setWaiting(count: number): Promise<void> {
  if (!inTauri()) return Promise.resolve();
  return invoke("set_waiting", { count });
}

export function takeLaunchFile(): Promise<string | null> {
  if (!inTauri()) return Promise.resolve(null);
  return invoke<string | null>("take_launch_file");
}

export function onOpenFile(handler: (path: string) => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => undefined);
  return listen<string>("open-file", (event) => handler(event.payload));
}

export function onDragDrop(
  handler: (event: { type: "enter" | "over" | "drop" | "leave"; paths: string[] }) => void,
): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => undefined);
  return getCurrentWebview().onDragDropEvent((event) => {
    const payload = event.payload;
    handler({
      type: payload.type,
      paths: "paths" in payload ? payload.paths : [],
    });
  });
}

export function onFileProgress(handler: (progress: FileProgress) => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => undefined);
  return listen<FileProgress>("file-progress", (event) => handler(event.payload));
}

export function onFileError(handler: (event: ActionEvent) => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => undefined);
  return listen<ActionEvent>("action-error", (event) => handler(event.payload));
}

export function onDupScanProgress(handler: (progress: ScanProgress) => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => undefined);
  return listen<ScanProgress>("dup-scan-progress", (event) => handler(event.payload));
}

export function findDuplicates(folder: string): Promise<DuplicateScan> {
  if (!inTauri()) {
    const root = folder || DEMO_ROOT;
    return Promise.resolve({
      folder: root,
      scanned: 8,
      warnings: [],
      groups: [
        {
          id: "folder:demo",
          fileType: "FOLDER",
          hash: "demo-folder",
          size: 1200,
          files: [
            {
              path: joinPath(root, "Project"),
              fileName: "Project",
              size: 1200,
              modified: Date.now() - 86_400_000,
              kind: "folder",
            },
            {
              path: joinPath(root, "Project - Copy"),
              fileName: "Project - Copy",
              size: 1200,
              modified: Date.now() - 3_600_000,
              kind: "folder",
            },
          ],
        },
        {
          id: "PNG:demo",
          fileType: "PNG",
          hash: "demo",
          size: 2048,
          files: [
            {
              path: joinPath(root, "photo.png"),
              fileName: "photo.png",
              size: 2048,
              modified: Date.now() - 86_400_000,
              kind: "file",
            },
            {
              path: joinPath(root, "photo copy.png"),
              fileName: "photo copy.png",
              size: 2048,
              modified: Date.now() - 3_600_000,
              kind: "file",
            },
          ],
        },
        {
          id: "ZIP:demo",
          fileType: "ZIP",
          hash: "demo-zip",
          size: 8192,
          files: [
            {
              path: joinPath(root, "backup.zip"),
              fileName: "backup.zip",
              size: 8192,
              modified: Date.now() - 172_800_000,
              kind: "file",
            },
            {
              path: joinPath(root, "backup (1).zip"),
              fileName: "backup (1).zip",
              size: 8192,
              modified: Date.now() - 7_200_000,
              kind: "file",
            },
          ],
        },
      ],
    });
  }
  return invoke<DuplicateScan>("find_duplicates", { folder });
}

export function deleteDuplicates(paths: string[]): Promise<DeleteResult> {
  if (!inTauri()) {
    demo.deleted += paths.length;
    return Promise.resolve({ deleted: paths, failed: [] });
  }
  return invoke<DeleteResult>("delete_duplicates", { paths });
}
