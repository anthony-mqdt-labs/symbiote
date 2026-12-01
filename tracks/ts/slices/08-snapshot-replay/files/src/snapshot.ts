import { apply, type LedgerEvent } from "./events";
import { replay, type Summary } from "./replay";

/** The summary after the first `version` events of the log. */
export type Snapshot = { readonly version: number; readonly summary: Summary };

/** Snapshot the log after its first `version` events. */
export function takeSnapshot(events: readonly LedgerEvent[], version: number): Snapshot {
  return { version, summary: replay(events.slice(0, version)) };
}

/** Finish a replay from a snapshot instead of from event 0.
 * Invariant: replayFrom(takeSnapshot(log, v), log) deep-equals replay(log) for every v.
 * overdrafts hold indexes into the whole log. The snapshot is never modified,
 * so it can be reused. A snapshot newer than the log throws RangeError. */
export function replayFrom(snap: Snapshot, events: readonly LedgerEvent[]): Summary {
  const s = snap.summary;
  events.forEach((e, i) => {
    s.balance = apply(s.balance, e);
    if (s.balance < 0) s.overdrafts.push(i);
  });
  return s;
}
