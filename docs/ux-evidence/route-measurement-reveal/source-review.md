# Independent source review

Fresh source review completed 2026-12-05.

- The result prepaint callback now unions the heading, chord row, and centerline row into the scroll target; the existing deferred reveal callback remains intact.
- TestPlatform coverage activates the actual Measure button and verifies P1→P70, retained focus, and unchanged project revision/geometry, selected route/point, camera, run ID/counter/status, energy ledger, report count, and immutable plot data at 1000×700 and 1256×756.
- A separate tall TestPlatform case verifies the complete unioned result target can be revealed. The implementation note accurately records that the target-size TestPlatform Properties viewport is only 100 px high and cannot prove the 154.5 px card fits at those sizes, nor does TestPlatform run the nested GPUI next-frame callback.
- No source or test overclaim was found. The independent native Wayland retest at both requested sizes is the evidence for automatic reveal after the real button click.

Review outcome: pass; no source blocker found.
