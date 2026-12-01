import { useEffect, useState } from "react";
import { baseName, explain, folderName, formatWhen, loadActivity, onFileError, onFiled, undoRecord } from "../lib/api";
import type { JournalRecord } from "../lib/types";

export function Activity() {
  const [records, setRecords] = useState<JournalRecord[] | null>(null);
  const [query, setQuery] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState<string | null>(null);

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

  const needle = query.trim().toLowerCase();
  const visible =
    records?.filter((record) => {
      if (!needle) return true;
      return (
        baseName(record.source).toLowerCase().includes(needle) ||
        record.destination.toLowerCase().includes(needle) ||
        record.message.toLowerCase().includes(needle)
      );
    }) ?? [];

  return (
    <>
      <header className="top">
        <div className="title-block">
          <h1>Activity</h1>
        </div>
      </header>
      {error ? <p className="notice">{error}</p> : null}
      <label className="search">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="11" cy="11" r="6" fill="none" stroke="currentColor" strokeWidth="1.7" />
          <path d="M15.8 15.8 20 20" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
        </svg>
        <span className="visually-hidden">Search</span>
        <input
          type="text"
          value={query}
          placeholder="Search"
          onChange={(event) => setQuery(event.target.value)}
        />
      </label>
      <div className="group">
        {records !== null && visible.length === 0 ? <p className="empty">None</p> : null}
        {visible.map((record) => (
          <article className={record.status === "failed" ? "activity-row failed" : "activity-row"} key={record.id}>
            <div className="file">
              <div className="name">{baseName(record.source)}</div>
              {record.status === "failed" ? <div className="reason">{record.message}</div> : null}
            </div>
            <div className="dest" title={record.destination || undefined}>
              {record.destination ? folderName(record.destination) : "—"}
            </div>
            <time className="when" dateTime={new Date(record.at).toISOString()}>
              {formatWhen(record.at)}
            </time>
            {record.canUndo ? (
              <button type="button" className="texty" onClick={() => void undo(record.id)} disabled={pending === record.id}>
                {pending === record.id ? "Undoing…" : "Undo"}
              </button>
            ) : (
              <span className="stays">{record.status === "undone" ? "Undone" : ""}</span>
            )}
          </article>
        ))}
      </div>
    </>
  );
}
