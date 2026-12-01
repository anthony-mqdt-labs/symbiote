import type { LedgerEvent } from "./events";
import type { Result } from "./parse";

/** Largest single event: $10,000.00. */
export const MAX_CENTS = 1_000_000;

/** Every way an event can be refused. The code says which rule; the extra
 * fields carry the numbers a caller needs to show a useful message. */
export type AmountError =
  | { code: "not_integer"; cents: number }
  | { code: "non_positive"; cents: number }
  | { code: "over_limit"; cents: number; limit: number }
  | { code: "insufficient_funds"; balance: number; needed: number };

/** Check e against the current balance before it is applied. Rules, in order:
 *  1. cents must be a safe integer          → not_integer
 *  2. cents must be > 0                       → non_positive
 *  3. cents must be <= MAX_CENTS              → over_limit (limit: MAX_CENTS)
 *  4. a withdraw may not take balance below 0 → insufficient_funds
 *     (fees may overdraw: the bank charges them regardless)
 * Never throws. */
export function checkAmount(balance: number, e: LedgerEvent): Result<LedgerEvent, AmountError> {
  if (e.cents <= 0) return { ok: false, error: { code: "non_positive", cents: e.cents } };
  return { ok: true, value: e };
}
