import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
export type Row = Record<string, any>;
export type Task = Row & { id: string; title: string };
export type Cmd =
  | { type: "transfer"; today: string; moves: Row[] }
  | { type: "planTrash"; key: string; restore: boolean }
  | { type: "deleteTask" | "restoreTask"; id: string }
  | { type: "clearOff"; start: string; end: string }
  | { type: "reorder"; id: string; before: string }
  | {
      type: "correct";
      key: string;
      minutes: number;
      day: string;
      op: string;
      note: string;
    }
  | { type: "allocate"; id: string; day: string; minutes: number }
  | { type: "review"; value: Row }
  | { type: "occurrence"; id: string; day: string }
  | { type: "resolve"; id: string; local: boolean }
  | { type: "put"; key: string; value: Row }
  | { type: "finish"; id: string }
  | {
      type: "timer";
      id: string;
      mode: string;
      minutes: number;
      parallel: boolean;
    }
  | { type: "plan" | "log"; id: string; minutes: number; day: string }
  | { type: "control"; id: string; op: string }
  | { type: "baseline" | "pauseAll" | "tick" };
type Snapshot = { rev: number; rows: Record<string, Row> };
export const model = $state({
  rev: -1,
  rows: {} as Record<string, Row>,
  error: "",
  ready: false,
  busy: false,
});
export const uid = () => crypto.randomUUID();
export const widget = new URLSearchParams(location.search).has("widget");
export const layouts = [
  "Fusion",
  "Carbon",
  "Daybook",
  "Orbit",
  "Planner",
  "Board",
  "Focus",
];
export const palettes = [
  "Orbit",
  "Carbon",
  "Daybook",
  "Planner",
  "Board",
  "Focus",
];
export const baseBoard = {
  id: "main",
  title: "My board",
  columns: ["Backlog", "Ready", "In progress", "Waiting", "Done"],
};
export const planGroups = ["period", "goal", "project", "routine"];
export function list(group: string, includeTrash = false): Task[] {
  return Object.entries(model.rows)
    .filter(
      ([k, v]) =>
        k.startsWith(group + ":") &&
        !v.purged &&
        (includeTrash || !v.removed || !planGroups.includes(group)),
    )
    .map(([k, v]) => ({ ...v, id: k.slice(group.length + 1) }) as Task);
}
export const read = (k: string) => {
  const row = model.rows[k];
  return row?.removed && planGroups.includes(k.split(":")[0]) ? {} : row || {};
};
export const local = (d: Date) =>
  [
    d.getFullYear(),
    String(d.getMonth() + 1).padStart(2, "0"),
    String(d.getDate()).padStart(2, "0"),
  ].join("-");
export function shift(day: string, n: number) {
  const d = new Date(day + "T12:00:00");
  d.setDate(d.getDate() + n);
  return local(d);
}
export function tracking(ms: number, b: number) {
  let d = new Date(ms);
  return shift(local(d), d.getHours() < b ? -1 : 0);
}
export const duration = (minutes: number) =>
  minutes
    ? (Math.floor(minutes / 60) ? Math.floor(minutes / 60) + "h " : "") +
      (minutes % 60 ? Math.round(minutes % 60) + "m" : "")
    : "0m";
export const clock = (ms: number) =>
  [3600, 60, 1]
    .map((v, i) =>
      String(Math.floor(Math.max(0, ms / 1000) / v) % (i ? 60 : 1e6)).padStart(
        2,
        "0",
      ),
    )
    .join(":");
export const elapsed = (s: Row, now: number) =>
  Number(s.elapsed || 0) +
  (s.status === "running"
    ? Math.max(0, Math.min(now, s.until || now) - s.since)
    : 0);
export async function win(action: string) {
  if (isTauri()) {
    if (action === "hide") await getCurrentWindow().hide();
    else await invoke("window_action", { action });
  } else model.error = "Open the Windows app to use desktop controls.";
}
export async function reload() {
  const s = await invoke<Snapshot>("load");
  if (s.rev >= model.rev) {
    model.rows = s.rows;
    model.rev = s.rev;
  }
  model.ready = true;
}
function patch(s: Snapshot) {
  if (s.rev <= model.rev) return;
  if (s.rev !== model.rev + 1) {
    void reload();
    return;
  }
  Object.assign(model.rows, s.rows);
  model.rev = s.rev;
}
export async function init() {
  if (!isTauri() && !import.meta.env.DEV) {
    model.error = "Launch QuestHUD Next from its Windows executable.";
    return;
  }
  try {
    if (isTauri()) {
      await listen<Snapshot>("change", (e) => patch(e.payload));
      await listen("reload-all", () => void reload());
      await listen<string>("problem", (e) => (model.error = e.payload));
    }
    await reload();
  } catch (e) {
    model.error = String(e);
  }
}
let queue = Promise.resolve();
export function send(action: Cmd, expected?: number) {
  const op = uid();
  const copy = $state.snapshot(action);
  const promise = queue.then(async () => {
    model.busy = true;
    try {
      const r = await invoke<Snapshot>("dispatch", {
        request: { op, rev: expected ?? model.rev, action: copy },
      });
      patch(r);
      return true;
    } catch (e) {
      model.error = String(e);
      if (model.error.includes("State changed")) await reload();
      return false;
    } finally {
      model.busy = false;
    }
  });
  queue = promise.then(
    () => {},
    () => {},
  );
  return promise;
}
export const put = (key: string, value: Row) =>
  send({ type: "put", key, value });
export async function file(kind: string) {
  try {
    return await invoke<string>("archive", { kind });
  } catch (e) {
    model.error = String(e);
    return "";
  }
}
