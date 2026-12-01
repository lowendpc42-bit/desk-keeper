import { useEffect, useState } from "react";
import { explain, loadShelf, onFiled, revealPath, tally } from "../lib/api";
import type { AppConfig, ShelfRoot } from "../lib/types";

export function Drawers({ config }: { config: AppConfig }) {
  const [roots, setRoots] = useState<ShelfRoot[] | null>(null);
  const [query, setQuery] = useState("");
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
  }, [config.watchFolders.join("|"), JSON.stringify(config.categories), JSON.stringify(config.customDrawers)]);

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

  const needle = query.trim().toLowerCase();
  const sections =
    roots?.map((root) => ({
      ...root,
      drawers: root.drawers.filter((drawer) => {
        if (!needle) return true;
        const names = drawer.names ?? drawer.newest;
        return (
          names.some((name) => name.toLowerCase().includes(needle)) || drawer.folderName.toLowerCase().includes(needle)
        );
      }),
    })) ?? [];
  const listed = sections.reduce((count, root) => count + root.drawers.length, 0);
  const total = roots?.reduce((count, root) => count + root.drawers.length, 0) ?? 0;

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
      <label className="search">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="11" cy="11" r="6" fill="none" stroke="currentColor" strokeWidth="1.7" />
          <path d="M15.8 15.8 20 20" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
        </svg>
        <span className="visually-hidden">Search files</span>
        <input type="text" value={query} placeholder="Search files" onChange={(event) => setQuery(event.target.value)} />
      </label>
      {sections
        .filter((root) => root.drawers.length > 0)
        .map((root) => (
          <section className="block" key={root.path}>
            {roots && roots.length > 1 ? (
              <h2 className="ledger-root" title={root.path}>
                {root.path}
              </h2>
            ) : null}
            <div className="group">
              {root.drawers.map((drawer) => (
                <article className={drawer.enabled ? "ledger-row" : "ledger-row is-off"} key={drawer.key}>
                  <div className="file">
                    <div className="name">{drawer.folderName}</div>
                    {drawer.newest.length > 0 ? (
                      <div className="recent" title={drawer.newest.join(", ")}>
                        {drawer.newest.map((name) => (
                          <div className="recent-line" key={name}>
                            {name}
                          </div>
                        ))}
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
      {roots && listed === 0 ? <p className="empty">{total === 0 ? "No drawers yet" : "Nothing in this filter"}</p> : null}
    </>
  );
}
