import { type PointerEvent as ReactPointerEvent, useEffect, useRef, useState } from "react";
import type { Destination, TopLevelEntry } from "../core";

/**
 * One button the rail draws, top to bottom: an ungrouped Project, a Group's folder, or a
 * Project shown inside its open Group (`group` set).
 */
export type RailEntry =
  | { kind: "project"; path: string; group: number | null }
  | { kind: "group"; id: number; open: boolean };

/** A drawn entry and its vertical extent, in viewport pixels. */
export type Slot = { entry: RailEntry; top: number; bottom: number };

/** What a drop asks of the Registry. */
export type Drop =
  | { kind: "makeGroup"; project: string; with: string }
  | { kind: "moveProject"; project: string; to: Destination }
  | { kind: "moveGroup"; id: number; before: TopLevelEntry | null };

/** A line between entries (`inset` when it lands inside an open Group), or a ring around one. */
export type DropMark = { kind: "line"; y: number; inset: boolean } | { kind: "ring"; key: string };

export type DropTarget = { drop: Drop; mark: DropMark };

/** The `data-drag-key` of an entry's button. */
export function entryKey(entry: RailEntry): string {
  return entry.kind === "project" ? `p:${entry.path}` : `g:${entry.id}`;
}

// The middle half of a Project or a Group folder is "onto"; the rest is before or after.
const ONTO_FROM = 0.25;
const ONTO_TO = 0.75;
// Below the last entry, this far down still counts as after it; further is the end.
const TAIL = 12;

/**
 * Where dropping `dragged` at height `y` lands among `slots` (in drawn order, `dragged` among
 * them), or null when it would change nothing.
 */
export function dropTarget(dragged: RailEntry, slots: Slot[], y: number): DropTarget | null {
  return dragged.kind === "group"
    ? groupDrop(dragged.id, topLevelSlots(slots), y)
    : projectDrop(dragged, slots, y);
}

function projectDrop(
  dragged: Extract<RailEntry, { kind: "project" }>,
  slots: Slot[],
  y: number,
): DropTarget | null {
  const last = slots.length - 1;
  if (last < 0 || y > slots[last].bottom + TAIL) {
    const to: Destination = { kind: "topLevel", before: null };
    const line = { kind: "line" as const, y: edge(slots, slots.length), inset: false };
    return unchanged(dragged, slots, to) ? null : moveTo(dragged, to, line);
  }
  const i = slotAt(slots, y);
  const slot = slots[i];
  const { entry } = slot;
  if (entry.kind === "project" && entry.path === dragged.path) return null;
  const f = (y - slot.top) / Math.max(1, slot.bottom - slot.top);
  const onto =
    (entry.kind === "project" && entry.group === null) ||
    (entry.kind === "group" && entry.id !== dragged.group);
  if (onto && f >= ONTO_FROM && f <= ONTO_TO) {
    const drop: Drop =
      entry.kind === "project"
        ? { kind: "makeGroup", project: dragged.path, with: entry.path }
        : {
            kind: "moveProject",
            project: dragged.path,
            to: { kind: "group", id: entry.id, before: null },
          };
    return { drop, mark: { kind: "ring", key: entryKey(entry) } };
  }
  const after = f >= 0.5;
  const to = after ? destinationAfter(slots, i) : destinationBefore(entry);
  if (unchanged(dragged, slots, to)) return null;
  const line = {
    kind: "line" as const,
    y: edge(slots, after ? i + 1 : i),
    inset: to.kind === "group",
  };
  return moveTo(dragged, to, line);
}

function groupDrop(id: number, slots: Slot[], y: number): DropTarget | null {
  const i = slots.findIndex((slot) => y < (slot.top + slot.bottom) / 2);
  const at = i === -1 ? slots.length : i;
  const own = (k: number) => slots[k]?.entry.kind === "group" && slots[k].entry.id === id;
  if (own(at) || own(at - 1)) return null;
  const before = at < slots.length ? topLevelEntry(slots[at].entry) : null;
  return {
    drop: { kind: "moveGroup", id, before },
    mark: { kind: "line", y: edge(slots, at), inset: false },
  };
}

/** The top level alone: each open Group's folder stretched over its Projects. */
function topLevelSlots(slots: Slot[]): Slot[] {
  const top: Slot[] = [];
  for (const slot of slots) {
    const held = top.at(-1);
    if (slot.entry.kind === "project" && slot.entry.group !== null && held) {
      top[top.length - 1] = { ...held, bottom: slot.bottom };
    } else top.push(slot);
  }
  return top;
}

/** The slot whose share of the gaps around it holds `y`. */
function slotAt(slots: Slot[], y: number): number {
  for (let i = 0; i < slots.length - 1; i++) {
    if (y < (slots[i].bottom + slots[i + 1].top) / 2) return i;
  }
  return slots.length - 1;
}

/** The height of the line drawn before slot `at` (after the last one when `at` is the end). */
function edge(slots: Slot[], at: number): number {
  if (slots.length === 0) return 0;
  if (at <= 0) return slots[0].top - 1;
  if (at >= slots.length) return slots[slots.length - 1].bottom + 1;
  return (slots[at - 1].bottom + slots[at].top) / 2;
}

function destinationBefore(entry: RailEntry): Destination {
  if (entry.kind === "project" && entry.group !== null) {
    return { kind: "group", id: entry.group, before: entry.path };
  }
  return { kind: "topLevel", before: topLevelEntry(entry) };
}

function destinationAfter(slots: Slot[], i: number): Destination {
  const { entry } = slots[i];
  const next = slots[i + 1]?.entry;
  const member = (group: number) => next?.kind === "project" && next.group === group;
  if (entry.kind === "project" && entry.group !== null) {
    const id = entry.group;
    return { kind: "group", id, before: member(id) && next?.kind === "project" ? next.path : null };
  }
  if (entry.kind === "group" && entry.open && next?.kind === "project" && member(entry.id)) {
    return { kind: "group", id: entry.id, before: next.path };
  }
  const following = slots.slice(i + 1).find((slot) => isTopLevel(slot.entry));
  return { kind: "topLevel", before: following ? topLevelEntry(following.entry) : null };
}

/** Whether moving `dragged` to `to` leaves it where it is. */
function unchanged(
  dragged: Extract<RailEntry, { kind: "project" }>,
  slots: Slot[],
  to: Destination,
): boolean {
  const group = to.kind === "group" ? to.id : null;
  if (dragged.group !== group) return false;
  const siblings = slots
    .map((slot) => slot.entry)
    .filter((entry) =>
      group === null ? isTopLevel(entry) : entry.kind === "project" && entry.group === group,
    )
    .map(entryKey);
  const self = entryKey(dragged);
  const next = siblings[siblings.indexOf(self) + 1] ?? null;
  const before = beforeKey(to);
  return before === self || before === next;
}

function beforeKey(to: Destination): string | null {
  if (to.kind === "group") return to.before ? `p:${to.before}` : null;
  if (!to.before) return null;
  return to.before.kind === "project" ? `p:${to.before.path}` : `g:${to.before.id}`;
}

function moveTo(
  dragged: Extract<RailEntry, { kind: "project" }>,
  to: Destination,
  mark: DropMark,
): DropTarget {
  return { drop: { kind: "moveProject", project: dragged.path, to }, mark };
}

function isTopLevel(entry: RailEntry): boolean {
  return entry.kind === "group" || entry.group === null;
}

function topLevelEntry(entry: RailEntry): TopLevelEntry {
  return entry.kind === "group"
    ? { kind: "group", id: entry.id }
    : { kind: "project", path: entry.path };
}

// A press becomes a drag only past this distance, so a click stays a click.
const THRESHOLD = 4;

/** A drag in progress: the entry, where the pointer is, and where a drop would land. */
export type Dragging = { entry: RailEntry; x: number; y: number; target: DropTarget | null };

/**
 * Pointer dragging over the rail `nav`, whose draggable buttons carry `data-drag-key`
 * (`entryKey`). `entries` is every drawn entry, in order. Escape cancels; a drag never ends
 * in a click.
 */
export function useRailDrag(
  nav: React.RefObject<HTMLElement | null>,
  entries: RailEntry[],
  onDrop: (drop: Drop) => void,
) {
  const [dragging, setDragging] = useState<Dragging | null>(null);
  const latest = useRef({ entries, onDrop });
  latest.current = { entries, onDrop };
  const stop = useRef<(() => void) | null>(null);
  const suppressClick = useRef(false);

  useEffect(() => () => stop.current?.(), []);

  const measure = (): Slot[] => {
    const byKey = new Map(latest.current.entries.map((entry) => [entryKey(entry), entry]));
    const slots: Slot[] = [];
    for (const node of nav.current?.querySelectorAll<HTMLElement>("[data-drag-key]") ?? []) {
      const entry = byKey.get(node.dataset.dragKey ?? "");
      if (!entry) continue;
      const rect = node.getBoundingClientRect();
      slots.push({ entry, top: rect.top, bottom: rect.bottom });
    }
    return slots;
  };

  const start = (entry: RailEntry) => (event: ReactPointerEvent) => {
    if (event.button !== 0 || stop.current) return;
    const from = { x: event.clientX, y: event.clientY };
    let active = false;
    const follow = (x: number, y: number) =>
      setDragging({ entry, x, y, target: dropTarget(entry, measure(), y) });
    const move = (e: PointerEvent) => {
      if (!active && Math.hypot(e.clientX - from.x, e.clientY - from.y) < THRESHOLD) return;
      active = true;
      follow(e.clientX, e.clientY);
    };
    const up = (e: PointerEvent) => {
      if (active) {
        const target = dropTarget(entry, measure(), e.clientY);
        if (target) latest.current.onDrop(target.drop);
        suppressClick.current = true;
        // The click that follows this pointerup, if any, is dispatched before this runs.
        setTimeout(() => {
          suppressClick.current = false;
        });
      }
      end();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !active) return;
      e.preventDefault();
      e.stopPropagation();
      end();
    };
    const end = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", end);
      window.removeEventListener("keydown", key, true);
      stop.current = null;
      setDragging(null);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", end);
    window.addEventListener("keydown", key, true);
    stop.current = end;
  };

  const onClickCapture = (event: React.MouseEvent) => {
    if (!suppressClick.current) return;
    suppressClick.current = false;
    event.preventDefault();
    event.stopPropagation();
  };

  return { dragging, start, onClickCapture };
}
