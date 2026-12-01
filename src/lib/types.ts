export type CategorySetting = {
  enabled: boolean;
  subpath: string;
};

export type Categories = {
  code: CategorySetting;
  images: CategorySetting;
  documents: CategorySetting;
  installers: CategorySetting;
  video: CategorySetting;
  audio: CategorySetting;
  archives: CategorySetting;
  other: CategorySetting;
};

export type AppConfig = {
  watchFolders: string[];
  libraryRoot: string;
  categories: Categories;
  unzipCodeProjects: boolean;
  unzipAllArchives: boolean;
  settleSeconds: number;
  watchEnabled: boolean;
  setupComplete: boolean;
  launchAtLogin: boolean;
};

export type PlanAction = "move" | "extract" | "skip";

export type PreviewRow = {
  id: string;
  source: string;
  fileName: string;
  destination: string;
  reason: string;
  category: string;
  action: PlanAction;
  ready: boolean;
};

export type PreviewResult = {
  rows: PreviewRow[];
  warnings: string[];
};

export type JournalRecord = {
  id: string;
  at: number;
  kind: "move" | "extract";
  source: string;
  destination: string;
  archiveDestination: string | null;
  status: "done" | "failed" | "undone";
  message: string;
  canUndo: boolean;
};

export type SaveResult = {
  autostartWarning: string | null;
};

export type ActionEvent = {
  ok: boolean;
  source: string;
  destination: string;
  message: string;
  recordId: string;
};

export const DRAWERS: {
  key: keyof Categories;
  label: string;
  hint: string;
}[] = [
  { key: "code", label: "Code", hint: "Source files and unpacked projects" },
  { key: "images", label: "Images", hint: "Pictures and design files" },
  { key: "documents", label: "Documents", hint: "PDFs, notes, and office files" },
  { key: "installers", label: "Exe", hint: "Programs (.exe only) filed into their own folder" },
  { key: "video", label: "Video", hint: "Clips and screen recordings" },
  { key: "audio", label: "Audio", hint: "Music and sound files" },
  { key: "archives", label: "Zip and RAR", hint: "The packed files, after they are unpacked" },
  { key: "other", label: "Others", hint: "Anything without a folder of its own" },
];

export type ShelfDrawer = {
  key: string;
  label: string;
  hint: string;
  folderName: string;
  path: string;
  enabled: boolean;
  exists: boolean;
  files: number;
  folders: number;
  newest: string[];
};

export type ShelfRoot = {
  path: string;
  drawers: ShelfDrawer[];
};
