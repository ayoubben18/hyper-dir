import type { ReactNode } from "react";

/** What an option shows once its Split's header is too narrow for the full label. */
export type Compact = { short: ReactNode; title: string };

/**
 * A small segmented switch (`.seg sm`) in a Split's header or Diff bar; `name` is unique per
 * Split. An option with a `Compact` swaps to it in a narrow Split header, keeping the full
 * label as its accessible name. A two-way switch whose options both have one also comes as a
 * single toggle (`.seg-toggle`, showing and picking the other option), which the narrowest
 * header shows instead of the pair.
 */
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
  options: [V, ReactNode, Compact?][];
  onChange: (value: V) => void;
}) {
  const twoWay = options.length === 2 && options.every(([, , compact]) => compact);
  const [otherValue, , otherCompact] = options.find(([option]) => option !== value) ?? [];
  return (
    <>
      <fieldset className="seg sm" aria-label={label}>
        {options.map(([option, text, compact]) => (
          <label key={option} title={compact?.title}>
            <input
              type="radio"
              name={name}
              checked={option === value}
              onChange={() => onChange(option)}
            />
            {compact ? (
              <>
                <span className="seg-full">{text}</span>
                <span className="seg-short" aria-hidden="true">
                  {compact.short}
                </span>
              </>
            ) : (
              text
            )}
          </label>
        ))}
      </fieldset>
      {twoWay && otherValue && otherCompact && (
        <button
          type="button"
          className="btn ghost sm seg-toggle"
          aria-label={`Show ${otherCompact.title}`}
          title={`Show ${otherCompact.title}`}
          onClick={() => onChange(otherValue)}
        >
          {otherCompact.short}
        </button>
      )}
    </>
  );
}
