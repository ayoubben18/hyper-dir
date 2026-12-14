import { type ReactNode, useRef, useState } from "react";
import {
  type Appearance,
  alwaysOn,
  type CoreError,
  type Density,
  type DiffStyle,
  type Integration,
  type IntegrationStatus,
  integrations,
  type SettingsChanges,
  settings,
  type TextSize,
  type ThemeEntry,
  type ThemeKind,
  type ThemeStatus,
  themes,
  useCommand,
  useResource,
} from "../core";
import { DIFF_STYLES, SIDE_BY_SIDE_MIN } from "../reader/diff/style";
import { acceleratorOf, glyphsOf } from "./hotkey";

export function SettingsPanel() {
  const state = useResource(settings);
  const update = useCommand((c) => c.settingsUpdate);
  const change = (changes: SettingsChanges) => void update.run(changes);

  if (state.status === "loading") return null;
  if (state.status === "error") {
    return <p className="hint">Settings are unavailable: {state.error.message}</p>;
  }
  const current = state.data;
  return (
    <div className="side-scroll set">
      <Segmented<Appearance>
        label="Appearance"
        value={current.appearance}
        options={[
          ["light", "Light"],
          ["dark", "Dark"],
          ["system", "System"],
        ]}
        onChange={(appearance) => change({ appearance })}
      />
      <ThemePicker
        label="Light Theme"
        kind="light"
        value={current.lightTheme}
        onChange={(lightTheme) => change({ lightTheme })}
      />
      <ThemePicker
        label="Dark Theme"
        kind="dark"
        value={current.darkTheme}
        onChange={(darkTheme) => change({ darkTheme })}
      />
      <ThemeFiles appearance={current.appearance} />
      <Segmented<Density>
        label="Density"
        value={current.density}
        options={[
          ["compact", "Compact"],
          ["normal", "Normal"],
          ["roomy", "Roomy"],
        ]}
        onChange={(density) => change({ density })}
        note="Compact fits more lines in each split."
      />
      <Segmented<TextSize>
        label="Text size"
        value={current.textSize}
        options={[
          ["small", "Small"],
          ["medium", "Medium"],
          ["large", "Large"],
        ]}
        onChange={(textSize) => change({ textSize })}
      />
      <Segmented<DiffStyle>
        label="Diff style"
        value={current.diffStyle}
        options={DIFF_STYLES}
        onChange={(diffStyle) => change({ diffStyle })}
        note={`Side by side needs a split at least ${SIDE_BY_SIDE_MIN} pixels wide; narrower splits show unified.`}
      />
      <TerminalApp
        value={current.terminalApp}
        onChange={(terminalApp) => change({ terminalApp })}
      />
      <AlwaysOn
        hotkey={current.searchHotkey}
        launchAtLogin={current.launchAtLogin}
        onChange={change}
      />
      <Integrations />
      {update.error && <p className="error">Not saved: {update.error.message}</p>}
    </div>
  );
}

function Segmented<V extends string>({
  label,
  value,
  options,
  onChange,
  note,
}: {
  label: string;
  value: V;
  options: [V, string][];
  onChange: (value: V) => void;
  note?: string;
}) {
  return (
    <fieldset className="set-row">
      <legend>{label}</legend>
      <div className="seg">
        {options.map(([option, text]) => (
          <label key={option}>
            <input
              type="radio"
              name={label}
              checked={option === value}
              onChange={() => onChange(option)}
            />
            {text}
          </label>
        ))}
      </div>
      {note && <small>{note}</small>}
    </fieldset>
  );
}

const STATUS_SUFFIX: Record<ThemeStatus, string> = {
  ok: "",
  invalid: " (invalid)",
  missing: " (file missing)",
};

function ThemePicker({
  label,
  kind,
  value,
  onChange,
}: {
  label: string;
  kind: ThemeKind;
  value: string;
  onChange: (id: string) => void;
}) {
  const state = useResource(themes);
  const entries: ThemeEntry[] =
    state.status === "ready"
      ? state.data.entries.filter((t) => t.kind === kind || t.kind === null)
      : [];
  const chosen = entries.find((t) => t.id === value);
  return (
    <label className="set-row">
      <span>{label}</span>
      <select className="picker" value={value} onChange={(e) => onChange(e.target.value)}>
        {entries.map((theme) => (
          <option key={theme.id} value={theme.id} disabled={theme.status === "invalid"}>
            {theme.name}
            {STATUS_SUFFIX[theme.status]}
          </option>
        ))}
      </select>
      {chosen?.problems.map((problem, i) => (
        // Problem lines are not guaranteed unique, and the list is replaced whole.
        // biome-ignore lint/suspicious/noArrayIndexKey: position is the identity here
        <small key={i}>{problem}</small>
      ))}
    </label>
  );
}

/** Theme files are edited outside the app; these start one and show where they live. */
function ThemeFiles({ appearance }: { appearance: Appearance }) {
  const create = useCommand((c) => c.themeCreateFromCurrent);
  const openFolder = useCommand((c) => c.themesOpenFolder);
  const error = create.error ?? openFolder.error;
  return (
    <div className="set-row">
      <div className="set-actions">
        <button
          type="button"
          className="btn sm"
          disabled={create.pending}
          onClick={() => void create.run(shownKind(appearance))}
        >
          New Theme from current
        </button>
        <button type="button" className="btn sm" onClick={() => void openFolder.run()}>
          Open Themes folder
        </button>
      </div>
      {error && <p className="error">{error.message}</p>}
    </div>
  );
}

/** The app "Open in terminal" uses; saved when the field loses focus or on Return. */
function TerminalApp({ value, onChange }: { value: string; onChange: (app: string) => void }) {
  const [typed, setTyped] = useState(value);
  const save = () => {
    if (typed.trim() !== value) onChange(typed.trim());
  };
  return (
    <label className="set-row">
      <span>Terminal app</span>
      <input
        className="picker"
        type="text"
        value={typed}
        placeholder="Terminal"
        autoCapitalize="none"
        autoCorrect="off"
        spellCheck={false}
        onChange={(e) => setTyped(e.target.value)}
        onBlur={save}
        onKeyDown={(e) => {
          if (e.key === "Enter") save();
        }}
      />
      <small>Open in terminal opens a worktree with this app, such as iTerm or Ghostty.</small>
    </label>
  );
}

/** The Search hotkey and Launch at login; the core makes both match these Settings. */
function AlwaysOn({
  hotkey,
  launchAtLogin,
  onChange,
}: {
  hotkey: string | null;
  launchAtLogin: boolean;
  onChange: (changes: SettingsChanges) => void;
}) {
  const state = useResource(alwaysOn);
  const status = state.status === "ready" ? state.data : null;
  return (
    <section className="set-group" aria-label="Always on">
      <h3>Always on</h3>
      <HotkeyRow
        value={hotkey}
        refused={status?.hotkey.kind === "refused"}
        onChange={(searchHotkey) => onChange({ searchHotkey })}
      />
      <label className="set-row">
        <span>Launch at login</span>
        <input
          className="switch"
          type="checkbox"
          role="switch"
          aria-checked={launchAtLogin}
          checked={launchAtLogin}
          onChange={(event) => onChange({ launchAtLogin: event.target.checked })}
        />
        {status?.launchAtLogin.kind === "failed" && (
          <p className="error">{status.launchAtLogin.message}</p>
        )}
      </label>
      {state.status === "error" && <p className="error">Unavailable: {state.error.message}</p>}
    </section>
  );
}

/** The combination as a key-cap: click it, then press the new one; Esc cancels. */
function HotkeyRow({
  value,
  refused,
  onChange,
}: {
  value: string | null;
  refused: boolean;
  onChange: (hotkey: string | null) => void;
}) {
  const [recording, setRecording] = useState(false);
  // The key that ends a recording must not also click the key-cap on its way up.
  const ended = useRef(false);
  return (
    <div className="set-row">
      <span>Search hotkey</span>
      <div className="set-actions">
        <button
          type="button"
          className="btn sm keycap"
          aria-pressed={recording}
          onClick={() => setRecording(true)}
          onBlur={() => setRecording(false)}
          onKeyDown={(event) => {
            if (!recording) return;
            event.preventDefault();
            const accelerator = event.key === "Escape" ? null : acceleratorOf(event.nativeEvent);
            if (event.key !== "Escape" && !accelerator) return;
            ended.current = true;
            setRecording(false);
            if (accelerator) onChange(accelerator);
          }}
          onKeyUp={(event) => {
            if (!ended.current) return;
            ended.current = false;
            event.preventDefault();
          }}
        >
          {recording ? "Press keys…" : value ? glyphsOf(value) : "Off"}
        </button>
        <button
          type="button"
          className="btn sm"
          disabled={value === null}
          onClick={() => onChange(null)}
        >
          Clear
        </button>
      </div>
      {refused && <small>In use by another app</small>}
    </div>
  );
}

const INTEGRATIONS: [Integration, ReactNode, string][] = [
  [
    "hd",
    <>
      <code>hd</code> command
    </>,
    "hd points elsewhere",
  ],
  ["quickAction", "Finder Quick Action", "another workflow has its name"],
];

/** Installs `hd` and the Finder Quick Action; each Uninstall removes only what is this app's. */
function Integrations() {
  const state = useResource(integrations);
  if (state.status === "loading") return null;
  return (
    <section className="set-group" aria-label="Command line and Finder">
      <h3>Command line and Finder</h3>
      {state.status === "error" ? (
        <p className="error">Unavailable: {state.error.message}</p>
      ) : (
        INTEGRATIONS.map(([integration, label, elsewhere]) => (
          <IntegrationRow
            key={integration}
            integration={integration}
            label={label}
            elsewhere={elsewhere}
            status={state.data[integration]}
          />
        ))
      )}
    </section>
  );
}

function IntegrationRow({
  integration,
  label,
  elsewhere,
  status,
}: {
  integration: Integration;
  label: ReactNode;
  elsewhere: string;
  status: IntegrationStatus;
}) {
  const install = useCommand((c) => c.integrationsInstall);
  const uninstall = useCommand((c) => c.integrationsUninstall);
  const installed = status.kind === "installed";
  const action = installed ? uninstall : install;
  const error = install.error ?? uninstall.error;
  return (
    <div className="set-row">
      <span>{label}</span>
      <small title={status.kind === "elsewhere" ? status.target : undefined}>
        {status.kind === "installed"
          ? "Installed"
          : status.kind === "notInstalled"
            ? "Not installed"
            : `${elsewhere}: ${status.target}`}
      </small>
      <div className="set-actions">
        <button
          type="button"
          className="btn sm"
          disabled={action.pending || status.kind === "elsewhere"}
          onClick={() => void action.run(integration)}
        >
          {installed ? "Uninstall" : "Install"}
        </button>
      </div>
      {error && <p className="error">{installError(error)}</p>}
    </div>
  );
}

function installError(error: CoreError): string {
  return error.kind === "promptCancelled" ? "Cancelled." : error.message;
}

/** The kind of Theme on screen now: under System, the one macOS is showing. */
function shownKind(appearance: Appearance): ThemeKind {
  if (appearance !== "system") return appearance;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}
