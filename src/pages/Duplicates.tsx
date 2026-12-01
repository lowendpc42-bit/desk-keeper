import { useEffect, useMemo, useState } from "react";
import {
  baseName,
  deleteDuplicates,
  explain,
  findDuplicates,
  formatBytes,
  formatWhen,
  onDupScanProgress,
  pickFolder,
} from "../lib/api";
import type { AppConfig, DuplicateGroup, DuplicateScan, ScanProgress } from "../lib/types";

export function Duplicates({ config }: { config: AppConfig }) {
  const [folder, setFolder] = useState(config.watchFolders[0] ?? "");
  const [scan, setScan] = useState<DuplicateScan | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [filter, setFilter] = useState("All");
  const [error, setError] = useState<string | null>(null);
  const [scanning, setScanning] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [showWarnings, setShowWarnings] = useState(false);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [confirming, setConfirming] = useState(false);

  useEffect(() => {
    const subscription = onDupScanProgress((next) => setProgress(next));
    return () => {
      void subscription.then((stop) => stop());
    };
  }, []);

  async function chooseFolder() {
    const picked = await pickFolder("Choose a folder to scan");
    if (!picked) return;
    setFolder(picked);
    setScan(null);
    setSelected(new Set());
    setFilter("All");
    setError(null);
    setShowWarnings(false);
  }

  async function runScan() {
    if (!folder.trim()) {
      setError("Choose a folder first.");
      return;
    }
    setScanning(true);
    setError(null);
    setShowWarnings(false);
    setProgress({ phase: "listing", current: 0, total: 0, path: folder });
    try {
      const result = await findDuplicates(folder);
      setScan(result);
      setFilter("All");
      setSelected(pickKeep(result.groups, "oldest"));
      setConfirming(false);
    } catch (err) {
      setError(explain(err));
    } finally {
      setScanning(false);
      setProgress(null);
    }
  }

  const filters = useMemo(() => {
    const names = new Set(scan?.groups.map((group) => group.fileType) ?? []);
    const sorted = [...names].sort((a, b) => {
      if (a === "FOLDER") return -1;
      if (b === "FOLDER") return 1;
      return a.localeCompare(b);
    });
    return ["All", ...sorted];
  }, [scan]);

  const visible = useMemo(() => {
    if (!scan) return [];
    if (filter === "All") return scan.groups;
    return scan.groups.filter((group) => group.fileType === filter);
  }, [scan, filter]);

  const selectedCount = useMemo(() => {
    let count = 0;
    for (const group of visible) {
      for (const file of group.files) {
        if (selected.has(file.path)) count += 1;
      }
    }
    return count;
  }, [visible, selected]);

  const warnings = scan?.warnings ?? [];

  function toggle(path: string) {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  }

  function keep(mode: "oldest" | "newest") {
    setSelected(pickKeep(visible, mode));
    setConfirming(false);
  }

  function clearSelection() {
    setSelected(new Set());
    setConfirming(false);
  }

  async function removeSelected() {
    const paths = [...selected].filter((path) =>
      visible.some((group) => group.files.some((file) => file.path === path)),
    );
    if (paths.length === 0) return;
    setDeleting(true);
    setError(null);
    try {
      const result = await deleteDuplicates(paths);
      if (result.failed.length > 0) {
        setError(result.failed.map((item) => `${baseName(item.path)}: ${item.message}`).join(" · "));
      }
      const gone = result.deleted;
      const isGone = (path: string) =>
        gone.some((deleted) => path === deleted || path.startsWith(`${deleted}\\`) || path.startsWith(`${deleted}/`));
      setScan((current) => {
        if (!current) return current;
        const groups = current.groups
          .map((group) => ({
            ...group,
            files: group.files.filter((file) => !isGone(file.path)),
          }))
          .filter((group) => group.files.length > 1);
        return { ...current, groups };
      });
      setSelected((current) => new Set([...current].filter((path) => !isGone(path))));
    } catch (err) {
      setError(explain(err));
    } finally {
      setDeleting(false);
      setConfirming(false);
    }
  }

  return (
    <div className="dup-page">
      <header className="top">
        <div className="title-block">
          <h1>Duplicates</h1>
          <p className="path" title={folder || undefined}>
            {folder || "No folder"}
          </p>
        </div>
        <div className="actions">
          <button type="button" className="ghost" onClick={() => void chooseFolder()} disabled={scanning || deleting}>
            Folder
          </button>
          <button type="button" className="ghost" onClick={() => void runScan()} disabled={scanning || deleting || !folder}>
            {scanning ? scanLabel(progress) : "Scan"}
          </button>
          <button
            type="button"
            className="primary danger"
            onClick={() => setConfirming(true)}
            disabled={deleting || scanning || selectedCount === 0}
          >
            {deleting ? "Deleting…" : selectedCount > 0 ? `Delete ${selectedCount}` : "Delete"}
          </button>
        </div>
      </header>

      {confirming && selectedCount > 0 ? (
        <div className="confirm">
          <span>
            Delete {selectedCount} to the Recycle Bin?
          </span>
          <button type="button" className="ghost" onClick={() => setConfirming(false)} disabled={deleting}>
            Cancel
          </button>
          <button type="button" className="primary danger" onClick={() => void removeSelected()} disabled={deleting}>
            {deleting ? "Deleting…" : "Delete"}
          </button>
        </div>
      ) : null}

      {error ? (
        <p className="notice dup-alert" title={error}>
          {error}
        </p>
      ) : null}

      {warnings.length > 0 ? (
        <div className="dup-warnings">
          <button type="button" className="dup-warnings-toggle" onClick={() => setShowWarnings((value) => !value)}>
            <span>
              {warnings.length} {warnings.length === 1 ? "warning" : "warnings"} while scanning
            </span>
            <span className="dup-warnings-caret">{showWarnings ? "Hide" : "Show"}</span>
          </button>
          {showWarnings ? (
            <ul className="dup-warnings-list">
              {warnings.map((warning) => (
                <li key={warning} title={warning}>
                  {warning}
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}

      {scanning && progress ? (
        <p className="dup-summary" title={progress.path || undefined}>
          {progressDetail(progress)}
        </p>
      ) : null}

      {scan && !scanning ? (
        <div className="dup-toolbar">
          <p className="dup-summary">
            Scanned {scan.scanned} items · {scan.groups.length}{" "}
            {scan.groups.length === 1 ? "duplicate set" : "duplicate sets"}
            {filter !== "All" ? ` · ${filter === "FOLDER" ? "Folders" : filter}` : ""}
          </p>
          {visible.length > 0 ? (
            <div className="dup-tools">
              <button type="button" className="texty" onClick={() => keep("oldest")} disabled={deleting}>
                Keep oldest
              </button>
              <button type="button" className="texty" onClick={() => keep("newest")} disabled={deleting}>
                Keep newest
              </button>
              <button
                type="button"
                className="texty is-quiet"
                onClick={clearSelection}
                disabled={deleting || selectedCount === 0}
              >
                Clear
              </button>
            </div>
          ) : null}
        </div>
      ) : null}

      {scan && filters.length > 1 ? (
        <div className="dup-filters" role="toolbar" aria-label="File type">
          {filters.map((name) => (
            <button key={name} type="button" aria-pressed={filter === name} onClick={() => setFilter(name)}>
              {name === "FOLDER" ? "Folders" : name}
            </button>
          ))}
        </div>
      ) : null}

      {scan && visible.length === 0 ? (
        <p className="empty">{scan.groups.length === 0 ? "No duplicates in this folder" : "Nothing in this filter"}</p>
      ) : null}

      <div className="dup-results">
        {visible.map((group) => (
          <section className="dup-set" key={group.id}>
            <h2 className="dup-set-title">
              <span className="dup-set-type">{group.fileType === "FOLDER" ? "Folders" : group.fileType}</span>
              <span className="dup-set-meta">
                {group.files.length} copies · {formatBytes(group.size)}
              </span>
            </h2>
            <div className="group dup-group">
              {group.files.map((file) => {
                const oldest = [...group.files].sort((left, right) => left.modified - right.modified)[0];
                const newest = [...group.files].sort((left, right) => right.modified - left.modified)[0];
                const flag = file.path === oldest?.path ? "Oldest" : file.path === newest?.path ? "Newest" : formatWhen(file.modified);
                return (
                <label className="dup-item" key={file.path}>
                  <span className="check">
                    <input
                      type="checkbox"
                      checked={selected.has(file.path)}
                      onChange={() => toggle(file.path)}
                      aria-label={`Delete ${file.fileName}`}
                    />
                  </span>
                  <span className="dup-item-body">
                    <span className="dup-item-top">
                      <span className="dup-item-name" title={file.fileName}>
                        {file.fileName}
                      </span>
                      {file.kind === "folder" ? <span className="dup-kind">Folder</span> : null}
                      <span className="dup-item-flag">{flag}</span>
                    </span>
                    <span className="dup-item-path" title={file.path}>
                      {file.path}
                    </span>
                  </span>
                </label>
                );
              })}
            </div>
          </section>
        ))}
      </div>
    </div>
  );
}

function pickKeep(groups: DuplicateGroup[], mode: "oldest" | "newest"): Set<string> {
  const next = new Set<string>();
  for (const group of groups) {
    if (group.files.length === 0) continue;
    const ranked = [...group.files].sort(
      (left, right) => left.modified - right.modified || left.fileName.localeCompare(right.fileName),
    );
    const keep = mode === "oldest" ? ranked[0] : ranked[ranked.length - 1];
    for (const file of group.files) {
      if (file.path !== keep.path) next.add(file.path);
    }
  }
  return next;
}

function scanLabel(progress: ScanProgress | null): string {
  if (!progress) return "Scanning…";
  if (progress.phase === "listing") return "Listing…";
  if (progress.phase === "hashing") return "Hashing…";
  if (progress.phase === "grouping") return "Matching…";
  return "Scanning…";
}

function progressDetail(progress: ScanProgress): string {
  if (progress.phase === "listing") {
    return progress.current > 0 ? `Listing… ${progress.current} items` : "Listing files…";
  }
  if (progress.phase === "hashing") {
    if (progress.total > 0) return `Comparing… ${progress.current}/${progress.total}`;
    return "Comparing…";
  }
  if (progress.phase === "grouping") return "Building duplicate sets…";
  return "Scanning…";
}
