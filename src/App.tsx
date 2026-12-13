import { settings, useResource } from "./core";

export function App() {
  const state = useResource(settings);
  if (state.status === "loading") return <p>Loading…</p>;
  if (state.status === "error") return <p>Settings unavailable: {state.error.message}</p>;
  return <p>Appearance: {state.data.appearance}</p>;
}
