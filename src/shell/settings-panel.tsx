import {
  type Appearance,
  type Density,
  type SettingsChanges,
  settings,
  type TextSize,
  type ThemeKind,
  themes,
  useCommand,
  useResource,
} from "../core";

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
  const entries = state.status === "ready" ? state.data.entries.filter((t) => t.kind === kind) : [];
  return (
    <label className="set-row">
      <span>{label}</span>
      <select className="picker" value={value} onChange={(e) => onChange(e.target.value)}>
        {entries.map((theme) => (
          <option key={theme.id} value={theme.id}>
            {theme.name}
          </option>
        ))}
      </select>
    </label>
  );
}
