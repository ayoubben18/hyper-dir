import type { ReactNode } from "react";

/** A small segmented switch (`.seg sm`) in a Split's header or Diff bar; `name` is unique per Split. */
export function Seg<V extends string>({
  label,
  name,
  value,
  options,
  onChange,
}: {
  label: string;
  name: string;
  value: V;
  options: [V, ReactNode][];
  onChange: (value: V) => void;
}) {
  return (
    <fieldset className="seg sm" aria-label={label}>
      {options.map(([option, text]) => (
        <label key={option}>
          <input
            type="radio"
            name={name}
            checked={option === value}
            onChange={() => onChange(option)}
          />
          {text}
        </label>
      ))}
    </fieldset>
  );
}
