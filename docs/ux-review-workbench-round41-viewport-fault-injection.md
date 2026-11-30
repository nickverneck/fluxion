# Round 41 — viewport fault-injection implementation

Date: 2026-11-30

## Purpose

The direct-wgpu callback already reports initialization and draw errors through
a shared UI state slot. This change adds a deterministic way to exercise those
paths without changing the renderer or simulation model.

## Debug-only validation switch

Debug builds accept the following environment values:

- `ELECTROCAD_VIEWPORT_FAULT=init-once` skips one `Viewport::new` call.
- `ELECTROCAD_VIEWPORT_FAULT=draw-once` skips one real draw after viewport
  initialization.

The visible diagnostic labels each event as an injected one-shot failure and
includes the operation and physical render-target dimensions. The fault state
holds the error in place until the 100 ms GPUI monitor observes the changed
state and requests a redraw. The next callback then executes the real viewport
path; its successful draw clears the error through the existing state slot.
Transition-only stderr messages record the failure and recovery, with no
per-frame logging. These messages are prototype diagnostics, not structured
application logging.

The environment variable is not read in release builds, and the injection
checks are compiled out there. An unsupported value is ignored with one
startup message in a debug build. `--help` lists the debug validation switch.

## Automated validation

The focused unit tests cover the documented mode values, one-shot behavior for
both initialization and drawing, and the wait-for-observation/recovery gate.
`cargo test --manifest-path prototypes/workbench-ui/Cargo.toml` passed with 107
tests after the final draw-mode assertions were added. The monitor acknowledges
the pending injector state directly, independent of the visible diagnostic
wording.

The initial fresh Wayland fault review observed both injected diagnostics and
successful real-draw recovery at scale 1; see the [independent fault UX
review](ux-review-workbench-round41-viewport-fault-critic.md). A separate
Round 42 retest verified the revised diagnostic placement at 1000×700 and
1256×756; see the [placement review](ux-review-workbench-round42-error-placement-critic.md).
The client reported `preferred_scale(120)`, so fractional scaling remains open.
The DRM-restricted nested compositor attempt aborted during renderer
initialization and is documented in the Round 41 UX report.

## Visual follow-up

Root's visual inspection of the Round 41 fault captures found that the bottom
diagnostic banner overlapped the camera orientation/snap widget while a
renderer error was visible. The banner now starts below the upper viewport
badge. Round 42's fresh native Wayland retest confirmed at 1000×700 and
1256×756 that the message, Fit/Reset controls, and complete camera widget remain
visible; [backlog item 2](backlog.md) is closed. The overlap was not reported
by the Round 41 critic; this follow-up records root's separate screenshot
finding and the independent retest.
