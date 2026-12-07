# Independent source review — magnetic probe reset focus

**Date:** 2026-12-07

**Reviewed revision:** 2b47c01aee9c2dbaa19ced8afcdf11bbfe6803cf plus the uncommitted magnetic inference, provenance-layout, and reset-focus changes present during review.

**Result:** No source-level blocker found. Native Wayland verification of the reset focus transfer is still in progress.

## Review

The reset handler recalculates inference from the project's declared route attachments and returns without changing state if inference is unavailable. When inference exists, it clears both manual overrides, maps the inferred Outbound direction to the matching radio focus handle, transfers focus to that option, and notifies the Workbench. The reset button is therefore removed only after focus has a logical selected route option to land on.

The pointer click, keyboard Space/Enter, and AccessKit Click handlers all call the same reset method. The AccessKit path additionally runs the existing probe reveal helper and schedules a redraw after scrolling. The newly selected Outbound radio is a rendered control in both inferred directions, and the same focus handle backs its selected option and visible focus style.

The TestPlatform regression covers Outbound Along / Return Against inference, a manual Outbound override, Tab navigation to the reset action, Space activation, cleared overrides, removal of the reset action, and focus transfer to the selected Outbound radio at 1000×700 and 1256×756. It also checks the inferred and unavailable provenance layouts and full accessible provenance text. Project replacement still clears manual overrides and the preview cache; cache keys continue to include effective directions. Direction tab indices remain before the reset action, with terminal-location and route-attachment actions following it.

## Validation run

Commands run from /home/nick/dev/fluxion:

- cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support direction_provenance_groups_and_reset_stay_bounded_at_compact_and_wide_sizes — 1 passed, 0 failed.
- cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings — passed.
- git diff --check — passed.

## Scope limit

The source regression directly exercises keyboard Space. The code routes pointer, Enter, and AccessKit Click activation through the same reset handler, but this source review does not claim those input paths were exercised here. A fresh native Wayland critic is checking the focus ring, keyboard activation, and AT-SPI action at both supported sizes.
