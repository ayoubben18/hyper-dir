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
  group: (
    <>
      <rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1" />
      <rect x="9" y="2.5" width="4.5" height="4.5" rx="1" />
      <rect x="2.5" y="9" width="4.5" height="4.5" rx="1" />
      <rect x="9" y="9" width="4.5" height="4.5" rx="1" />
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
  split: (
    <>
      <rect x="2.5" y="3" width="11" height="10" rx="1.6" />
      <path d="M8 3v10" />
    </>
  ),
  chev: <path d="m6 4 4 4-4 4" />,
  back: <path d="m10 4-4 4 4 4" />,
  up: <path d="m4 10 4-4 4 4" />,
  down: <path d="m4 6 4 4 4-4" />,
  folder: (
    <path d="M2.5 4.6c0-.6.4-1.1 1-1.1h2.8l1.5 1.5h4.7c.6 0 1 .4 1 1v5.9c0 .6-.4 1-1 1h-9c-.6 0-1-.4-1-1z" />
  ),
  branch: (
    <>
      <circle cx="5" cy="3.8" r="1.5" />
      <circle cx="5" cy="12.2" r="1.5" />
      <circle cx="11" cy="5.5" r="1.5" />
      <path d="M5 5.3v5.4M11 7c0 2.6-3.6 2.3-6 4" />
    </>
  ),
  check: <path d="m3.5 8.4 3 3 6-6.6" />,
  plus: <path d="M8 3.5v9M3.5 8h9" />,
  refresh: (
    <>
      <path d="M12.8 6.5A5 5 0 1 0 13 9.5" />
      <path d="M13 3v3.5H9.5" />
    </>
  ),
  remove: <path d="M3.5 4.5h9M6.5 4.5V3h3v1.5M5 4.5l.6 8.5h4.8l.6-8.5" />,
  terminal: (
    <>
      <rect x="2.5" y="3" width="11" height="10" rx="1.6" />
      <path d="m5 6.5 2 1.8-2 1.8M8.5 10.5H11" />
    </>
  ),
  copy: (
    <>
      <rect x="5.5" y="5.5" width="8" height="8" rx="1.4" />
      <path d="M10.5 3.5v-.3c0-.4-.3-.7-.7-.7H3.2c-.4 0-.7.3-.7.7v6.6c0 .4.3.7.7.7h.3" />
    </>
  ),
  reveal: (
    <>
      <path d="M2.5 4.6c0-.6.4-1.1 1-1.1h2.8l1.5 1.5h4.7c.6 0 1 .4 1 1v5.9c0 .6-.4 1-1 1h-9c-.6 0-1-.4-1-1z" />
      <path d="M8 11V7.6M6.4 9.1 8 7.5l1.6 1.6" />
    </>
  ),
  eye: (
    <>
      <path d="M2 8s2.2-4 6-4 6 4 6 4-2.2 4-6 4-6-4-6-4z" />
      <circle cx="8" cy="8" r="1.7" />
    </>
  ),
  eyeoff: (
    <>
      <path d="M2 8s2.2-4 6-4 6 4 6 4-2.2 4-6 4-6-4-6-4z" />
      <path d="M3 13 13 3" />
    </>
  ),
  pin: (
    <>
      <path d="M6 2.5h4M6.6 2.5 6.2 6.4 4.3 8.6h7.4L9.8 6.4l-.4-3.9" />
      <path d="M8 8.6v4.9" />
    </>
  ),
  edit: <path d="M10.2 3.3 12.7 5.8 6 12.5H3.5V10zM8.8 4.7l2.5 2.5" />,
  swap: <path d="m5 6 3-3 3 3M5 10l3 3 3-3" />,
  jump: (
    <>
      <path d="M3.5 12.5v-3a3 3 0 0 1 3-3h6" />
      <path d="m10 4 2.5 2.5L10 9" />
    </>
  ),
  lock: (
    <>
      <rect x="4" y="7" width="8" height="6" rx="1.2" />
      <path d="M5.8 7V5.3a2.2 2.2 0 0 1 4.4 0V7" />
    </>
  ),
};

export type IconName = keyof typeof PATHS;

export function Icon({ name }: { name: IconName }) {
  return (
    <svg className="i" viewBox="0 0 16 16" aria-hidden="true">
      {PATHS[name]}
    </svg>
  );
}
