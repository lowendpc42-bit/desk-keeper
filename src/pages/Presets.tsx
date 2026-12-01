import { useState } from "react";
import { explain, pickFolder, saveConfig } from "../lib/api";
import { DRAWERS, type AppConfig, type Categories } from "../lib/types";

export function Presets({
  config,
  onConfig,
}: {
  config: AppConfig;
  onConfig: (config: AppConfig) => void;
}) {
  const [draft, setDraft] = useState(config);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  function patch(partial: Partial<AppConfig>) {
    setDraft((current) => ({ ...current, ...partial }));
  }

  function setDrawer(key: keyof Categories, partial: Partial<Categories[keyof Categories]>) {
    setDraft((current) => ({
      ...current,
      categories: {
        ...current.categories,
        [key]: { ...current.categories[key], ...partial },
      },
    }));
  }

  async function addFolder() {
    const picked = await pickFolder("Add a watched folder");
    if (!picked) return;
    if (draft.watchFolders.some((folder) => folder.toLowerCase() === picked.toLowerCase())) return;
    patch({ watchFolders: [...draft.watchFolders, picked] });
  }

  async function save() {
    setBusy(true);
    setError(null);
    setNote(null);
    try {
      const result = await saveConfig(draft);
      onConfig(draft);
      setNote(result.autostartWarning ?? "Saved");
    } catch (err) {
      setError(explain(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="form-grid">
      <header className="top">
        <div className="title-block">
          <h1>Rules</h1>
        </div>
        <div className="actions">
          <button type="button" className="primary" onClick={() => void save()} disabled={busy}>
            {busy ? "Saving…" : "Save"}
          </button>
        </div>
      </header>

      {error ? <p className="notice">{error}</p> : null}
      {note ? <p className="warning">{note}</p> : null}

      <section className="block">
        <h2>Folders</h2>
        <div className="group">
          {draft.watchFolders.map((folder) => (
            <div className="setting" key={folder}>
              <span className="path" title={folder}>
                {folder}
              </span>
              <button
                type="button"
                className="texty is-quiet"
                onClick={() =>
                  patch({ watchFolders: draft.watchFolders.filter((item) => item !== folder) })
                }
                disabled={draft.watchFolders.length === 1}
              >
                Remove
              </button>
            </div>
          ))}
          <button type="button" className="add" onClick={() => void addFolder()}>
            Add folder
          </button>
        </div>
      </section>

      <section className="block">
        <h2>Drawers</h2>
        <div className="group">
          {DRAWERS.map((drawer) => (
            <div className="setting" key={drawer.key}>
              <span className="name">{drawer.label}</span>
              <input
                className="pathish"
                aria-label={`${drawer.label} folder`}
                value={draft.categories[drawer.key].subpath}
                onChange={(event) => setDrawer(drawer.key, { subpath: event.target.value })}
              />
              <label className="switch">
                <input
                  type="checkbox"
                  checked={draft.categories[drawer.key].enabled}
                  onChange={() => setDrawer(drawer.key, { enabled: !draft.categories[drawer.key].enabled })}
                  aria-label={drawer.label}
                />
                <span className="switch-face" aria-hidden="true">
                  <span />
                </span>
              </label>
            </div>
          ))}
        </div>
      </section>

      <section className="block">
        <div className="group">
          <label className="setting">
            <span>Settle</span>
            <span className="value">
              <input
                type="number"
                min={1}
                max={300}
                aria-label="Settle seconds"
                value={draft.settleSeconds}
                onChange={(event) => patch({ settleSeconds: Number(event.target.value) })}
              />
              <span>sec</span>
            </span>
          </label>
          <label className="setting">
            <span>Launch at login</span>
            <span className="switch">
              <input
                type="checkbox"
                checked={draft.launchAtLogin}
                onChange={() => patch({ launchAtLogin: !draft.launchAtLogin })}
              />
              <span className="switch-face" aria-hidden="true">
                <span />
              </span>
            </span>
          </label>
        </div>
      </section>
    </div>
  );
}
