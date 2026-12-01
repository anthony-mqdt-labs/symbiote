import { expect, test } from "bun:test";
import type { LedgerEvent } from "./events";
import { checkAmount, MAX_CENTS, type AmountError } from "./limits";

type Row = { name: string; balance: number; e: LedgerEvent; want: AmountError | "ok" };

const table: Row[] = [
  { name: "plain deposit", balance: 0, e: { kind: "deposit", cents: 500 }, want: "ok" },
  { name: "deposit exactly at the limit", balance: 0, e: { kind: "deposit", cents: MAX_CENTS }, want: "ok" },
  { name: "deposit one cent over the limit", balance: 0, e: { kind: "deposit", cents: MAX_CENTS + 1 }, want: { code: "over_limit", cents: MAX_CENTS + 1, limit: MAX_CENTS } },
  { name: "zero", balance: 0, e: { kind: "deposit", cents: 0 }, want: { code: "non_positive", cents: 0 } },
  { name: "negative", balance: 100, e: { kind: "withdraw", cents: -5 }, want: { code: "non_positive", cents: -5 } },
  { name: "fractional cents", balance: 0, e: { kind: "deposit", cents: 10.5 }, want: { code: "not_integer", cents: 10.5 } },
  { name: "NaN", balance: 0, e: { kind: "deposit", cents: NaN }, want: { code: "not_integer", cents: NaN } },
  { name: "Infinity is not an integer", balance: 0, e: { kind: "deposit", cents: Infinity }, want: { code: "not_integer", cents: Infinity } },
  { name: "unsafe integer", balance: 0, e: { kind: "deposit", cents: 2 ** 53 }, want: { code: "not_integer", cents: 2 ** 53 } },
  { name: "withdraw down to exactly zero", balance: 100, e: { kind: "withdraw", cents: 100 }, want: "ok" },
  { name: "withdraw one cent too many", balance: 100, e: { kind: "withdraw", cents: 101 }, want: { code: "insufficient_funds", balance: 100, needed: 101 } },
  { name: "fees may overdraw", balance: 0, e: { kind: "fee", cents: 35, reason: "overdraft" }, want: "ok" },
  { name: "fees still obey the limit", balance: 0, e: { kind: "fee", cents: MAX_CENTS + 1, reason: "x" }, want: { code: "over_limit", cents: MAX_CENTS + 1, limit: MAX_CENTS } },
];

for (const row of table) {
  test(row.name, () => {
    const r = checkAmount(row.balance, row.e);
    if (row.want === "ok") expect(r).toEqual({ ok: true, value: row.e });
    else expect(r).toEqual({ ok: false, error: row.want });
  });
}
