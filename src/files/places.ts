import { useState } from "react";
import { type Place, useCommand } from "../core";

/** Which way the Files panel last moved: deeper or Forward slides in from the right. */
export type Entered = "forward" | "back";

/**
 * The Files panel's place with Back and Forward, for one Window and in memory only. It follows
 * every place the Window view takes, whoever moved it (the panel, the rail, a landing).
 */
export type Places = {
  /** Where Back and Forward go; null when there is nowhere. */
  back: Place | null;
  forward: Place | null;
  /** How the place last changed; null before it first does. */
  entered: Entered | null;
  go: (place: Place) => void;
  goBack: () => void;
  goForward: () => void;
  failure: string | null;
};

type History = {
  at: Place | null;
  back: Place[];
  forward: Place[];
  entered: Entered | null;
  /** A Back or Forward on its way: it counts only if the view lands on that place. */
  asked: { way: Entered; key: string } | null;
};

const START: History = { at: null, back: [], forward: [], entered: null, asked: null };

export function usePlaces(place: Place | null): Places {
  const go = useCommand((c) => c.windowViewGo);
  const [stored, setHistory] = useState(START);
  let history = stored;
  if (place && (!history.at || placeKey(history.at) !== placeKey(place))) {
    history = follow(history, place);
    setHistory(history);
  }
  const step = (way: Entered) => {
    const to = (way === "back" ? history.back : history.forward).at(-1);
    if (!to) return;
    setHistory((now) => ({ ...now, asked: { way, key: placeKey(to) } }));
    void go.run(to);
  };
  return {
    back: history.back.at(-1) ?? null,
    forward: history.forward.at(-1) ?? null,
    entered: history.entered,
    go: (to) => void go.run(to),
    goBack: () => step("back"),
    goForward: () => step("forward"),
    failure: go.error ? `Not moved: ${go.error.message}` : null,
  };
}

function follow(history: History, place: Place): History {
  const { at, back, forward, asked } = history;
  if (!at) return { ...START, at: place };
  const way = asked?.key === placeKey(place) ? asked.way : null;
  if (way === "back") {
    return {
      at: place,
      back: back.slice(0, -1),
      forward: [...forward, at],
      entered: way,
      asked: null,
    };
  }
  if (way === "forward") {
    return {
      at: place,
      back: [...back, at],
      forward: forward.slice(0, -1),
      entered: way,
      asked: null,
    };
  }
  const entered = depth(place) < depth(at) ? "back" : "forward";
  return { at: place, back: [...back, at], forward: [], entered, asked: null };
}

/** One string per place, equal for equal places. */
export function placeKey(place: Place): string {
  return place.kind === "projects" ? "projects" : `${place.kind}:${place.path}`;
}

function depth(place: Place): number {
  return { projects: 0, project: 1, worktree: 2 }[place.kind];
}
