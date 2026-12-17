/** Return original slot indices. Slot zero is the main hand. Keep each copy intact,
 * including its configuration, and never group unknown slots by their label. */
export function weaponOrder(ids: readonly string[]) {
  if (!ids.length) return [];
  const columns = ids.length > 10 ? 4 : 3;
  const groups = new Map<string | number, number[]>();
  ids.forEach((id, slot) => {
    if (!slot) return;
    const key = id || slot;
    const group = groups.get(key);
    if (group) group.push(slot);
    else groups.set(key, [slot]);
  });

  // Long runs first, preserving engine order on ties. Fill a partial row when possible.
  const pending = [...groups.values()].sort((a, b) => b.length - a.length);
  const order = [0];
  while (pending.length) {
    const room = columns - (order.length - 1) % columns;
    const fit = room === columns ? 0 : pending.findIndex(group => group.length <= room);
    order.push(...pending.splice(Math.max(0, fit), 1)[0]);
  }
  return order;
}
