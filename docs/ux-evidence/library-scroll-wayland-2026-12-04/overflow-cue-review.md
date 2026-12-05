# Independent source review: Library overflow cue

**Date:** 2026-12-04
**Scope:** fresh read-only review of the Workbench source and focused TestPlatform regressions.

Review passed. The cue is computed from `ScrollHandle::max_offset().y` after layout while Library is active. Tab changes and size changes clear cached visibility before recomputation; notifications occur only when the visibility state changes. The `Note` sits above and outside the Library scroll viewport, adds no keyboard focus stop, and exposes the browsing instruction to assistive technology.

The new regression passes at 1000×700 and 1256×756 and confirms no cue at 1256×3000. It also checks cue bounds, accessible text, and unchanged model, selection, camera, and result state. The existing scroll-routing regression passes at both compact sizes.

The reviewer independently reran both focused tests, formatting, and strict all-target Clippy. No source blocker was found. TestPlatform does not validate native wheel delivery; physical input remains open.
