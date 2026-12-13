// Paths from the Rail prototype (docs/prototypes/rail-git.html), drawn on a 16×16 grid.
const PATHS = {
  files: (
    <>
      <path d="M4 2.5h4.8L12 5.7v7.8H4z" />
      <path d="M8.6 2.6v3.2H12" />
    </>
  ),
  search: (
    <>
      <circle cx="7" cy="7" r="4.3" />
      <path d="m10.2 10.2 3.3 3.3" />
    </>
  ),
  diff: <path d="M8 2.8v5.4M5.3 5.5h5.4M5.3 12.6h5.4" />,
  projects: (
    <>
      <path d="M2.5 6.2c0-.6.4-1 1-1h2.6l1.3 1.3h5.1c.6 0 1 .4 1 1v4.7c0 .6-.4 1-1 1h-9c-.6 0-1-.4-1-1z" />
      <path d="M4 3.2h2.8l1.2 1.2h4.5" />
    </>
  ),
  git: (
    <>
      <circle cx="8" cy="8" r="2.3" />
      <path d="M2 8h3.7M10.3 8H14" />
    </>
  ),
  window: (
    <>
      <rect x="2.5" y="3" width="11" height="10" rx="1.6" />
      <path d="M2.5 6h11" />
      <path d="M8 8.2v3M6.5 9.7h3" />
    </>
  ),
  settings: (
    <>
      <path d="M3 5h5.5M11.5 5H13M3 11h1.5M7.5 11H13" />
      <circle cx="10" cy="5" r="1.5" />
      <circle cx="6" cy="11" r="1.5" />
    </>
  ),
  x: <path d="m4.5 4.5 7 7M11.5 4.5l-7 7" />,
};

export type IconName = keyof typeof PATHS;

export function Icon({ name }: { name: IconName }) {
  return (
    <svg className="i" viewBox="0 0 16 16" aria-hidden="true">
      {PATHS[name]}
    </svg>
  );
}
