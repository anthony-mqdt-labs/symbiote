import { expect, test } from "bun:test";
import { Ledger } from "./post";

test("a new key applies the event", () => {
  const l = new Ledger();
  expect(l.post("a", { kind: "deposit", cents: 100 })).toBe(100);
  expect(l.post("b", { kind: "withdraw", cents: 30 })).toBe(70);
});

test("a retried key returns the first result without re-applying", () => {
  const l = new Ledger();
  l.post("a", { kind: "deposit", cents: 100 });
  expect(l.post("a", { kind: "deposit", cents: 100 })).toBe(100);
  expect(l.balance).toBe(100);
});

test("a retry returns its own first result, not the current balance", () => {
  const l = new Ledger();
  l.post("a", { kind: "deposit", cents: 100 });
  l.post("b", { kind: "deposit", cents: 50 });
  expect(l.post("a", { kind: "deposit", cents: 100 })).toBe(100);
  expect(l.balance).toBe(150);
});

test("a retry is a no-op even when the first post left the balance at zero", () => {
  const l = new Ledger();
  l.post("pay", { kind: "deposit", cents: 100 });
  expect(l.post("rent", { kind: "withdraw", cents: 100 })).toBe(0);
  // The response was lost, so the client retries "rent".
  expect(l.post("rent", { kind: "withdraw", cents: 100 })).toBe(0);
  expect(l.balance).toBe(0);
});
