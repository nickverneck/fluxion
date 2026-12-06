# Fit Scene bounds regression review

**Date:** 2026-12-06  
**Verdict:** Pass.

The `bare_conductor_envelope_badge_is_visible_accessible_and_view_only` TestPlatform case installs routed geometry before measuring overlay bounds. It now requires `debug_bounds("fit-camera")` with the assertion message “routed geometry exposes the Fit scene control”; missing Fit scene bounds fail the test rather than skip the badge/button clearance check.

When the badge and Fit scene control have vertically overlapping bounds, the test requires at least 8 logical pixels of horizontal clearance. It also retains the viewport containment, camera-control, magnetic-probe status, metric ruler, accessibility-copy, and full view-only state-invariance checks at 1000×700 and 1256×756. The change strengthens test failure behavior without changing application layout or rendering.

The implementer reports the focused TestPlatform test passed 1/1, along with formatting and `git diff --check`.
