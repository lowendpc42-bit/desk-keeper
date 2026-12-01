import { useEffect, useState, type ReactNode } from "react";
import { Activity } from "./pages/Activity";
import { Desk } from "./pages/Desk";
import { Drawers } from "./pages/Drawers";
import { Presets } from "./pages/Presets";
import { Setup } from "./pages/Setup";
import { explain, getConfig, onWatchChanged } from "./lib/api";
import type { AppConfig } from "./lib/types";

type View = "desk" | "drawers" | "rules" | "activity";

export function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [view, setView] = useState<View>("desk");
  const [waiting, setWaiting] = useState(0);
  const [error, setError] = useState<string | null>(null);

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
          <span>Desk Keeper</span>
        </div>
        <nav className="nav">
          <RailButton current={view} id="desk" onSelect={setView} count={waiting} icon={<IconDesk />}>
            Desk
          </RailButton>
          <RailButton current={view} id="drawers" onSelect={setView} icon={<IconDrawers />}>
            Drawers
          </RailButton>
          <RailButton current={view} id="rules" onSelect={setView} icon={<IconRules />}>
            Rules
          </RailButton>
          <RailButton current={view} id="activity" onSelect={setView} icon={<IconActivity />}>
            Activity
          </RailButton>
        </nav>
      </aside>
      <main className="desk">
        {view === "desk" ? <Desk config={config} onConfig={setConfig} onWaiting={setWaiting} /> : null}
        {view === "drawers" ? <Drawers config={config} /> : null}
        {view === "rules" ? <Presets config={config} onConfig={setConfig} /> : null}
        {view === "activity" ? <Activity /> : null}
      </main>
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
    <button type="button" aria-current={current === id ? "page" : undefined} onClick={() => onSelect(id)}>
      {icon}
      <span>{children}</span>
      {count && count > 0 ? <span className="badge">{count}</span> : null}
    </button>
  );
}

function Mark() {
  return (
    <svg className="mark" viewBox="0 0 28 28" aria-hidden="true">
      <rect width="28" height="28" rx="8" fill="rgba(255,255,255,0.08)" />
      <path d="M8 15.5h12" stroke="#fff" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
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

function IconRules() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M4 8h16M4 16h16" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
      <circle cx="9" cy="8" r="2.2" fill="var(--rail)" stroke="currentColor" strokeWidth="1.6" />
      <circle cx="15" cy="16" r="2.2" fill="var(--rail)" stroke="currentColor" strokeWidth="1.6" />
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
