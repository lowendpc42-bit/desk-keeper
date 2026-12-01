import { useEffect, useMemo, useState } from "react";
import { explain, formatAge, formatBytes, loadShelf, onFiled, revealPath, tally } from "../lib/api";
import type { AppConfig, ShelfDrawer, ShelfRoot } from "../lib/types";

export function Inside({ config }: { config: AppConfig }) {
  const [roots, setRoots] = useState<ShelfRoot[] | null>(null);
  const [query, setQuery] = useState("");
  const [drawerFilter, setDrawerFilter] = useState("All");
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

  const filters = useMemo(() => {
    const names = new Set<string>();
    for (const root of roots ?? []) {
      for (const drawer of root.drawers) {
        if ((drawer.entries?.length ?? 0) > 0 || drawer.files + drawer.folders > 0) {
          names.add(drawer.folderName);
        }
      }
    }
    return ["All", ...Array.from(names)];
  }, [roots]);

  useEffect(() => {
    if (drawerFilter !== "All" && !filters.includes(drawerFilter)) {
      setDrawerFilter("All");
    }
  }, [drawerFilter, filters]);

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

  const needle = query.trim().toLowerCase();
  const sections =
    roots?.map((root) => ({
      ...root,
      drawers: root.drawers
        .filter((drawer) => drawerFilter === "All" || drawer.folderName === drawerFilter)
        .map((drawer) => ({
          ...drawer,
          entries: (drawer.entries ?? []).filter((entry) => {
            if (!needle) return true;
            return entry.name.toLowerCase().includes(needle) || entry.path.toLowerCase().includes(needle);
          }),
        }))
        .filter((drawer) => drawer.entries.length > 0),
    })) ?? [];

  const listed = sections.reduce((count, root) => count + root.drawers.reduce((sum, drawer) => sum + drawer.entries.length, 0), 0);
  const total =
    roots?.reduce((count, root) => count + root.drawers.reduce((sum, drawer) => sum + (drawer.entries?.length ?? 0), 0), 0) ?? 0;

  return (
    <>
      <header className="top">
        <div className="title-block">
          <h1>Inside</h1>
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
        <span className="visually-hidden">Search inside drawers</span>
        <input type="text" value={query} placeholder="Search inside drawers" onChange={(event) => setQuery(event.target.value)} />
      </label>
      {filters.length > 1 ? (
        <div className="filters">
          <div className="filter-row" role="toolbar" aria-label="Drawer">
            {filters.map((name) => (
              <button key={name} type="button" aria-pressed={drawerFilter === name} onClick={() => setDrawerFilter(name)}>
                {name}
              </button>
            ))}
          </div>
        </div>
      ) : null}
      {sections
        .filter((root) => root.drawers.length > 0)
        .map((root) => (
          <section className="block" key={root.path}>
            {roots && roots.length > 1 ? (
              <h2 className="ledger-root" title={root.path}>
                {root.path}
              </h2>
            ) : null}
            {root.drawers.map((drawer) => (
              <DrawerBlock key={`${root.path}:${drawer.key}`} drawer={drawer} opening={opening} onOpen={openPath} />
            ))}
          </section>
        ))}
      {roots && listed === 0 ? <p className="empty">{total === 0 ? "Drawers are empty" : "Nothing in this filter"}</p> : null}
    </>
  );
}

function DrawerBlock({
  drawer,
  opening,
  onOpen,
}: {
  drawer: ShelfDrawer;
  opening: string | null;
  onOpen: (path: string) => void;
}) {
  return (
    <div className="pile">
      <h2 className="pile-title">
        <span>{drawer.folderName}</span>
        <span>{tally(drawer.files, drawer.folders)}</span>
      </h2>
      <div className="group">
        {drawer.entries.map((entry) => (
          <article className="ledger-row" key={entry.path}>
            <div className="file">
              <div className="name">{entry.name}</div>
              <div className="meta">
                {entry.folder ? "Folder" : formatBytes(entry.size)}
                {entry.modified > 0 ? ` · ${formatAge(entry.modified)}` : ""}
              </div>
            </div>
            <button type="button" className="texty" onClick={() => onOpen(entry.path)} disabled={opening === entry.path}>
              {opening === entry.path ? "Opening…" : "Show"}
            </button>
          </article>
        ))}
      </div>
    </div>
  );
}
