import { useEffect, useMemo, useState } from "react";
import {
  applyFiles,
  baseName,
  explain,
  folderName,
  formatAge,
  formatBytes,
  onFileError,
  onFileProgress,
  onFiled,
  previewInbox,
  previewPaths,
  revealPath,
  saveConfig,
} from "../lib/api";
import type { AppConfig, PreviewRow } from "../lib/types";

type SortKey = "Name" | "Size" | "Newest";

export function Desk({
  config,
  onConfig,
  onWaiting,
  pinned,
  onClearPinned,
}: {
  config: AppConfig;
  onConfig: (config: AppConfig) => void;
  onWaiting: (count: number) => void;
  pinned: string[] | null;
  onClearPinned: () => void;
}) {
  const [rows, setRows] = useState<PreviewRow[] | null>(null);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [leaving, setLeaving] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState("All");
  const [sort, setSort] = useState<SortKey>("Name");
  const [error, setError] = useState<string | null>(null);
  const [reading, setReading] = useState(true);
  const [filing, setFiling] = useState(false);
  const [progress, setProgress] = useState<{ current: number; total: number } | null>(null);
  const [watchError, setWatchError] = useState<string | null>(null);
  const [opening, setOpening] = useState<string | null>(null);

  async function readInbox(paths: string[] | null) {
    setReading(true);
    setError(null);
    try {
      const result = paths && paths.length > 0 ? await previewPaths(paths) : await previewInbox();
      setRows(result.rows);
      setWarnings(result.warnings);
      setSelected(new Set(result.rows.filter((row) => row.ready).map((row) => row.source)));
    } catch (err) {
      setError(`${explain(err)} Try the preview again.`);
    } finally {
      setReading(false);
    }
  }

  useEffect(() => {
    void readInbox(pinned);
  }, [
    pinned?.join("|"),
    config.libraryRoot,
    config.unzipAllArchives,
    config.unzipCodeProjects,
    config.watchFolders.join("|"),
    JSON.stringify(config.categories),
    JSON.stringify(config.customDrawers),
    JSON.stringify(config.ignore),
    JSON.stringify(config.leftFiles),
  ]);

  useEffect(() => {
    onWaiting(rows?.filter((row) => row.ready).length ?? 0);
  }, [rows, onWaiting]);

  useEffect(() => {
    const done = onFiled((event) => {
      retire(event.source);
    });
    const failed = onFileError((event) => {
      setRows((current) =>
        current?.map((row) =>
          row.source === event.source ? { ...row, ready: false, reason: event.message, action: "skip", renamed: false } : row,
        ) ?? current,
      );
    });
    const ticking = onFileProgress((next) => setProgress(next));
    return () => {
      void done.then((stop) => stop());
      void failed.then((stop) => stop());
      void ticking.then((stop) => stop());
    };
  }, []);

  function retire(source: string) {
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reduce) {
      setRows((current) => current?.filter((row) => row.source !== source) ?? current);
    } else {
      setLeaving((current) => new Set(current).add(source));
      window.setTimeout(() => {
        setRows((current) => current?.filter((row) => row.source !== source) ?? current);
        setLeaving((current) => {
          const next = new Set(current);
          next.delete(source);
          return next;
        });
      }, 240);
    }
    setSelected((current) => {
      const next = new Set(current);
      next.delete(source);
      return next;
    });
  }

  const readyCount = rows?.filter((row) => row.ready).length ?? 0;
  const filters = useMemo(() => {
    const names = new Set(rows?.map((row) => row.category) ?? []);
    return ["All", ...names];
  }, [rows]);

  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return (rows ?? []).filter((row) => {
      if (filter !== "All" && row.category !== filter) return false;
      if (!needle) return true;
      return row.fileName.toLowerCase().includes(needle) || row.reason.toLowerCase().includes(needle);
    });
  }, [rows, query, filter]);

  const visibleReady = visible.filter((row) => row.ready);
  const visibleWaiting = visible.filter((row) => !row.ready);
  const allVisibleSelected = visibleReady.length > 0 && visibleReady.every((row) => selected.has(row.source));
  const groups = useMemo(() => groupReady(visibleReady, sort), [visibleReady, sort]);

  async function fileSelected() {
    if (filing) return;
    const sources = [...selected].filter((source) => visibleReady.some((row) => row.source === source));
    if (sources.length === 0) return;
    setFiling(true);
    setProgress({ current: 1, total: sources.length });
    setError(null);
    try {
      const records = await applyFiles(sources);
      const failed = new Map(records.filter((record) => record.status === "failed").map((record) => [record.source, record.message]));
      const filed = records.filter((record) => record.status === "done").map((record) => record.source);
      filed.forEach(retire);
      setRows((current) =>
        current?.map((row) =>
          failed.has(row.source)
            ? { ...row, ready: false, reason: failed.get(row.source) ?? row.reason, action: "skip", renamed: false }
            : row,
        ) ?? current,
      );
    } catch (err) {
      setError(explain(err));
    } finally {
      setFiling(false);
      setProgress(null);
    }
  }

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
        event.preventDefault();
        void fileSelected();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  async function toggleWatch() {
    setWatchError(null);
    const next = { ...config, watchEnabled: !config.watchEnabled };
    try {
      await saveConfig(next);
      onConfig(next);
    } catch (err) {
      setWatchError(explain(err));
      onConfig({ ...config, watchEnabled: false });
    }
  }

  function toggleAll() {
    setSelected((current) => {
      const next = new Set(current);
      if (allVisibleSelected) visibleReady.forEach((row) => next.delete(row.source));
      else visibleReady.forEach((row) => next.add(row.source));
      return next;
    });
  }

  function toggleOne(source: string) {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(source)) next.delete(source);
      else next.add(source);
      return next;
    });
  }

  async function leave(source: string) {
    const already = (config.leftFiles ?? []).some((path) => path.toLowerCase() === source.toLowerCase());
    if (already) return;
    const next = { ...config, leftFiles: [...(config.leftFiles ?? []), source] };
    setError(null);
    try {
      await saveConfig(next);
      onConfig(next);
    } catch (err) {
      setError(explain(err));
    }
  }

  async function show(path: string) {
    setOpening(path);
    setError(null);
    try {
      await revealPath(path);
    } catch (err) {
      setError(explain(err));
    } finally {
      setOpening(null);
    }
  }

  function refresh() {
    if (pinned && pinned.length > 0) {
      onClearPinned();
      return;
    }
    void readInbox(null);
  }

  const folders = config.watchFolders.filter(Boolean).join("  ·  ");
  const selectedVisible = visibleReady.filter((row) => selected.has(row.source)).length;
  const folderLabel = baseName(config.watchFolders.find(Boolean) || "Downloads") || "Downloads";
  const live = reading ? "Reading" : rows && rows.length === 0 ? "Clear" : `${readyCount} ready`;
  const fileLabel =
    filing && progress ? `Filing ${progress.current}/${progress.total}` : filing ? "Filing…" : selectedVisible > 0 ? `File ${selectedVisible}` : "File";

  return (
    <>
      <header className="top">
        <div className="title-block">
          <h1>Desk</h1>
          <p className="path" title={folders}>
            {folders}
          </p>
        </div>
        <div className="actions">
          <label className="switch">
            <span>{config.watchEnabled ? "Watching" : "Paused"}</span>
            <input type="checkbox" checked={config.watchEnabled} onChange={() => void toggleWatch()} />
            <span className="switch-face" aria-hidden="true">
              <span />
            </span>
          </label>
          <button type="button" className="ghost" onClick={refresh} disabled={reading || filing}>
            Refresh
          </button>
          <button type="button" className="primary" onClick={() => void fileSelected()} disabled={filing || selectedVisible === 0}>
            {fileLabel}
          </button>
        </div>
      </header>
      <p className="visually-hidden" aria-live="polite">
        {live}
      </p>
      {error ? <p className="notice">{error}</p> : null}
      {watchError ? <p className="notice">{watchError}</p> : null}
      {warnings.map((warning) => (
        <p className="warning" key={warning}>
          {warning}
        </p>
      ))}
      {pinned && pinned.length > 0 ? (
        <p className="lead pin-note">Showing {pinned.length === 1 ? "this file" : `${pinned.length} files`}</p>
      ) : null}
      <label className="search">
        <SearchIcon />
        <span className="visually-hidden">Search</span>
        <input type="text" value={query} placeholder="Search" onChange={(event) => setQuery(event.target.value)} />
      </label>
      <div className="filters">
        <div className="filter-row" role="toolbar" aria-label="Filter">
          {filters.map((name) => (
            <button key={name} type="button" aria-pressed={filter === name} onClick={() => setFilter(name)}>
              {name}
            </button>
          ))}
        </div>
        <div className="filter-row is-sort" role="toolbar" aria-label="Sort">
          {(["Name", "Size", "Newest"] as SortKey[]).map((name) => (
            <button key={name} type="button" aria-pressed={sort === name} onClick={() => setSort(name)}>
              {name}
            </button>
          ))}
        </div>
      </div>
      {!reading && visible.length === 0 ? (
        <p className="empty">{rows && rows.length === 0 ? (pinned ? "Nothing to file" : `${folderLabel} is clear`) : "Nothing in this filter"}</p>
      ) : null}
      {visibleReady.length > 0 ? (
        <section className="pile">
          <h2 className="pile-title">
            Ready to file
            <span>{visibleReady.length}</span>
          </h2>
          <div className="group is-bar">
            <label className="row">
              <span className="check">
                <input type="checkbox" checked={allVisibleSelected} onChange={toggleAll} aria-label="Select all" />
              </span>
              <span className="name">All</span>
            </label>
          </div>
          {groups.map(([name, items]) => (
            <div className="group" key={name}>
              <div className="section-head">
                <span>{name}</span>
                <span>{items.length}</span>
              </div>
              {items.map((row) => (
                <FileRow
                  key={row.id}
                  row={row}
                  leaving={leaving.has(row.source)}
                  selected={selected.has(row.source)}
                  opening={opening === row.source}
                  onToggle={() => toggleOne(row.source)}
                  onShow={() => void show(row.source)}
                  onLeave={() => void leave(row.source)}
                />
              ))}
            </div>
          ))}
        </section>
      ) : null}
      {visibleWaiting.length > 0 ? (
        <section className="pile">
          <h2 className="pile-title">
            Waiting
            <span>{visibleWaiting.length}</span>
          </h2>
          <div className="group">
            {visibleWaiting.map((row) => (
              <FileRow
                key={row.id}
                row={row}
                leaving={leaving.has(row.source)}
                selected={false}
                opening={opening === row.source}
                onToggle={() => undefined}
                onShow={() => void show(row.source)}
              />
            ))}
          </div>
        </section>
      ) : null}
    </>
  );
}

function FileRow({
  row,
  leaving,
  selected,
  opening,
  onToggle,
  onShow,
  onLeave,
}: {
  row: PreviewRow;
  leaving: boolean;
  selected: boolean;
  opening: boolean;
  onToggle: () => void;
  onShow: () => void;
  onLeave?: () => void;
}) {
  const held = !row.ready && row.reason !== "Left" && row.reason !== "Still downloading";
  return (
    <article className={leaving ? "row is-leaving" : row.ready ? "row" : "row is-held"}>
      {row.ready ? (
        <label className="check">
          <input type="checkbox" checked={selected} onChange={onToggle} aria-label={`File ${row.fileName}`} />
        </label>
      ) : held ? (
        <span className="hold" aria-hidden="true" />
      ) : (
        <span className="hold-slot" aria-hidden="true" />
      )}
      <div className="file">
        <div className="name">{row.fileName}</div>
        <div className="meta">{rowMeta(row)}</div>
        {row.renamed ? <div className="meta">Renamed to {baseName(row.destination)}</div> : null}
        {!row.ready ? <div className={held ? "reason" : "meta"}>{row.reason}</div> : null}
      </div>
      <div className="dest" title={row.destination || undefined}>
        {row.destination ? folderName(row.destination) : ""}
      </div>
      <button type="button" className="texty" onClick={onShow} disabled={opening}>
        {opening ? "Opening…" : "Show"}
      </button>
      {onLeave ? (
        <button type="button" className="texty is-quiet" onClick={onLeave}>
          Leave
        </button>
      ) : (
        <span />
      )}
    </article>
  );
}

function groupReady(rows: PreviewRow[], sort: SortKey) {
  const sorted = [...rows].sort((left, right) => compareRows(left, right, sort));
  const groups = new Map<string, PreviewRow[]>();
  for (const row of sorted) {
    const name = row.destination ? folderName(row.destination) : "Desk";
    const list = groups.get(name) ?? [];
    list.push(row);
    groups.set(name, list);
  }
  return [...groups.entries()].sort((left, right) => left[0].localeCompare(right[0]));
}

function compareRows(left: PreviewRow, right: PreviewRow, sort: SortKey) {
  if (sort === "Size") return right.size - left.size || left.fileName.localeCompare(right.fileName);
  if (sort === "Newest") return right.modified - left.modified || left.fileName.localeCompare(right.fileName);
  return left.fileName.localeCompare(right.fileName, undefined, { sensitivity: "base" });
}

function rowMeta(row: PreviewRow) {
  const bits: string[] = [];
  if (row.folder) bits.push("Folder");
  else {
    bits.push(formatBytes(row.size));
    const extension = fileExtension(row.fileName);
    if (extension) bits.push(extension);
  }
  if (row.modified > 0) bits.push(formatAge(row.modified));
  return bits.join(" · ");
}

function fileExtension(fileName: string) {
  const lower = fileName.toLowerCase();
  if (lower.endsWith(".tar.gz")) return "TAR.GZ";
  const dot = fileName.lastIndexOf(".");
  if (dot <= 0 || dot === fileName.length - 1) return "File";
  return fileName.slice(dot + 1).toUpperCase();
}

function SearchIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="11" cy="11" r="6" fill="none" stroke="currentColor" strokeWidth="1.7" />
      <path d="M15.8 15.8 20 20" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
    </svg>
  );
}
