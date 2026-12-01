import { useEffect, useState } from "react";
import {
  baseName,
  explain,
  folderName,
  formatWhen,
  loadActivity,
  onFileError,
  onFiled,
  revealPath,
  saveConfig,
  undoLast,
  undoRecord,
} from "../lib/api";
import type { AppConfig, JournalRecord } from "../lib/types";

const FILTERS = ["All", "Done", "Failed", "Undone"] as const;
type ActivityFilter = (typeof FILTERS)[number];

export function Activity({
  config,
  onConfig,
}: {
  config: AppConfig;
  onConfig: (config: AppConfig) => void;
}) {
  const [records, setRecords] = useState<JournalRecord[] | null>(null);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<ActivityFilter>("All");
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState<string | null>(null);
  const [undoing, setUndoing] = useState(false);
  const [opening, setOpening] = useState<string | null>(null);

  async function refresh() {
    try {
      setRecords(await loadActivity());
    } catch (err) {
      setError(explain(err));
    }
  }

  useEffect(() => {
    void refresh();
    const done = onFiled(() => void refresh());
    const failed = onFileError(() => void refresh());
    return () => {
      void done.then((stop) => stop());
      void failed.then((stop) => stop());
    };
  }, []);

  async function undo(id: string) {
    setPending(id);
    setError(null);
    try {
      const updated = await undoRecord(id);
      setRecords((current) => current?.map((record) => (record.id === id ? updated : record)) ?? current);
    } catch (err) {
      setError(explain(err));
    } finally {
      setPending(null);
    }
  }

  async function undoLatest() {
    setUndoing(true);
    setError(null);
    try {
      const result = await undoLast();
      if (result.failed.length > 0) {
        setError(result.failed.map((item) => item.message).join(" · "));
      }
      await refresh();
    } catch (err) {
      setError(explain(err));
    } finally {
      setUndoing(false);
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

  async function restore(path: string) {
    setError(null);
    const next = { ...config, leftFiles: (config.leftFiles ?? []).filter((item) => item !== path) };
    try {
      await saveConfig(next);
      onConfig(next);
    } catch (err) {
      setError(explain(err));
    }
  }

  const needle = query.trim().toLowerCase();
  const left = (config.leftFiles ?? []).filter((path) => !needle || baseName(path).toLowerCase().includes(needle) || path.toLowerCase().includes(needle));
  const visible =
    records?.filter((record) => {
      if (filter !== "All" && record.status !== filter.toLowerCase()) return false;
      if (!needle) return true;
      return (
        baseName(record.source).toLowerCase().includes(needle) ||
        record.destination.toLowerCase().includes(needle) ||
        record.message.toLowerCase().includes(needle)
      );
    }) ?? [];
  const canUndo = records?.some((record) => record.canUndo) ?? false;

  return (
    <>
      <header className="top">
        <div className="title-block">
          <h1>Activity</h1>
        </div>
        <div className="actions">
          <button type="button" className="ghost" onClick={() => void undoLatest()} disabled={!canUndo || undoing || pending !== null}>
            {undoing ? "Undoing…" : "Undo last"}
          </button>
        </div>
      </header>
      {error ? <p className="notice">{error}</p> : null}
      <label className="search">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="11" cy="11" r="6" fill="none" stroke="currentColor" strokeWidth="1.7" />
          <path d="M15.8 15.8 20 20" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
        </svg>
        <span className="visually-hidden">Search</span>
        <input type="text" value={query} placeholder="Search" onChange={(event) => setQuery(event.target.value)} />
      </label>
      <div className="filters">
        <div className="filter-row" role="toolbar" aria-label="Activity">
          {FILTERS.map((name) => (
            <button key={name} type="button" aria-pressed={filter === name} onClick={() => setFilter(name)}>
              {name}
            </button>
          ))}
        </div>
      </div>
      {left.length > 0 && filter === "All" ? (
        <section className="pile">
          <h2 className="pile-title">
            Left
            <span>{left.length}</span>
          </h2>
          <div className="group">
            {left.map((path) => (
              <article className="activity-row" key={path}>
                <div className="file">
                  <div className="name">{baseName(path)}</div>
                  <div className="meta">{path}</div>
                </div>
                <button type="button" className="texty is-quiet" onClick={() => void restore(path)}>
                  Remove
                </button>
              </article>
            ))}
          </div>
        </section>
      ) : null}
      <div className="group">
        {records !== null && visible.length === 0 ? (
          <p className="empty">{records.length === 0 && !needle && filter === "All" ? "No activity yet" : "Nothing in this filter"}</p>
        ) : null}
        {visible.map((record) => {
          const target = record.status === "undone" || !record.destination ? record.source : record.destination;
          return (
            <article className={record.status === "failed" ? "activity-row failed" : "activity-row"} key={record.id}>
              <div className="file">
                <div className="name">{baseName(record.source)}</div>
                {record.status === "failed" ? <div className="reason">{record.message}</div> : null}
              </div>
              <div className="dest" title={record.destination || record.source}>
                {record.destination ? folderName(record.destination) : "—"}
              </div>
              <time className="when" dateTime={new Date(record.at).toISOString()}>
                {formatWhen(record.at)}
              </time>
              <button type="button" className="texty" onClick={() => void show(target)} disabled={!target || opening === target}>
                {opening === target ? "Opening…" : "Show"}
              </button>
              {record.canUndo ? (
                <button type="button" className="texty" onClick={() => void undo(record.id)} disabled={pending === record.id || undoing}>
                  {pending === record.id ? "Undoing…" : "Undo"}
                </button>
              ) : (
                <span className="stays">{record.status === "undone" ? "Undone" : ""}</span>
              )}
            </article>
          );
        })}
      </div>
    </>
  );
}
