# WageVault — 3-minute demo script

Setup: `cd frontend && python3 -m http.server 8000`, open the page.
English UI by default; 中文 toggle top-right.

- **0:00 — The problem.** "A worker finishes the job, and payday becomes
  a negotiation. An IOU is a promise. WageVault makes it a contract."
- **0:30 — Lock first.** Employer view: worker "Li Wei", 300 XLM,
  release in 3 days, memo "March site work". Create & fund. Point at
  the escrow card: *Funded, money locked, release date public.* The
  worker sees it instantly — before lifting a tool.
- **1:15 — Payday without permission.** Advance the demo clock +7d,
  click "Release to worker". Status flips to Released; note anyone
  could have clicked that — payday does not need the employer's mood.
- **1:45 — The dispute path.** Create a second escrow, dispute it as
  the employer (frozen, red), then resolve 80/20 with both co-signing.
  Mention the 7-day timeout refund: funds can never be locked forever.
- **2:30 — Public verification.** Paste escrow id `1` into the verify
  panel. "A union rep, a family member, a judge — anyone can check.
  No account, no permission."
- **2:50 — Close.** "Soroban escrow, XLM SAC today, USDC SAC is a
  one-parameter swap for cross-border wages. The promise became a
  contract."

Fallbacks: if the browser demo misbehaves, walk the README state
machine table and run `node --test "test/*.test.mjs"` live (7 tests, ~1s).
