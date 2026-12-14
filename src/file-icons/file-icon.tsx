import type { EntryKind } from "../core";
import { iconOf } from "./icon-of";
import { ICON_URLS } from "./urls";
import "./file-icons.css";

/**
 * A file's or folder's type icon, from its name (a base name, not a path). Decorative: the row
 * beside it names the file. Material Icon Theme colours, chosen to read on light and dark Themes.
 */
export function FileIcon({
  name,
  kind = "file",
  open = false,
}: {
  name: string;
  kind?: EntryKind;
  /** A folder shown expanded. */
  open?: boolean;
}) {
  return <img className="fi" src={ICON_URLS[iconOf(name, kind, open)]} alt="" draggable={false} />;
}
