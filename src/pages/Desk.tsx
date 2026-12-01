import { useEffect, useMemo, useState } from "react";
import {
  applyFiles,
  explain,
  folderName,
  onFileError,
  onFiled,
  previewInbox,
  saveConfig,
} from "../lib/api";
import type { AppConfig, PreviewRow } from "../lib/types";

export function Desk({
  config,
  onConfig,
  onWaiting,
}: {
  config: AppConfig;
  onConfig: (config: AppConfig) => void;
  onWaiting: (count: number) => void;
}) {
  const [rows, setRows] = useState<PreviewRow[] | null>(null);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [leaving, setLeaving] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState("All");
  const [error, setError] = useState<string | null>(null);
  const [reading, setReading] = useState(true);
  const [filing, setFiling] = useState(false);
  const [watchError, setWatchError] = useState<string | null>(null);

  async function readInbox() {
    setReading(true);
    setError(null);
    try {
      const result = await previewInbox();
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
    void readInbox();
  }, [
    config.libraryRoot,
    config.unzipAllArchives,
    config.unzipCodeProjects,
    config.watchFolders.join("|"),
    JSON.stringify(config.categories),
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
          row.source === event.source ? { ...row, ready: false, reason: event.message, action: "skip" } : row,
        ) ?? current,
      );
    });
    return () => {
      void done.then((stop) => stop());
      void failed.then((stop) => stop());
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
  const allVisibleSelected = visibleReady.length > 0 && visibleReady.every((row) => selected.has(row.source));

  async function fileSelected() {
    const sources = [...selected].filter((source) => visible.some((row) => row.source === source && row.ready));
    if (sources.length === 0) return;
    setFiling(true);
    setError(null);
    try {
      const records = await applyFiles(sources);
      const failed = new Map(records.filter((record) => record.status === "failed").map((record) => [record.source, record.message]));
      const filed = records.filter((record) => record.status === "done").map((record) => record.source);
      filed.forEach(retire);
      setRows((current) =>
        current?.map((row) =>
          failed.has(row.source)
            ? { ...row, ready: false, reason: failed.get(row.source) ?? row.reason, action: "skip" }
            : row,
        ) ?? current,
      );
    } catch (err) {
      setError(explain(err));
    } finally {
      setFiling(false);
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

  const folders = config.watchFolders.filter(Boolean).join("  ·  ");
  const selectedVisible = visibleReady.filter((row) => selected.has(row.source)).length;
  const live =
    reading ? "Reading" : rows && rows.length === 0 ? "Clear" : `${readyCount} ready`;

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
            <span>Watch</span>
            <input type="checkbox" checked={config.watchEnabled} onChange={() => void toggleWatch()} />
            <span className="switch-face" aria-hidden="true">
              <span />
            </span>
          </label>
          <button type="button" className="ghost" onClick={() => void readInbox()} disabled={reading || filing}>
            Refresh
          </button>
          <button
            type="button"
            className="primary"
            onClick={() => void fileSelected()}
            disabled={filing || selectedVisible === 0}
          >
            {filing ? "Filing…" : selectedVisible > 0 ? `File ${selectedVisible}` : "File"}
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
      <label className="search">
        <SearchIcon />
        <span className="visually-hidden">Search</span>
        <input
          type="text"
          value={query}
          placeholder="Search"
          onChange={(event) => setQuery(event.target.value)}
        />
      </label>
      <div className="filters">
        <div className="filter-row" role="toolbar" aria-label="Filter">
          {filters.map((name) => (
            <button
              key={name}
              type="button"
              aria-pressed={filter === name}
              onClick={() => setFilter(name)}
            >
              {name}
            </button>
          ))}
        </div>
      </div>
      <div className="group">
        {visibleReady.length > 0 ? (
          <label className="row">
            <span className="check">
              <input
                type="checkbox"
                checked={allVisibleSelected}
                onChange={toggleAll}
                aria-label="Select all"
              />
            </span>
            <span className="name">All</span>
          </label>
        ) : null}
        {!reading && visible.length === 0 ? (
          <p className="empty">{rows && rows.length === 0 ? "Clear" : "None"}</p>
        ) : null}
        {visible.map((row) => (
          <article
            className={leaving.has(row.source) ? "row is-leaving" : row.ready ? "row" : "row is-held"}
            key={row.id}
          >
            {row.ready ? (
              <label className="check">
                <input
                  type="checkbox"
                  checked={selected.has(row.source)}
                  onChange={() => toggleOne(row.source)}
                  aria-label={`File ${row.fileName}`}
                />
              </label>
            ) : (
              <span className="hold" aria-hidden="true" />
            )}
            <div className="file">
              <div className="name">{row.fileName}</div>
              {!row.ready ? <div className="reason">{row.reason}</div> : null}
            </div>
            <div className="dest" title={row.destination || undefined}>
              {row.destination ? folderName(row.destination) : ""}
            </div>
          </article>
        ))}
      </div>
    </>
  );
}

function SearchIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="11" cy="11" r="6" fill="none" stroke="currentColor" strokeWidth="1.7" />
      <path d="M15.8 15.8 20 20" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
    </svg>
  );
}
