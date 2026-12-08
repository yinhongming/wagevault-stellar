// Mirrors the Rust unit tests in contracts/wage-vault/src/lib.rs 1:1,
// so the demo's state machine is verified even where cargo is absent.
import { test } from "node:test";
import assert from "node:assert/strict";
import { WageVault, Status } from "../frontend/state-machine.mjs";

function setup() {
  const vault = new WageVault({ disputeWindowSecs: 604_800 });
  vault.fund("EMPLOYER", 10_000);
  return vault;
}
const mk = (v, over = {}) =>
  v.createEscrow({
    employer: "EMPLOYER", worker: "WORKER", amount: 3_000,
    releaseTime: 2_000, memoHash: "07".repeat(32), now: 1_000, ...over,
  });

test("happy path: release pays worker in full", () => {
  const v = setup();
  const id = mk(v);
  assert.equal(v.balanceOf("EMPLOYER"), 7_000);
  v.release(id, 2_000);
  assert.equal(v.balanceOf("WORKER"), 3_000);
  assert.equal(v.getEscrow(id).status, Status.Released);
});

test("early release is rejected", () => {
  const v = setup();
  const id = mk(v);
  assert.throws(() => v.release(id, 1_999), /release time not reached/);
});

test("dispute then resolve splits 80/20", () => {
  const v = setup();
  const id = mk(v);
  v.dispute(id, "EMPLOYER", 1_500);
  v.resolve(id, 2_400, 1_600);
  assert.equal(v.balanceOf("WORKER"), 2_400);
  assert.equal(v.balanceOf("EMPLOYER"), 7_600);
  assert.equal(v.getEscrow(id).status, Status.Resolved);
});

test("dispute timeout refunds employer in full", () => {
  const v = setup();
  const id = mk(v);
  v.dispute(id, "WORKER", 1_000);
  assert.throws(() => v.refundTimeout(id, 1_000 + 604_799), /not yet expired/);
  v.refundTimeout(id, 1_000 + 604_800);
  assert.equal(v.balanceOf("EMPLOYER"), 10_000);
  assert.equal(v.getEscrow(id).status, Status.Refunded);
});

test("outsider cannot dispute; late dispute rejected", () => {
  const v = setup();
  const id = mk(v);
  assert.throws(() => v.dispute(id, "OUTSIDER", 1_500), /only employer or worker/);
  assert.throws(() => v.dispute(id, "WORKER", 2_000), /too late to dispute/);
});

test("guards: non-positive amount, past release, double release, bad split", () => {
  const v = setup();
  assert.throws(() => mk(v, { amount: 0 }), /amount must be positive/);
  assert.throws(() => mk(v, { releaseTime: 1_000 }), /in the future/);
  const id = mk(v);
  v.release(id, 2_000);
  assert.throws(() => v.release(id, 2_100), /not in Funded state/);
  const id2 = mk(v, { amount: 1_000 });
  v.dispute(id2, "WORKER", 1_500);
  assert.throws(() => v.resolve(id2, 1_001, 1_600), /out of range/);
});

test("listByWorker finds escrows", () => {
  const v = setup();
  mk(v, { amount: 1_000 });
  mk(v, { amount: 2_000, releaseTime: 3_000 });
  assert.equal(v.listByWorker("WORKER").length, 2);
  assert.equal(v.listByWorker("NOBODY").length, 0);
});
