import { expect, test } from "bun:test";
import { EventStore } from "./store";

const deposit = (cents: number) => ({ kind: "deposit", cents }) as const;
const withdraw = (cents: number) => ({ kind: "withdraw", cents }) as const;

test("append at the current version succeeds and bumps the version", () => {
  const s = new EventStore();
  expect(s.append(0, [deposit(100), deposit(50)])).toEqual({ ok: true, value: 2 });
  expect(s.read().balance).toBe(150);
});

test("two writers race on the same version: only the first wins", () => {
  const s = new EventStore();
  s.append(0, [deposit(100)]);
  // Both read balance 100 at version 1 and each decide a withdrawal of 80 is safe.
  const a = s.read();
  const b = s.read();
  expect(s.append(a.version, [withdraw(80)])).toEqual({ ok: true, value: 2 });
  expect(s.append(b.version, [withdraw(80)])).toEqual({
    ok: false,
    error: { code: "version_conflict", expected: 1, actual: 2 },
  });
  expect(s.read().balance).toBe(20);
});

test("the loser re-reads, re-decides, and retries at the new version", () => {
  const s = new EventStore();
  s.append(0, [deposit(100)]);
  s.append(1, [withdraw(80)]);
  const fresh = s.read();
  expect(fresh).toMatchObject({ version: 2, balance: 20 }); // 80 no longer fits; withdraw what does
  expect(s.append(fresh.version, [withdraw(20)])).toEqual({ ok: true, value: 3 });
});

test("a batch is all or nothing", () => {
  const s = new EventStore();
  s.append(0, [deposit(100)]);
  const r = s.append(1, [withdraw(60), withdraw(60)]);
  expect(r).toEqual({
    ok: false,
    error: { code: "rejected", index: 1, error: { code: "insufficient_funds", balance: 40, needed: 60 } },
  });
  expect(s.read()).toEqual({ version: 1, balance: 100, events: [deposit(100)] });
});

test("read() hands out a copy, so callers can't append behind the store's back", () => {
  const s = new EventStore();
  s.append(0, [deposit(100)]);
  (s.read().events as unknown[]).push(withdraw(100));
  expect(s.version).toBe(1);
});
