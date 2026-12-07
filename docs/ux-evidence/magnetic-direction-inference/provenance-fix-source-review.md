# Independent source review — magnetic provenance layout fix

**Date:** 2026-12-07

**Reviewed base:** `2b47c01aee9c2dbaa19ced8afcdf11bbfe6803cf` plus the uncommitted magnetic-direction inference and P2 #50 layout changes present during review.

**Result:** No source-level blocker found. The compact and wide TestPlatform geometry assertions and the field-sampler equivalence regression pass. A fresh native Wayland retest of the fix is still required.

## Review

The two direction groups now use `flex_1` and `min_w(0)`, stack their heading/provenance line above a separate full-width radio row, and keep the visible provenance to `Inferred`, `Manual`, or `Choose manually`. Full route-specific provenance remains in the radio-group accessible name and description. Each visible provenance tag and each Along/Against control has a stable debug selector for bounds assertions.

The added TestPlatform test exercises complete inferred directions, a partial manual override with the reset action, keyboard tab and Space activation to clear overrides, and incomplete topology at both 1000×700 and 1256×756. It checks that both groups, provenance tags, and radio buttons remain inside the card and Results viewport, that groups/options do not overlap, and that the accessible tree retains the full provenance. The new directed-frame regression compares field frames produced by inferred directions to the same sampler given equivalent explicit directions. It uses exact equality because both paths pass identical geometry, samples, and directions through the same deterministic sampler; it is not presented as an independent field-accuracy reference.

The reset action retains tab index 88, while later terminal-location and attachment controls move to indices 89–107. No duplicate indices were found in that affected sequence. Reset is conditionally present only when complete inferred directions are available and at least one manual override is set.

## Validation run

Commands run from `/home/nick/dev/fluxion`:

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support direction_provenance_groups_and_reset_stay_bounded_at_compact_and_wide_sizes -- --nocapture` — 1 passed, 0 failed.
- `cargo test -p electrocad-electromagnetics inferred_route_directions_match_equivalent_explicit_discharge_sampling` — 1 passed, 0 failed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed.
- `cargo clippy -p electrocad-electromagnetics --all-targets -- -D warnings` — passed.
- `git diff --check` — passed.

The implementation agent also reported the complete Workbench TestPlatform suite passing (413 tests), strict Workbench Clippy passing, workspace formatting passing, and `git diff --check` passing.

## Limits

This is a source/TestPlatform review. The prior native Wayland critic reproduced the original overlap and exercised inference, manual override/reset, and incomplete replacement; it ran against the pre-fix binary. The fixed layout still needs a fresh native Wayland retest at both supported sizes before P2 #50 is closed. This review does not validate the physical accuracy of the ideal-filament field model or symbolic attachment contact.
