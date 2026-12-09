# Active-run Cancel and viewport mesh picking — native Wayland critic

**Date:** 2026-12-09 (America/New_York)<br>
**Revision:** `4c2c68c1aa4cb7fba774591486afec7b94771deb`<br>
**Source SHA-256:** `4198926537732239f15ad99f2412e3e8410040cf67c8f51b72396cdbcbff7419`<br>
**Workbench binary SHA-256:** `ab776322a4f78db1ade4615c4ea8d98ba252c9a8ab8d42aeef067369259c76b8`<br>
**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 3840×2160 at scale 1.<br>
**Result:** Viewport mesh selection and active-run cancellation worked at both 1000×700 and 1256×756. No new actionable defect was reproduced.

## Method

Launched the production Workbench binary at the hashes above without saving a project. Input was compositor-injected through Hyprland; no physical mouse or keyboard was used. AT-SPI was enabled temporarily for tree/state inspection and set back to false after the pass. Orca was unavailable, so spoken output was not tested.

## Viewport selection

At both window sizes, synthetic primary clicks on the visible Battery cube selected the Battery hierarchy item and its inspector. Clicking the visible Load mesh selected Load and its inspector. Clicking an empty point on the viewport grid after selecting Battery preserved Battery selection. The hierarchy item and matching `Properties for …` panel were read from AT-SPI snapshots after each click.

| Window | Load mesh point | Battery mesh point | Empty grid point | Result |
|---|---:|---:|---:|---|
| 1000×700 | (548, 252) | (390, 340) | (250, 150) | Load and Battery selected correctly; empty click preserved Battery |
| 1256×756 | (680, 270) | (500, 380) | (255, 145) | Load and Battery selected correctly; empty click preserved Battery |

Coordinates are client-local pixels in the recorded 1× Wayland layout. See [initial compact view](initial-1000x700.png), [compact Load selection](load-mesh-picked-1000x700.png), [wide initial view](initial-1256x756.png), [wide Load selection](load-mesh-picked-1256x756.png), and the per-action [AT-SPI state snapshots](state-summary.json).

## Active-run Cancel

A one-hour run completed at 3600 s with 3600 retained reports. At 1256×756, the absolute target was changed to 1,000,000 s and Run Until was activated. About 0.5 s after start, the native UI showed “Running asynchronously toward t = 1000000.000 s”; Run Until was unavailable while Pause and Cancel were visibly enabled. Cancel was activated about 1.15 s after start, while its AT-SPI button was still enabled. This produced “Canceled at t = 20688.000 s · session discarded” and disabled Cancel. The latest partial result remained inspectable at 20688 reports.

After the wide session was discarded, a new long Run Until session at 1000×700 also exposed enabled Cancel while running. The active state was observed after 0.23 s; Cancel was activated after about 0.59 s. It produced “Canceled at t = 9284.000 s · session discarded”; the latest partial result remained visible at 9284 reports. A repeat compact attempt is preserved in [the interaction log](cancel-attempt-1000x700-repeat.log).

The 3600-report baseline was not expected to remain byte-identical after the simulation was continued: Run Until advanced physical time and cancellation retained its latest partial reports, consistent with the Cancel control description (“preserving its last results for inspection”). This is an interface/state observation, not a new validation of the solver or energy balance. See the [3600 s completion snapshot](completed-3600-1256x756.json), [wide active screenshot](active-run-before-cancel.png), [wide cancellation screenshot](after-run-cancel-1256x756.png), [compact active screenshot](1000x700-active-run-before-cancel.png), and [compact cancellation screenshot](1000x700-after-run-cancel.png).

## Limitations and restoration

All pointer and keyboard input was synthetic. The immediate AT-SPI state and visible cancellation status were checked; audible screen-reader speech was not. The test did not measure numerical correctness or energy conservation.

The Workbench process was closed without saving. Workspace 4, monitor mode/scale, cursor position, and the two original non-Workbench clients match the captured baseline. AT-SPI was returned to disabled; toolkit accessibility and screen-reader settings remained false. See [restoration check](restoration-check.json).

The evidence directory’s file hashes are listed in [SHA256SUMS](SHA256SUMS).
