# Round 34 implementation report — terminal Cancel availability

Date: 2026-11-30

## Change

A shared availability policy now controls Cancel in both the simulation bar and command palette. Cancel stays enabled while a worker is active or an incomplete session is paused and resumable. It is disabled while another cancellation is pending, after the target completes, after battery cutoff, or when the session is otherwise stopped. The palette reports the same reason as the disabled button's unavailable description.

The change affects command availability only. It does not mutate the completed `ResultSnapshot` or erase completed reports. Existing active-session cancellation still discards the session after preserving its last results for inspection.

## Validation

- Automated policy tests cover active worker, pending cancellation, paused resumable session, target completion, and battery cutoff.
- The command-palette availability matrix now expects Cancel to be unavailable for completed and cutoff sessions.
- Validation passed with Rust 1.97.1: prototype tests (102 passed), root workspace tests (82 passed), strict Clippy (`--workspace --all-targets -- -D warnings`) in both workspaces, `cargo check --workspace` and `cargo build --workspace` in both workspaces, formatting checks, and `git diff --check`.

## Remaining UX follow-up

Backlog item 35 remains open. The round-33 critic saw the focused Copper/Aluminum radio border clipped after resizing the scrolled inspector. Round-34 preparation captures did not show that radio, so the same-control reproduction was not verified and no resize fix is claimed. The verified Left/Right and wrap sequences at 1000×700 and 1256×756 remain recorded in the round-33 critic.
