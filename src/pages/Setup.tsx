import { useState } from "react";
import { Mark } from "../Mark";
import { explain, pickFolder, saveConfig } from "../lib/api";
import { DRAWERS, type AppConfig, type Categories } from "../lib/types";

const STEPS = ["Folder", "Drawers"];

export function Setup({
  initial,
  onComplete,
}: {
  initial: AppConfig;
  onComplete: (config: AppConfig) => void;
}) {
  const [step, setStep] = useState(0);
  const [folder, setFolder] = useState(initial.watchFolders[0] ?? "");
  const [categories, setCategories] = useState<Categories>(initial.categories);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function chooseFolder() {
    const picked = await pickFolder("Choose the inbox");
    if (picked) setFolder(picked);
  }

  function toggle(key: keyof Categories) {
    setCategories((current) => ({
      ...current,
      [key]: { ...current[key], enabled: !current[key].enabled },
    }));
  }

  function rename(key: keyof Categories, subpath: string) {
    setCategories((current) => ({
      ...current,
      [key]: { ...current[key], subpath },
    }));
  }

  async function finish() {
    setBusy(true);
    setError(null);
    const next: AppConfig = {
      ...initial,
      watchFolders: [folder],
      libraryRoot: folder,
      categories,
      setupComplete: true,
      watchEnabled: false,
    };
    try {
      await saveConfig(next);
      onComplete(next);
    } catch (err) {
      setError(explain(err));
      setBusy(false);
    }
  }

  function nextStep() {
    if (step === 0 && folder.trim() === "") {
      setError("Choose a folder.");
      return;
    }
    setError(null);
    setStep((value) => value + 1);
  }

  return (
    <div className="setup">
      <div className="brand">
        <Mark />
        <span className="brand-copy">
          <span>Orset</span>
          <span className="watch-state">Setup</span>
        </span>
      </div>
      <div className="setup-body">
        <h1>{STEPS[step]}</h1>
        {step === 0 ? (
          <>
            <p className="lead" style={{ paddingLeft: 0 }}>
              Pick any folder. Orset makes drawers inside it and keeps files there.
            </p>
            <div className="group">
              <div className="setting">
                <span className="path" title={folder}>
                  {folder || "None"}
                </span>
                <button type="button" className="texty" onClick={() => void chooseFolder()}>
                  Change
                </button>
              </div>
            </div>
          </>
        ) : null}
        {step === 1 ? (
          <div className="group">
            {DRAWERS.map((drawer) => (
              <div className="setting is-drawer" key={drawer.key}>
                <span className="name">{drawer.label}</span>
                <input
                  className="pathish"
                  aria-label={`${drawer.label} name`}
                  value={categories[drawer.key].subpath}
                  onChange={(event) => rename(drawer.key, event.target.value)}
                />
                <label className="switch">
                  <input
                    type="checkbox"
                    checked={categories[drawer.key].enabled}
                    onChange={() => toggle(drawer.key)}
                    aria-label={drawer.label}
                  />
                  <span className="switch-face" aria-hidden="true">
                    <span />
                  </span>
                </label>
              </div>
            ))}
          </div>
        ) : null}
        {error ? <p className="notice">{error}</p> : null}
      </div>
      <div className="setup-nav">
        <div className="dots" aria-hidden="true">
          {STEPS.map((title, index) => (
            <span key={title} className={index === step ? "is-on" : undefined} />
          ))}
        </div>
        <span className="visually-hidden">
          {step + 1} of {STEPS.length}
        </span>
        <div className="actions">
          {step > 0 ? (
            <button type="button" className="ghost" onClick={() => setStep((value) => value - 1)} disabled={busy}>
              Back
            </button>
          ) : null}
          {step < 1 ? (
            <button type="button" className="primary" onClick={nextStep}>
              Next
            </button>
          ) : (
            <button type="button" className="primary" onClick={() => void finish()} disabled={busy}>
              {busy ? "Saving…" : "Done"}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
