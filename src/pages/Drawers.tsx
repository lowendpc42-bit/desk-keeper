import { useEffect, useState } from "react";
import { explain, loadShelf, onFiled, revealPath, tally } from "../lib/api";
import type { AppConfig, ShelfRoot } from "../lib/types";

export function Drawers({ config }: { config: AppConfig }) {
  const [roots, setRoots] = useState<ShelfRoot[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [opening, setOpening] = useState<string | null>(null);

  async function readShelf() {
    setError(null);
    try {
      setRoots(await loadShelf());
    } catch (err) {
      setError(explain(err));
    }
  }

  useEffect(() => {
    void readShelf();
    const done = onFiled(() => void readShelf());
    return () => {
      void done.then((stop) => stop());
    };
  }, [config.watchFolders.join("|"), JSON.stringify(config.categories)]);

  async function openFolder(path: string) {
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
          <h1>Drawers</h1>
        </div>
        <div className="actions">
          <button type="button" className="ghost" onClick={() => void readShelf()}>
            Refresh
          </button>
        </div>
      </header>
      {error ? <p className="notice">{error}</p> : null}
      {roots?.map((root) => (
        <section className="block" key={root.path}>
          {roots.length > 1 ? <h2 className="ledger-root" title={root.path}>{root.path}</h2> : null}
          <div className="group">
            {root.drawers.map((drawer) => (
              <article className={drawer.enabled ? "ledger-row" : "ledger-row is-off"} key={drawer.key}>
                <div className="file">
                  <div className="name">{drawer.folderName}</div>
                  {drawer.newest.length > 0 ? (
                    <div className="recent" title={drawer.newest.join(", ")}>
                      {drawer.newest.join("  ·  ")}
                    </div>
                  ) : null}
                </div>
                <div className="tally">{drawer.exists ? tally(drawer.files, drawer.folders) : "—"}</div>
                <button
                  type="button"
                  className="texty"
                  onClick={() => void openFolder(drawer.path)}
                  disabled={!drawer.exists || opening === drawer.path}
                >
                  {opening === drawer.path ? "Opening…" : "Open"}
                </button>
              </article>
            ))}
          </div>
        </section>
      ))}
      {roots?.length === 0 ? <p className="empty">None</p> : null}
    </>
  );
}
