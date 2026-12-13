import type { Project } from "../core";

/** The Project's initials in its identity colour (slot N shows as `var(--pN)`). */
export function ProjectAvatar({ project, small }: { project: Project; small?: boolean }) {
  return (
    <span className={small ? "av sm" : "av"} data-colour={project.colour} aria-hidden="true">
      {initials(project.name)}
    </span>
  );
}

// `design-system` → DS, `api` → A, `server/web` → W.
function initials(name: string): string {
  const folder = name.slice(name.lastIndexOf("/") + 1);
  const words = folder.split(/[-_.\s]+/).filter(Boolean);
  return words
    .slice(0, 2)
    .map((word) => word[0])
    .join("")
    .toUpperCase();
}
