# Workbench magnetic probe final source review

Review date: 2026-12-05  
Scope: final independent review of the uncommitted Results-side analytical magnetic-field probe, including the successful-project-switch reset. This report supersedes `source-review-followup.md` for the current source snapshot. `source-review.md` and `source-review-followup.md` remain historical records of earlier findings and fixes. No production source was changed during this review.

## Findings

No blocking correctness or integration issue was found.

- The field sample uses the selected retained `StepReport.current`, parses finite probe coordinates as SI meters, and passes the saved outbound and return polylines to the existing finite-segment Biot–Savart sampler. Each route's direction relative to stored vertex order is explicit; connectivity is not inferred. The visible and accessible copy states ideal zero-radius filaments, vacuum, steady report-end current, and the absence of induction/transient Maxwell modeling (`main.rs:1077–1139`, `19950–20049`).
- Sampler errors, including an observation on a nonzero-current route, remain explicit unavailable states. The UI does not replace them with zero. Magnitude is calculated with chained `hypot` and checked for finite representation (`main.rs:19980–20016`).
- The preview cache key covers project/geometry revisions, run ID, selected report index and time/current, probe coordinates, directions, and geometry availability. Successful route edits and topology edits increment geometry revision; cache tests verify one calculation per changed input and reuse on unchanged redraws (`main.rs:1058–1075`, `6230–6258`, `8064–8068`, `8166–8170`, `30710–30830`).
- Replacing a project clears both route directions and the preview cache inside the commit closure, and increments project and geometry revisions. The TestPlatform regression loads a different routed project, verifies the directions return to `None`, preserves the view-level probe coordinates, and confirms the new routes remain unsampled until directions are selected (`main.rs:6981–7004`, `27180–27260`).
- Failed loads do not invoke the commit closure: `commit_workbench_project_file` fully loads/validates the project before calling it (`main.rs:8768–8777`). The existing invalid/missing-file regression checks that the active design candidate is not partially changed (`main.rs:13390–13422`). Consequently, the direction/cache reset is not reached on the failure path. That existing test is helper-level rather than a full Workbench-state assertion.
- The three prior review findings are fixed. The pure field tests now build their own reports in an ordinary `#[cfg(test)]` module (default test suite passes); arrow keys switch from the focused option even when the group starts with no selected value; and Space explicitly selects the focused radio. TestPlatform covers both directions, both route groups, and Space (`main.rs:19648–19663`, `19846–19861`, `27112–27178`).
- The independent finite-segment closed-form test, sign reversal, symmetry cancellation, selected-report current scaling, singular-wire error, missing-state distinctions, and cache reuse/invalidation tests remain present (`main.rs:30490–30980`).

## Validation

Commands run from the repository root:

| Command | Result |
|---|---|
| `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --quiet` | Passed: 303 tests |
| `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --quiet` | Passed: 343 tests |
| `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets` | Passed |
| `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` | Passed |
| `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml --all -- --check` | Passed |
| `git diff --check` | Passed after this report was added |

## Limits

This is an analytical, quasistatic preview using the existing ideal-filament field sampler; it is not a coupled electromagnetic solver or a transient field solution. Source/TestPlatform review does not establish live Wayland rendering, screen-reader output, or interaction behavior. The coordinate editor remains a small custom control rather than a full text-editing widget. A native Wayland UX review is still required for those live-interface claims.
