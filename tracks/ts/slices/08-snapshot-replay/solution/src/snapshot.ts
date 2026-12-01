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
  if (snap.version > events.length) {
    throw new RangeError(`snapshot at version ${snap.version} is ahead of a ${events.length}-event log`);
  }
  const s: Summary = { balance: snap.summary.balance, overdrafts: [...snap.summary.overdrafts] };
  for (let i = snap.version; i < events.length; i++) {
    s.balance = apply(s.balance, events[i]!);
    if (s.balance < 0) s.overdrafts.push(i);
  }
  return s;
}
