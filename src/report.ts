import type { Row } from "./model.svelte";
export function totals(
  sessions: Row[],
  start: number,
  end: number,
  from: string,
  to: string,
  now: number,
) {
  const spans: number[][] = [];
  let manual = 0;
  for (const x of sessions) {
    const ranges = [...(x.ranges || [])];
    if (x.status === "running")
      ranges.push([x.since, Math.min(now, x.until || now)]);
    if (!ranges.length && x.day >= from && x.day <= to)
      manual += Number(x.elapsed || 0);
    for (const [a, b] of ranges) {
      const l = Math.max(a, start),
        r = Math.min(b, end);
      if (r > l) spans.push([l, r]);
    }
  }
  spans.sort((a, b) => a[0] - b[0]);
  let last = 0,
    unique = 0,
    total = manual;
  for (const [l, r] of spans) {
    total += r - l;
    unique += Math.max(0, r - Math.max(l, last));
    last = Math.max(last, r);
  }
  return { total, unique, manual, overlap: total - unique - manual };
}
export function boardOrder(a: Row, b: Row) {
  return (a.order ?? a.created ?? 0) - (b.order ?? b.created ?? 0);
}
