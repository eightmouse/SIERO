/**
 * Which screenshots continue each other. The game lists items in rows, so scrolling shifts whole rows: the end of
 * one screenshot is the start of the next. Where that is clear, the shared items are the same copies.
 * The rules are in docs/screenshot-import.md. Whatever isn't clear stays apart, and the player is asked.
 */
import type { Changes } from "./import-plan";

export interface Cell {
  x: number; y: number; width: number;
  /** null while nobody knows what it is. */
  item: string | null;
  changes: Changes;
}
export interface Shot { id: string; cells: Cell[] }
/** Where a cell is on the joined list. Two cells with the same place are the same copy. */
export interface Place { list: string; spot: string }

interface Grid { id: string; last: number; at: { row: number; col: number }[]; cells: Map<string, Cell> }

/** From one item to the next in the game's lists, across and down, in widths of an item. Measured on screenshots: 1.04 to 1.08. */
const STEP = 1.06;
/** The number of each value on an even scale. Close values are the same line. A line without SSR items leaves a gap. */
function steps(values: number[], width: number): number[] {
  const lines: number[] = [];
  for (const v of [...values].sort((a, b) => a - b)) if (!lines.length || v - lines[lines.length - 1] > width * 0.3) lines.push(v);
  const gaps = lines.slice(1).map((v, n) => v - lines[n]);
  const least = gaps.length ? Math.min(...gaps) : width * STEP;
  const pitch = least / Math.max(1, Math.round(least / (width * STEP)));
  return values.map((v) => {
    const near = lines.reduce((a, b) => (Math.abs(b - v) < Math.abs(a - v) ? b : a));
    return Math.round((near - lines[0]) / pitch);
  });
}
function gridOf(shot: Shot): Grid {
  const width = Math.max(1, ...shot.cells.map((c) => c.width));
  const rows = steps(shot.cells.map((c) => c.y), width), cols = steps(shot.cells.map((c) => c.x), width);
  const at = rows.map((row, n) => ({ row, col: cols[n] }));
  return { id: shot.id, last: Math.max(0, ...rows), at, cells: new Map(shot.cells.map((c, n) => [`${at[n].row}:${at[n].col}`, c])) };
}

const against = (a: Changes, b: Changes) => (Object.keys(a) as (keyof Changes)[]).some((k) => a[k] != null && b[k] != null && a[k] !== b[k]);

/** Whether row 0 of `b` can be row `by` of `a`. Returns the different items both show there, or null when something contradicts it. */
function fits(a: Grid, b: Grid, by: number): Set<string> | null {
  const same = new Set<string>();
  const inside = (g: Grid, row: number) => row >= 0 && row <= g.last;
  for (const [key, cell] of b.cells) {
    const [row, col] = key.split(":").map(Number);
    if (!inside(a, row + by)) continue;
    const other = a.cells.get(`${row + by}:${col}`);
    // An item in one of them that the other doesn't have there.
    if (!other) return null;
    if (!cell.item || !other.item) continue;
    if (cell.item !== other.item || against(cell.changes, other.changes)) return null;
    same.add(cell.item);
  }
  for (const key of a.cells.keys()) {
    const [row, col] = key.split(":").map(Number);
    if (inside(b, row - by) && !b.cells.has(`${row - by}:${col}`)) return null;
  }
  return same;
}

/** The one shift with at least two different items in common. Copies of a single item look the same at every shift. */
function shift(a: Grid, b: Grid): number | null {
  const found: number[] = [];
  for (let by = -b.last; by <= a.last; by++) if ((fits(a, b, by)?.size ?? 0) >= 2) found.push(by);
  return found.length === 1 ? found[0] : null;
}

/** The place of every cell, by screenshot, in the order of its cells. */
export function places(shots: Shot[]): Map<string, Place[]> {
  const grids = shots.map(gridOf);
  const links = grids.map(() => [] as { to: number; by: number }[]);
  grids.forEach((a, i) => grids.forEach((b, j) => {
    if (j <= i) return;
    const by = shift(a, b);
    if (by !== null) { links[i].push({ to: j, by }); links[j].push({ to: i, by: -by }); }
  }));
  const out = new Map<string, Place[]>();
  const seen = new Set<number>();
  grids.forEach((_, first) => {
    if (seen.has(first)) return;
    const row = new Map([[first, 0]]);
    let clear = true;
    for (const [from, at] of row) for (const { to, by } of links[from]) {
      if (!row.has(to)) row.set(to, at + by);
      else if (row.get(to) !== at + by) clear = false;
    }
    const members = [...row.keys()];
    // Also those that only meet through others must not contradict each other.
    for (const i of members) for (const j of members) if (i < j && !fits(grids[i], grids[j], row.get(j)! - row.get(i)!)) clear = false;
    for (const n of members) {
      seen.add(n);
      const g = grids[n], list = clear ? grids[first].id : g.id, down = clear ? row.get(n)! : 0;
      out.set(g.id, g.at.map((p) => ({ list, spot: `${list}:${p.row + down}:${p.col}` })));
    }
  });
  return out;
}
