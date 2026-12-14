const FORMAT = new Intl.RelativeTimeFormat("en", { numeric: "auto" });

const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["year", 365 * 24 * 3600],
  ["month", 30 * 24 * 3600],
  ["week", 7 * 24 * 3600],
  ["day", 24 * 3600],
  ["hour", 3600],
  ["minute", 60],
];

/** `3 hours ago`, `yesterday`, `now`, from Unix seconds. */
export function relativeTime(seconds: number, now: number): string {
  const ago = now - seconds;
  for (const [unit, size] of UNITS) {
    if (ago >= size) return FORMAT.format(-Math.floor(ago / size), unit);
  }
  return FORMAT.format(0, "second");
}

/** `Checked just now`, `Checked 12s ago`, `Checked 3 min ago`, `Checked 2 h ago`. */
export function checkedAgo(seconds: number, now: number): string {
  const ago = Math.max(Math.round(now - seconds), 0);
  if (ago < 3) return "Checked just now";
  if (ago < 60) return `Checked ${ago}s ago`;
  if (ago < 3600) return `Checked ${Math.floor(ago / 60)} min ago`;
  return `Checked ${Math.floor(ago / 3600)} h ago`;
}
