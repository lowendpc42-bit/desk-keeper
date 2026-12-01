import { useState } from "react";
import { baseName, explain, pickFolder, saveConfig } from "../lib/api";
import { DRAWERS, type AppConfig, type Categories, type CustomDrawer, type NameMatch, type NameRule } from "../lib/types";

export function Presets({
  config,
  onConfig,
}: {
  config: AppConfig;
  onConfig: (config: AppConfig) => void;
}) {
  const [draft, setDraft] = useState(config);
  const [error, setError] = useState<string | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState<Set<string>>(new Set());
  const [ignoreDraft, setIgnoreDraft] = useState("");

  const dirty = snapshot(draft) !== snapshot(config);

  function patch(partial: Partial<AppConfig>) {
    setSaved(false);
    setDraft((current) => ({ ...current, ...partial }));
  }

  function setDrawer(key: keyof Categories, partial: Partial<Categories[keyof Categories]>) {
    setSaved(false);
    setDraft((current) => ({
      ...current,
      categories: {
        ...current.categories,
        [key]: { ...current.categories[key], rules: current.categories[key].rules ?? [], ...partial },
      },
    }));
  }

  function setCustom(next: CustomDrawer[]) {
    setSaved(false);
    setDraft((current) => ({ ...current, customDrawers: next }));
  }

  function toggleOpen(id: string) {
    setOpen((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  async function addFolder() {
    const picked = await pickFolder("Add a watched folder");
    if (!picked) return;
    if (draft.watchFolders.some((folder) => folder.toLowerCase() === picked.toLowerCase())) return;
    patch({ watchFolders: [...draft.watchFolders, picked] });
  }

  function addIgnore() {
    const value = ignoreDraft.trim();
    if (!value) return;
    if ((draft.ignore ?? []).some((item) => item.toLowerCase() === value.toLowerCase())) {
      setIgnoreDraft("");
      return;
    }
    patch({ ignore: [...(draft.ignore ?? []), value] });
    setIgnoreDraft("");
  }

  async function save() {
    setBusy(true);
    setError(null);
    setWarning(null);
    try {
      const result = await saveConfig(draft);
      onConfig(draft);
      setSaved(true);
      setWarning(result.autostartWarning);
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
          {dirty ? <span className="status-note is-unsaved">Unsaved</span> : saved ? <span className="status-note">Saved</span> : null}
          <button type="button" className="primary" onClick={() => void save()} disabled={!dirty || busy}>
            {busy ? "Saving…" : "Save"}
          </button>
        </div>
      </header>

      <nav className="anchors" aria-label="On this page">
        <button type="button" onClick={() => jump("folders")}>
          Folders
        </button>
        <button type="button" onClick={() => jump("drawers")}>
          Drawers
        </button>
        <button type="button" onClick={() => jump("behavior")}>
          Behavior
        </button>
      </nav>

      {error ? <p className="notice">{error}</p> : null}
      {warning ? <p className="warning">{warning}</p> : null}

      <section className="block" id="folders">
        <h2>Folders</h2>
        <p className="lead">Each folder gets its own drawers. Files stay inside the folder they came from.</p>
        <div className="group">
          {draft.watchFolders.map((folder) => (
            <div className="setting" key={folder}>
              <span className="path" title={folder}>
                {folder}
              </span>
              <button
                type="button"
                className="texty is-quiet"
                onClick={() => patch({ watchFolders: draft.watchFolders.filter((item) => item !== folder) })}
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

      <section className="block" id="drawers">
        <h2>Drawers</h2>
        <p className="lead">The first matching rule wins.</p>
        <div className="drawer-stack">
          {DRAWERS.map((drawer) => {
            const setting = draft.categories[drawer.key];
            const opened = open.has(drawer.key);
            return (
              <div className="group" key={drawer.key}>
                <div className="setting is-drawer">
                  <span className="name">{drawer.label}</span>
                  <input
                    className="pathish"
                    aria-label={`${drawer.label} name`}
                    value={setting.subpath}
                    onChange={(event) => setDrawer(drawer.key, { subpath: event.target.value })}
                  />
                  <button type="button" className="texty" aria-expanded={opened} onClick={() => toggleOpen(drawer.key)}>
                    Rules
                  </button>
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={setting.enabled}
                      onChange={() => setDrawer(drawer.key, { enabled: !setting.enabled })}
                      aria-label={drawer.label}
                    />
                    <span className="switch-face" aria-hidden="true">
                      <span />
                    </span>
                  </label>
                </div>
                {opened ? <RuleList rules={setting.rules ?? []} onChange={(rules) => setDrawer(drawer.key, { rules })} /> : null}
              </div>
            );
          })}
          {(draft.customDrawers ?? []).map((drawer) => {
            const opened = open.has(drawer.id);
            return (
              <div className="group" key={drawer.id}>
                <div className="setting is-drawer is-custom">
                  <input
                    className="pathish"
                    aria-label="Drawer name"
                    placeholder="Drawer name"
                    value={drawer.name}
                    onChange={(event) =>
                      setCustom(draft.customDrawers.map((item) => (item.id === drawer.id ? { ...item, name: event.target.value } : item)))
                    }
                  />
                  <button type="button" className="texty" aria-expanded={opened} onClick={() => toggleOpen(drawer.id)}>
                    Rules
                  </button>
                  <button type="button" className="texty is-quiet" onClick={() => setCustom(draft.customDrawers.filter((item) => item.id !== drawer.id))}>
                    Remove
                  </button>
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={drawer.enabled}
                      onChange={() =>
                        setCustom(draft.customDrawers.map((item) => (item.id === drawer.id ? { ...item, enabled: !item.enabled } : item)))
                      }
                      aria-label={drawer.name || "Drawer"}
                    />
                    <span className="switch-face" aria-hidden="true">
                      <span />
                    </span>
                  </label>
                </div>
                {opened ? (
                  <RuleList
                    rules={drawer.rules ?? []}
                    onChange={(rules) => setCustom(draft.customDrawers.map((item) => (item.id === drawer.id ? { ...item, rules } : item)))}
                  />
                ) : null}
              </div>
            );
          })}
          <div className="group">
            <button type="button" className="add" onClick={() => setCustom([...(draft.customDrawers ?? []), blankDrawer(draft)])}>
              Add drawer
            </button>
          </div>
        </div>
      </section>

      <section className="block" id="behavior">
        <h2>Behavior</h2>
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
              <input type="checkbox" checked={draft.launchAtLogin} onChange={() => patch({ launchAtLogin: !draft.launchAtLogin })} />
              <span className="switch-face" aria-hidden="true">
                <span />
              </span>
            </span>
          </label>
          <label className="setting">
            <span>Start in tray</span>
            <span className="switch">
              <input type="checkbox" checked={draft.startInTray ?? false} onChange={() => patch({ startInTray: !draft.startInTray })} />
              <span className="switch-face" aria-hidden="true">
                <span />
              </span>
            </span>
          </label>
          <label className="setting">
            <span>Ask before filing</span>
            <span className="switch">
              <input
                type="checkbox"
                checked={draft.askBeforeWatch ?? true}
                onChange={() => patch({ askBeforeWatch: !(draft.askBeforeWatch ?? true) })}
              />
              <span className="switch-face" aria-hidden="true">
                <span />
              </span>
            </span>
          </label>
          <label className="setting">
            <span>Unpack all archives</span>
            <span className="switch">
              <input type="checkbox" checked={draft.unzipAllArchives} onChange={() => patch({ unzipAllArchives: !draft.unzipAllArchives })} />
              <span className="switch-face" aria-hidden="true">
                <span />
              </span>
            </span>
          </label>
          <label className="setting">
            <span>Unpack code projects</span>
            <span className="switch">
              <input
                type="checkbox"
                checked={draft.unzipCodeProjects}
                onChange={() => patch({ unzipCodeProjects: !draft.unzipCodeProjects })}
              />
              <span className="switch-face" aria-hidden="true">
                <span />
              </span>
            </span>
          </label>
        </div>

        <h2 className="subhead">Ignore</h2>
        <p className="lead">A name or an extension. A match stays in the folder and stays off the desk.</p>
        <div className="group">
          {(draft.ignore ?? []).map((pattern) => (
            <div className="setting" key={pattern}>
              <span className="name">{pattern}</span>
              <button type="button" className="texty is-quiet" onClick={() => patch({ ignore: draft.ignore.filter((item) => item !== pattern) })}>
                Remove
              </button>
            </div>
          ))}
          <div className="setting is-add">
            <input
              className="pathish"
              aria-label="Name or extension to ignore"
              placeholder=".dmg or notes.txt"
              value={ignoreDraft}
              onChange={(event) => setIgnoreDraft(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  addIgnore();
                }
              }}
            />
            <button type="button" className="texty" onClick={addIgnore}>
              Add
            </button>
          </div>
        </div>

        {(draft.leftFiles ?? []).length > 0 ? (
          <>
            <h2 className="subhead">Left files</h2>
            <div className="group">
              {draft.leftFiles.map((path) => (
                <div className="setting" key={path}>
                  <span className="name" title={path}>
                    {baseName(path)}
                  </span>
                  <button
                    type="button"
                    className="texty is-quiet"
                    onClick={() => patch({ leftFiles: draft.leftFiles.filter((item) => item !== path) })}
                  >
                    Remove
                  </button>
                </div>
              ))}
            </div>
          </>
        ) : null}
      </section>
    </div>
  );
}

function RuleList({ rules, onChange }: { rules: NameRule[]; onChange: (rules: NameRule[]) => void }) {
  return (
    <>
      {rules.map((rule) => (
        <div className="setting is-rule" key={rule.id}>
          <select
            className="rule-kind"
            aria-label="Match by"
            value={rule.kind}
            onChange={(event) =>
              onChange(rules.map((item) => (item.id === rule.id ? { ...item, kind: asKind(event.target.value) } : item)))
            }
          >
            <option value="prefix">Prefix</option>
            <option value="suffix">Suffix</option>
            <option value="extension">Extension</option>
          </select>
          <input
            className="pathish"
            aria-label={rule.kind === "prefix" ? "Name prefix" : rule.kind === "suffix" ? "Name suffix" : "Extension"}
            placeholder={rule.kind === "prefix" ? "invoice" : rule.kind === "suffix" ? "_final" : ".pdf"}
            value={rule.value}
            onChange={(event) => onChange(rules.map((item) => (item.id === rule.id ? { ...item, value: event.target.value } : item)))}
          />
          <button type="button" className="texty is-quiet" onClick={() => onChange(rules.filter((item) => item.id !== rule.id))}>
            Remove
          </button>
        </div>
      ))}
      <button type="button" className="add" onClick={() => onChange([...rules, { id: uid(), kind: "prefix", value: "" }])}>
        Add rule
      </button>
    </>
  );
}

function asKind(value: string): NameMatch {
  if (value === "suffix" || value === "extension") return value;
  return "prefix";
}

function jump(id: string) {
  document.getElementById(id)?.scrollIntoView({ behavior: "smooth", block: "start" });
}

function snapshot(config: AppConfig) {
  return JSON.stringify({
    watchFolders: config.watchFolders,
    categories: config.categories,
    customDrawers: config.customDrawers ?? [],
    settleSeconds: config.settleSeconds,
    launchAtLogin: config.launchAtLogin,
    unzipAllArchives: config.unzipAllArchives,
    unzipCodeProjects: config.unzipCodeProjects,
    ignore: config.ignore ?? [],
    leftFiles: config.leftFiles ?? [],
    startInTray: config.startInTray ?? false,
    askBeforeWatch: config.askBeforeWatch ?? true,
  });
}

function blankDrawer(draft: AppConfig): CustomDrawer {
  const used = new Set(
    [
      ...Object.values(draft.categories).map((setting) => setting.subpath),
      ...(draft.customDrawers ?? []).map((drawer) => drawer.name),
      "4. Unzip",
      "unzip",
    ].map((name) => name.trim().toLowerCase()),
  );
  let number = 10;
  let name = `${number}. Drawer`;
  while (used.has(name.toLowerCase())) {
    number += 1;
    name = `${number}. Drawer`;
  }
  return { id: uid(), name, enabled: true, rules: [] };
}

function uid(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") return crypto.randomUUID();
  return `id-${Date.now().toString(36)}-${Math.random().toString(16).slice(2)}`;
}
