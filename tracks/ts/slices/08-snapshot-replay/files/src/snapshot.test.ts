import { expect, test } from "bun:test";
import type { LedgerEvent } from "./events";
import { replay } from "./replay";
import { replayFrom, takeSnapshot } from "./snapshot";

const log: LedgerEvent[] = [
  { kind: "deposit", cents: 100 },
  { kind: "withdraw", cents: 150 },
  { kind: "fee", cents: 25, reason: "overdraft" },
  { kind: "deposit", cents: 200 },
  { kind: "withdraw", cents: 300 },
];

test("from an empty snapshot it is a full replay", () => {
  expect(replayFrom(takeSnapshot(log, 0), log)).toEqual(replay(log));
});

test("replay from a snapshot at every version equals a full replay", () => {
  const full = replay(log);
  for (let v = 0; v <= log.length; v++) {
    expect({ v, got: replayFrom(takeSnapshot(log, v), log) }).toEqual({ v, got: full });
  }
});

test("the snapshot is not modified and can be reused", () => {
  const snap = takeSnapshot(log, 2);
  const before = structuredClone(snap);
  const a = replayFrom(snap, log);
  const b = replayFrom(snap, log);
  expect(snap).toEqual(before);
  expect(b).toEqual(a);
});

test("a snapshot ahead of the log is refused", () => {
  const snap = takeSnapshot(log, log.length);
  expect(() => replayFrom(snap, log.slice(0, 2))).toThrow(RangeError);
});
