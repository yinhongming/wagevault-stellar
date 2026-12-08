# WageVault — wages locked before work begins

**Track: Open Track · Build Your Bridge Hackathon (Stellar Passport)**

An IOU is a promise. A wage escrow is a contract.

## The problem

Wage theft is one of the oldest payment failures in the world: a worker
finishes the job, and payday turns into a negotiation. The money was
never set aside, the promise was never enforceable, and the worker —
the party with the least power — carries all the risk. Paper IOUs
("欠条") pile up in construction, gig work, domestic work and
cross-border labor precisely because nothing forces the money to exist
before the work does.

## The solution

WageVault flips the order. The employer deposits wages into a Soroban
escrow contract **before work starts**:

1. **Funded** — employer locks the amount, worker address, release time
   and a memo hash (job description) on-chain. The worker can verify
   the money is real and locked, from any phone, with no account.
2. **Released** — at the agreed time, *anyone* can trigger payout to
   the worker. Payday no longer needs the employer's permission — a
   union rep, a platform, or the worker themselves can pull the lever.
3. **Disputed** — before release, either side can freeze the escrow.
   A split is paid out only when **both** sides co-sign it
   (e.g. 80% to the worker, 20% refunded).
4. **Refunded** — if a dispute sits unresolved for 7 days, the full
   amount refunds to the employer. Money in WageVault always has a
   dated exit; it can never be locked forever.

## Run the demo (30 seconds, zero setup)

```bash
cd frontend && python3 -m http.server 8000
# open http://localhost:8000
```

Demo mode runs the full flow in the browser with a simulated clock —
create an escrow, advance time, release it; create a second one,
dispute it, resolve it 80/20; verify any escrow by id in the public
verification panel. English/中文 toggle in the corner. If the Freighter
wallet extension is installed, the page detects and connects it.

The demo's state machine (`frontend/state-machine.mjs`) is a 1:1 mirror
of the Soroban contract — same statuses, same guards, same rejection
reasons — and both are covered by matching test suites.

## Run the tests

```bash
node --test "test/*.test.mjs"          # JS state-machine suite (7 tests)
cargo test                 # Soroban contract suite (6 tests, needs Rust)
```

## Deploy the contract to Stellar testnet

```bash
# one-time: install the Stellar CLI (https://developers.stellar.org/docs/tools/cli)
stellar keys generate employer --network testnet --fund
stellar contract build
stellar contract deploy \
  --wasm target/wasm32v1-none/release/wage_vault.wasm \
  --source employer --network testnet
# then init with the native XLM SAC (or a USDC SAC) and a dispute window:
stellar contract invoke --id <CONTRACT_ID> --source employer --network testnet \
  -- init --token <SAC_ADDRESS> --dispute_window_secs 604800
```

Contract address (testnet): _to be filled in after deployment — see
`docs/DEPLOYMENT.md` for the deployment log and transaction hashes._

## Contract interface

| Function | Who | Effect |
|---|---|---|
| `init(token, dispute_window_secs)` | deployer, once | set escrow asset + dispute window |
| `create_escrow(employer, worker, amount, release_time, memo_hash) -> id` | employer | lock funds, emit `created` |
| `release(id)` | anyone, after release time | pay worker in full |
| `dispute(id, caller)` | employer or worker, before release | freeze, start refund clock |
| `resolve(id, worker_amount)` | employer + worker co-sign | split payout |
| `refund_timeout(id)` | anyone, after dispute window | refund employer in full |
| `get_escrow(id)` / `list_by_worker(worker)` | anyone | public verification / worker view |

Amounts are `i128` stroops, times are ledger timestamps, every state
change emits an event. The asset is any Stellar Asset Contract: native
XLM SAC on testnet today, USDC SAC is a one-parameter swap — which is
what makes this usable for remittance-style wage payment across
borders, where the worker receives stable value on a phone.

## Stellar tools used

- **Soroban** smart contract (Rust, `soroban-sdk` 23) — the escrow itself
- **Stellar Asset Contract (SAC)** interface for the escrowed asset
- **Freighter** wallet detection/connection in the frontend
- **Stellar Expert** (testnet) links for transaction verification
- **Stellar CLI** for build/deploy/invoke

## Honest scope

Hackathon build, testnet only, no real funds. Known simplifications:
`list_by_worker` is a linear scan (an indexer would serve it in
production); dispute resolution is co-signed split or timeout refund
(a real deployment would add an arbitrator address); the frontend demo
mode simulates the ledger locally while the contract is the source of
truth on-chain. Roadmap: USDC SAC + anchor cash-out for workers
without bank accounts, employer payroll batches, arbitrator role.

## License

MIT
