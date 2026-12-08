// WageVault state machine — a faithful JS mirror of the Soroban contract
// in contracts/wage-vault/src/lib.rs. The demo UI runs on this so judges
// can click the full flow with zero setup; every transition and guard
// matches the on-chain version 1:1 (same statuses, same panic messages).
// Amounts are integer stroops (1 XLM = 10_000_000 stroops), times are
// Unix seconds, exactly as on-chain.

export const Status = Object.freeze({
  Funded: "Funded",
  Released: "Released",
  Disputed: "Disputed",
  Resolved: "Resolved",
  Refunded: "Refunded",
});

export const DEFAULT_DISPUTE_WINDOW = 7 * 24 * 60 * 60;

export class WageVault {
  constructor({ disputeWindowSecs = DEFAULT_DISPUTE_WINDOW } = {}) {
    this.disputeWindowSecs = disputeWindowSecs || DEFAULT_DISPUTE_WINDOW;
    this.nextId = 1;
    this.escrows = new Map();
    this.balances = new Map(); // address -> stroops (demo ledger)
    this.events = [];
  }

  balanceOf(address) {
    return this.balances.get(address) ?? 0;
  }

  fund(address, stroops) {
    this.balances.set(address, this.balanceOf(address) + stroops);
  }

  #move(from, to, stroops) {
    if (this.balanceOf(from) < stroops) throw new Error("insufficient balance");
    this.balances.set(from, this.balanceOf(from) - stroops);
    this.balances.set(to, this.balanceOf(to) + stroops);
  }

  #load(id) {
    const escrow = this.escrows.get(id);
    if (!escrow) throw new Error("escrow not found");
    return escrow;
  }

  createEscrow({ employer, worker, amount, releaseTime, memoHash = "", now }) {
    if (!Number.isInteger(amount) || amount <= 0)
      throw new Error("amount must be positive");
    if (releaseTime <= now) throw new Error("release_time must be in the future");
    this.#move(employer, "CONTRACT", amount);
    const id = this.nextId++;
    const escrow = {
      id, employer, worker, amount, releaseTime, memoHash,
      status: Status.Funded, disputedAt: 0, createdAt: now,
    };
    this.escrows.set(id, escrow);
    this.events.push({ type: "created", id, amount, at: now });
    return id;
  }

  release(id, now) {
    const escrow = this.#load(id);
    if (escrow.status !== Status.Funded)
      throw new Error("escrow is not in Funded state");
    if (now < escrow.releaseTime) throw new Error("release time not reached");
    escrow.status = Status.Released;
    this.#move("CONTRACT", escrow.worker, escrow.amount);
    this.events.push({ type: "released", id, amount: escrow.amount, at: now });
    return escrow;
  }

  dispute(id, caller, now) {
    const escrow = this.#load(id);
    if (caller !== escrow.employer && caller !== escrow.worker)
      throw new Error("only employer or worker may dispute");
    if (escrow.status !== Status.Funded)
      throw new Error("escrow is not in Funded state");
    if (now >= escrow.releaseTime)
      throw new Error("too late to dispute: release time reached");
    escrow.status = Status.Disputed;
    escrow.disputedAt = now;
    this.events.push({ type: "disputed", id, caller, at: now });
    return escrow;
  }

  resolve(id, workerAmount, now) {
    const escrow = this.#load(id);
    if (escrow.status !== Status.Disputed)
      throw new Error("escrow is not in Disputed state");
    if (!Number.isInteger(workerAmount) || workerAmount < 0 || workerAmount > escrow.amount)
      throw new Error("worker_amount out of range");
    escrow.status = Status.Resolved;
    if (workerAmount > 0) this.#move("CONTRACT", escrow.worker, workerAmount);
    const refund = escrow.amount - workerAmount;
    if (refund > 0) this.#move("CONTRACT", escrow.employer, refund);
    this.events.push({ type: "resolved", id, workerAmount, at: now });
    return escrow;
  }

  refundTimeout(id, now) {
    const escrow = this.#load(id);
    if (escrow.status !== Status.Disputed)
      throw new Error("escrow is not in Disputed state");
    if (now < escrow.disputedAt + this.disputeWindowSecs)
      throw new Error("dispute window not yet expired");
    escrow.status = Status.Refunded;
    this.#move("CONTRACT", escrow.employer, escrow.amount);
    this.events.push({ type: "refunded", id, amount: escrow.amount, at: now });
    return escrow;
  }

  getEscrow(id) {
    return { ...this.#load(id) };
  }

  listByWorker(worker) {
    return [...this.escrows.values()]
      .filter((e) => e.worker === worker)
      .map((e) => ({ ...e }));
  }

  listAll() {
    return [...this.escrows.values()].map((e) => ({ ...e }));
  }
}
