import type { Row } from "./model.svelte";
// Keep dated work in Calendar, Review and reports without carrying it into active lists.
export function historicalHabit(t: Row, today: string) {
  return !!(
    (t.habit && t.occurrence && t.occurrence !== today) ||
    (t.legacyOccurrence && t.fromRecurring != null && !t.occurrence)
  );
}
export const dow = (day: string) => new Date(day + "T12:00:00").getDay();
// Keep ordinary cards distinct, even if they happen to have identical titles.
export function archiveCards<T extends Row>(tasks: T[], today: string): T[] {
  const latest = new Map<string, T>();
  const cards: T[] = [];
  for (const t of tasks) {
    if (!t.archived && !(t.legacyOccurrence && historicalHabit(t, today)))
      continue;
    const template = t.routine || t.missingRoutineId || t.fromRecurring;
    if (!(t.habit || t.legacyOccurrence) || template == null) {
      cards.push(t);
      continue;
    }
    const key = String(template);
    const previous = latest.get(key);
    if (!previous || (t.occurrence || "") > (previous.occurrence || ""))
      latest.set(key, t);
  }
  return [...cards, ...latest.values()];
}
export function forecast(
  days: string[],
  today: string,
  routines: Row[],
  tasks: Row[],
  off: Row[],
  plans: Row[],
  prefs: Row,
) {
  const pending = new Set(
    tasks.filter((t) => !t.done && !t.archived).map((t) => t.routine),
  );
  return days.map((day) => {
    const holiday = off.some(
      (o) => !o.removed && o.start <= day && day <= o.end,
    );
    const extra = routines.filter((r) => {
      if (
        holiday ||
        day <= today ||
        r.state !== "active" ||
        !r.start ||
        day < r.start ||
        (r.end && day > r.end) ||
        tasks.some((t) => t.routine === r.id && t.occurrence === day)
      )
        return false;
      if (["after", "consolidate"].includes(r.policy) && pending.has(r.id))
        return false;
      if (r.policy === "after") return day >= (r.next || r.start);
      switch (r.repeat) {
        case "interval":
          return (
            ((Date.parse(day) - Date.parse(r.start)) / 86400000) %
              Math.max(1, r.every || 1) ===
            0
          );
        case "weekdays":
          return dow(day) > 0 && dow(day) < 6;
        case "weekly":
          return dow(day) === Number(r.weekday);
        case "selected":
          return r.days?.includes(dow(day));
        default:
          return true;
      }
    });
    extra.forEach((r) => pending.add(r.id));
    const hours = prefs.availability?.[dow(day)];
    const booked = plans
      .filter((a) => a.day === day && !a.removed && !a.suppressed)
      .reduce((n, a) => n + Number(a.minutes || 0), 0);
    const projected = extra.reduce((n, r) => n + Number(r.minutes || 0), 0);
    return {
      day,
      holiday,
      booked,
      projected,
      total: booked + projected,
      capacity: holiday ? 0 : hours == null ? null : hours * 60,
      extra,
    };
  });
}
