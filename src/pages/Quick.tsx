import { useState } from "react";
import { baseName, explain, pickFolder, revealPath, saveConfig } from "../lib/api";
import type { AppConfig } from "../lib/types";

export function Quick({ config, onConfig }: { config: AppConfig; onConfig: (config: AppConfig) => void }) {
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [opening, setOpening] = useState<string | null>(null);
  const paths = config.quickPaths ?? [];

  async function persist(next: AppConfig) {
    setBusy(true);
    setError(null);
    try {
      await saveConfig(next);
      onConfig(next);
    } catch (err) {
      setError(explain(err));
    } finally {
      setBusy(false);
    }
  }

  async function addPath() {
    const picked = await pickFolder("Add a quick path");
    if (!picked) return;
    if (paths.some((path) => path.toLowerCase() === picked.toLowerCase())) return;
    await persist({ ...config, quickPaths: [...paths, picked] });
  }

  async function removePath(target: string) {
    await persist({ ...config, quickPaths: paths.filter((path) => path !== target) });
  }

  async function openPath(path: string) {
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

  return (
    <>
      <header className="top">
        <div className="title-block">
          <h1>Quick Path</h1>
        </div>
        <div className="actions">
          <button type="button" className="ghost" onClick={() => void addPath()} disabled={busy}>
            Add path
          </button>
        </div>
      </header>
      {error ? <p className="notice">{error}</p> : null}
      <p className="lead" style={{ paddingLeft: 0 }}>
        Save folders you open often. One click opens them.
      </p>
      {paths.length > 0 ? (
        <div className="group">
          {paths.map((path) => {
            const label = baseName(path) || path;
            return (
              <article className="ledger-row quick-row" key={path}>
                <button type="button" className="quick-open" onClick={() => void openPath(path)} disabled={opening === path} title={path}>
                  <span className="name">{label}</span>
                  <span className="meta">{path}</span>
                </button>
                <button type="button" className="texty is-quiet" onClick={() => void removePath(path)} disabled={busy}>
                  Remove
                </button>
              </article>
            );
          })}
        </div>
      ) : (
        <p className="empty">No quick paths yet</p>
      )}
      <button type="button" className="add" onClick={() => void addPath()} disabled={busy}>
        Add path
      </button>
    </>
  );
}
