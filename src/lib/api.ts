import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  ActionEvent,
  AppConfig,
  JournalRecord,
  PreviewResult,
  PreviewRow,
  SaveResult,
  ShelfRoot,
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

function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const DEMO_ROOT = "C:\\Users\\or\\Downloads";

function demoConfig(): AppConfig {
  return {
    watchFolders: [DEMO_ROOT],
    libraryRoot: DEMO_ROOT,
    categories: {
      code: { enabled: true, subpath: "Code" },
      images: { enabled: true, subpath: "Images" },
      documents: { enabled: true, subpath: "Documents" },
      installers: { enabled: true, subpath: "exe" },
      video: { enabled: true, subpath: "Video" },
      audio: { enabled: true, subpath: "Audio" },
      archives: { enabled: true, subpath: "archive" },
      other: { enabled: true, subpath: "others" },
    },
    unzipCodeProjects: true,
    unzipAllArchives: false,
    settleSeconds: 5,
    watchEnabled: true,
    setupComplete: true,
    launchAtLogin: false,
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
  };
}

let demo = {
  config: demoConfig(),
  rows: [
    demoRow("GeminiSetup.exe", "exe", "Installer", "Exe"),
    demoRow("loader.txt", "Documents", "Document", "Documents"),
    demoRow("Cloudflare_WARP.msi", "others", "Left over", "Others"),
    demoRow("HTTPDebuggerPro.msi", "others", "Left over", "Others"),
    demoRow("linuxmint-22.3-xfce-64bit.iso", "others", "Left over", "Others"),
    demoRow("driver.sys", "others", "Left over", "Others"),
  ] as PreviewRow[],
  journal: [] as JournalRecord[],
};

export async function pickFolder(title: string): Promise<string | null> {
  if (!inTauri()) return null;
  const selected = await open({ directory: true, multiple: false, title });
  return typeof selected === "string" ? selected : null;
}

export function getConfig(): Promise<AppConfig> {
  if (!inTauri()) return Promise.resolve(structuredClone(demo.config));
  return invoke<AppConfig>("get_config");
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

export function loadShelf(): Promise<ShelfRoot[]> {
  if (!inTauri()) {
    const root = demo.config.watchFolders[0] || DEMO_ROOT;
    const drawers = [
      ["installers", "Exe", "Programs, .exe only", demo.config.categories.installers.subpath, true, 7, 0, ["GeminiSetup.exe"]],
      ["documents", "Documents", "PDFs, notes, and office files", demo.config.categories.documents.subpath, true, 3, 0, ["loader.txt"]],
      ["archives", "Zip and RAR", "The packed files", demo.config.categories.archives.subpath, true, 24, 0, ["repo-main.zip"]],
      ["unzip", "unzip", "Unpacked archives and loose folders", "unzip", true, 0, 18, ["repo"]],
      ["code", "Code", "Source files", demo.config.categories.code.subpath, demo.config.categories.code.enabled, 0, 0, []],
      ["images", "Images", "Pictures and design files", demo.config.categories.images.subpath, true, 0, 0, []],
      ["video", "Video", "Clips and screen recordings", demo.config.categories.video.subpath, true, 0, 0, []],
      ["audio", "Audio", "Music and sound files", demo.config.categories.audio.subpath, true, 0, 0, []],
      ["other", "Others", "Anything without a folder of its own", demo.config.categories.other.subpath, demo.config.categories.other.enabled, 4, 0, ["disc.iso", "setup.msi"]],
    ] as const;
    return Promise.resolve([
      {
        path: root,
        drawers: drawers.map(([key, label, hint, folderName, enabled, files, folders, newest]) => ({
          key,
          label,
          hint,
          folderName,
          path: joinPath(root, folderName),
          enabled,
          exists: files + folders > 0 || key === "other",
          files,
          folders,
          newest: [...newest],
        })),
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

export function onFileError(handler: (event: ActionEvent) => void): Promise<UnlistenFn> {
  if (!inTauri()) return Promise.resolve(() => undefined);
  return listen<ActionEvent>("action-error", (event) => handler(event.payload));
}
