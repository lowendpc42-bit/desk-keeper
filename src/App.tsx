import { useEffect, useState, type ReactNode } from "react";
import { Mark } from "./Mark";
import { Activity } from "./pages/Activity";
import { Desk } from "./pages/Desk";
import { Drawers } from "./pages/Drawers";
import { Duplicates } from "./pages/Duplicates";
import { Inside } from "./pages/Inside";
import { Presets } from "./pages/Presets";
import { Quick } from "./pages/Quick";
import { Setup } from "./pages/Setup";
import {
  explain,
  getConfig,
  loadTaskCount,
  onDragDrop,
  onFileError,
  onFiled,
  onOpenFile,
  onTasksChanged,
  onWatchChanged,
  setWaiting,
  takeLaunchFile,
} from "./lib/api";
import type { AppConfig } from "./lib/types";

type View = "desk" | "drawers" | "inside" | "quick" | "duplicates" | "rules" | "activity";

export function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [view, setView] = useState<View>("desk");
  const [waiting, setWaitingCount] = useState(0);
  const [tasks, setTasks] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [pinned, setPinned] = useState<string[] | null>(null);
  const [dragging, setDragging] = useState(false);

  useEffect(() => {
    getConfig()
      .then((next) => {
        setConfig(next);
        if (!next.setupComplete) setView("desk");
      })
      .catch((err: unknown) => setError(explain(err)));
  }, []);

  useEffect(() => {
    const subscription = onWatchChanged((enabled) => {
      setConfig((current) => (current ? { ...current, watchEnabled: enabled } : current));
    });
    return () => {
      void subscription.then((stop) => stop());
    };
  }, []);

  useEffect(() => {
    void setWaiting(waiting);
  }, [waiting]);

  useEffect(() => {
    if (!config?.setupComplete) return;
    const refresh = () => {
      void loadTaskCount().then(setTasks).catch(() => undefined);
    };
    refresh();
    const filed = onFiled(() => refresh());
    const failed = onFileError(() => refresh());
    const tasks = onTasksChanged(() => refresh());
    return () => {
      void filed.then((stop) => stop());
      void failed.then((stop) => stop());
      void tasks.then((stop) => stop());
    };
  }, [config?.setupComplete, view]);

  useEffect(() => {
    if (!config?.setupComplete) return;
    const opened = onOpenFile((path) => {
      setPinned([path]);
      setView("desk");
    });
    const dropped = onDragDrop((event) => {
      if (event.type === "enter") setDragging(true);
      if (event.type === "leave") setDragging(false);
      if (event.type === "drop") {
        setDragging(false);
        if (event.paths.length > 0) {
          setPinned(event.paths);
          setView("desk");
        }
      }
    });
    void takeLaunchFile().then((path) => {
      if (!path) return;
      setPinned([path]);
      setView("desk");
    });
    return () => {
      void opened.then((stop) => stop());
      void dropped.then((stop) => stop());
    };
  }, [config?.setupComplete]);

  if (error && !config) {
    return (
      <div className="boot">
        <p className="notice">{error}</p>
      </div>
    );
  }

  if (!config) {
    return (
      <div className="boot">
        <Mark />
      </div>
    );
  }

  if (!config.setupComplete) {
    return (
      <Setup
        initial={config}
        onComplete={(next) => {
          setConfig(next);
          setView("desk");
        }}
      />
    );
  }

  return (
    <div className="shell">
      <aside className="rail">
        <div className="brand">
          <Mark />
          <span className="brand-copy">
            <span>Orset</span>
            <span className={`watch-state${config.watchEnabled ? " is-live" : ""}`}>
              {config.watchEnabled ? "Watching" : "Paused"}
            </span>
          </span>
        </div>
        <nav className="nav">
          <RailButton current={view} id="desk" onSelect={setView} count={waiting} icon={<IconDesk />}>
            Desk
          </RailButton>
          <RailButton current={view} id="drawers" onSelect={setView} icon={<IconDrawers />}>
            Drawers
          </RailButton>
          <RailButton current={view} id="inside" onSelect={setView} icon={<IconInside />}>
            Inside
          </RailButton>
          <RailButton current={view} id="quick" onSelect={setView} icon={<IconQuick />}>
            Quick
          </RailButton>
          <RailButton current={view} id="rules" onSelect={setView} icon={<IconRules />}>
            Rules
          </RailButton>
          <RailButton current={view} id="activity" onSelect={setView} icon={<IconActivity />}>
            Activity
          </RailButton>
          <RailButton current={view} id="duplicates" onSelect={setView} icon={<IconDuplicates />}>
            Duplicates
          </RailButton>
          <span className="nav-spacer" />
          <div className="rail-tasks" title={`${tasks} tasks`}>
            <span className="rail-tasks-count">{tasks}</span>
            <span className="rail-tasks-label">tasks</span>
          </div>
        </nav>
      </aside>
      <main className="desk">
        {view === "desk" ? (
          <Desk
            config={config}
            onConfig={setConfig}
            onWaiting={setWaitingCount}
            pinned={pinned}
            onClearPinned={() => setPinned(null)}
          />
        ) : null}
        {view === "drawers" ? <Drawers config={config} /> : null}
        {view === "inside" ? <Inside config={config} /> : null}
        {view === "quick" ? <Quick config={config} onConfig={setConfig} /> : null}
        {view === "duplicates" ? <Duplicates config={config} /> : null}
        {view === "rules" ? <Presets config={config} onConfig={setConfig} /> : null}
        {view === "activity" ? <Activity config={config} onConfig={setConfig} /> : null}
      </main>
      {dragging ? <div className="drop-veil">Drop to file</div> : null}
    </div>
  );
}

function RailButton({
  current,
  id,
  onSelect,
  count,
  icon,
  children,
}: {
  current: View;
  id: View;
  onSelect: (view: View) => void;
  count?: number;
  icon: ReactNode;
  children: string;
}) {
  return (
    <button
      type="button"
      title={children}
      aria-current={current === id ? "page" : undefined}
      onClick={() => onSelect(id)}
    >
      {icon}
      <span>{children}</span>
      {count && count > 0 ? <span className="badge">{count}</span> : null}
    </button>
  );
}

function IconDesk() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="4" y="5" width="16" height="14" rx="2.5" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M4 10.5h16" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  );
}

function IconDrawers() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="4" y="3.5" width="16" height="5" rx="1.4" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <rect x="4" y="9.5" width="16" height="5" rx="1.4" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <rect x="4" y="15.5" width="16" height="5" rx="1.4" fill="none" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  );
}

function IconInside() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="4" y="5" width="16" height="14" rx="2.2" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M8 9.5h8M8 12.5h8M8 15.5h5" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

function IconQuick() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path
        d="M10.2 4.5 5.8 13.2h5.1l-1.3 6.3 7.6-10.2h-5.2L14.8 4.5z"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinejoin="round"
      />
    </svg>
  );
}

function IconDuplicates() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="8" y="7" width="11" height="13" rx="2" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path
        d="M6.5 16.5H5.8A1.8 1.8 0 0 1 4 14.7V5.8A1.8 1.8 0 0 1 5.8 4h8.9A1.8 1.8 0 0 1 16.5 5.8V6.5"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
      />
    </svg>
  );
}

function IconRules() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M4 8h16M4 16h16" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
      <circle cx="9" cy="8" r="2.2" fill="var(--ground)" stroke="currentColor" strokeWidth="1.6" />
      <circle cx="15" cy="16" r="2.2" fill="var(--ground)" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  );
}

function IconActivity() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="7.5" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M12 8.2V12l2.6 1.8" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
