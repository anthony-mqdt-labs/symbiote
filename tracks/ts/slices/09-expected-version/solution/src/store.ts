import { apply, type LedgerEvent } from "./events";
import { checkAmount, type AmountError } from "./limits";
import type { Result } from "./parse";

export type AppendError =
  | { code: "version_conflict"; expected: number; actual: number }
  | { code: "rejected"; index: number; error: AmountError };

/** An append-only event store with optimistic concurrency.
 * version = number of events stored. A writer reads (version, balance), decides,
 * then appends with the version it read. If anyone appended in between, the
 * append fails with version_conflict and the writer must re-read and decide again. */
export class EventStore {
  private readonly log: LedgerEvent[] = [];
  private balance = 0;

  get version(): number {
    return this.log.length;
  }

  read(): { version: number; balance: number; events: readonly LedgerEvent[] } {
    return { version: this.version, balance: this.balance, events: [...this.log] };
  }

  /** Append the batch only if the store is still at expectedVersion.
   * Each event is checked with checkAmount against the running balance.
   * All or nothing: on any error the store is unchanged. Returns the new version. */
  append(expectedVersion: number, batch: readonly LedgerEvent[]): Result<number, AppendError> {
    if (expectedVersion !== this.version) {
      return { ok: false, error: { code: "version_conflict", expected: expectedVersion, actual: this.version } };
    }
    let balance = this.balance;
    for (const [index, e] of batch.entries()) {
      const r = checkAmount(balance, e);
      if (!r.ok) return { ok: false, error: { code: "rejected", index, error: r.error } };
      balance = apply(balance, e);
    }
    this.log.push(...batch);
    this.balance = balance;
    return { ok: true, value: this.version };
  }
}
