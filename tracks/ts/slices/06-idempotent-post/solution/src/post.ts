import { apply, type LedgerEvent } from "./events";

/** A ledger that accepts client retries. Every post carries an idempotency key:
 * the first post with a key applies the event; any later post with the same key
 * must NOT apply it again and returns the balance the first post produced. */
export class Ledger {
  balance = 0;
  private readonly results = new Map<string, number>();

  post(key: string, e: LedgerEvent): number {
    const prior = this.results.get(key);
    if (prior !== undefined) return prior;
    this.balance = apply(this.balance, e);
    this.results.set(key, this.balance);
    return this.balance;
  }
}
