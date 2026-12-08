# Deployment log

Status as of 2026-12-08 (build period day 1): **not yet deployed to testnet.**

- Contract source: `contracts/wage-vault/src/lib.rs` (Soroban, soroban-sdk 26)
- JS state-machine mirror: verified locally, 7/7 tests pass
  (`node --test "test/*.test.mjs"`)
- Rust contract tests: run in GitHub Actions CI on every push
  (`.github/workflows/ci.yml`) — cargo test + wasm32v1-none release build
- Next: deploy to Stellar testnet with the Stellar CLI (commands in
  README), record contract id + transaction hashes here, link each on
  Stellar Expert (testnet), then fill the contract address into README.

No mainnet deployment and no real funds are involved in this project.
