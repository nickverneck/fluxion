# GPUI distribution and Linux viewport validation

**Reviewed:** 2026-11-28  
**Status:** Direct wgpu remains the viewport direction. No GPUI distribution is approved for production.

## Findings

The prototype currently uses Bite GPUI 1.25.203 (published from repository commit `ac14881fe55e95c7aa3d581a3a7493b4184a76d7`), `gpui_interop` 0.2.1, and wgpu 30.0.2 in a separate workspace. Its rendering path attaches to the GPUI wgpu renderer, obtains that renderer's device and queue, renders into a `WgpuSurface`, and passes an imported texture to GPUI. This avoids a CPU readback and a second GPU device in the demonstrated path. The scene has its own depth buffer; it is not shared with GPUI.

The package enables both `wayland` and `x11` features, but the observed application run was in an X11 session. Enabling a Wayland feature proves compilation only; it does not prove that a compositor, driver, surface import, scale-factor transition, or input path works at runtime. The current machine session reports X11, so this research did not claim Wayland runtime validation.

| Candidate | Evidence and advantage | Open cost or risk |
|---|---|---|
| **Upstream Zed GPUI** | Canonical source and an Apache-2.0 license declared for the `gpui` crate. Its current guide documents Linux Wayland and X11 backends. The GPUI README says the framework remains pre-1.0 and breaking changes are expected. The external-compositor discussion includes a fork implementation reported working on Wayland with RADV, which is useful feasibility evidence. | There is no documented stable public custom-wgpu-pass API for the required embedded viewport. The custom-pass and external-compositor discussions remain proposals, not release APIs. A small patch or maintained integration seam may be needed until upstream provides one. Audit the exact dependency graph and license notices for the selected version. |
| **Bite GPUI** | This is the distribution used by the working X11 prototype. Its published crate manifests declare Apache-2.0, and its documentation describes a modular rearchitecture and external GPU surface support. The prototype proves the same-device `WgpuSurface` route for its pinned build. | It is an independent distribution and code rearchitecture, not an upstream Zed release. The GitHub repository itself identifies its overall source as primarily GPL-3.0-or-later with Apache components where marked, while the specific published crates say Apache-2.0. The package and repository license scopes therefore need to be reconciled at the exact pinned source and full binary dependency graph; metadata alone is not distribution clearance. Pin versions and source checksums, and review the external-surface bridge as experimental. |
| **Small upstream fork** | Keeps the app on the canonical source while allowing an owned viewport render hook. | GPUI is pre-1.0; carrying a renderer patch across upstream revisions creates ongoing merge, testing, and platform maintenance work. Keep the patch narrow and upstreamable, with a measured exit criterion. |

The upstream repository previously had a reported GPL dependency in the GPUI graph. The issue history says the affected crates were relicensed and the dependency removed in September 2026, then closes the report. This is useful progress, not a substitute for auditing the exact release and resolved graph selected for ElectroCAD. The Bite package graph has its own `bite-gp-*` crates and should be scanned independently.

**Recommendation:** keep the engine and project model independent of GPUI. Continue using direct wgpu in the isolated prototype while completing the validation below. Before production UI adoption, compare the maintenance burden of an upstream GPUI renderer seam against Bite's current license/source record and support cadence. If neither path has a reviewable license graph and a maintainable viewport hook, evaluate egui + wgpu as a separate UI choice rather than coupling the engine to a UI fork.

## What the prototype establishes

The local evidence is recorded in [the workbench prototype notes](../prototypes/workbench-ui/README.md) and [the renderer decision](decisions/ui-3d-feasibility.md):

- The pinned Bite GPUI + wgpu + `gpui_interop` stack builds and runs on Linux/X11/Vulkan on the available RTX 3080-class system.
- The viewport renders its color and depth targets using the GPUI-owned wgpu device, then GPUI composites the resulting texture. The demonstrated route does not copy pixels through system memory.
- Camera orbit, pan, zoom, reset, selection highlighting, and background simulation are represented in the prototype. UI review has exercised the main camera and hierarchy interactions under X11.
- Resize code recreates color/depth targets from the canvas bounds. The canvas converts logical bounds to texture pixels with GPUI's scale factor.

The prototype does **not** establish Wayland runtime support, multi-monitor scale-factor changes, a high-DPI rendering-quality result, GPU/device-loss recovery, object picking in the 3D viewport, 60 fps on multiple adapters, or a production-ready GPUI licensing decision. Hierarchy selection is not viewport picking. GPUI and the viewport also have separate depth buffers, so GPUI overlays cannot be depth-tested against scene geometry.

## Low-cost validation plan

Run the checks against the exact GPUI, `gpui_interop`, and wgpu versions under consideration; record the lockfile revision, GPU/driver, compositor, display scale, and test result with each run.

1. **Distribution and license gate.** Pin the GPUI source/version and `gpui_interop` version. Record crate manifest license fields, included license and notice files, repository license scope, and source commit/checksum. Run a full normal-dependency license report for the workbench binary (for example with `cargo about` or `cargo deny`) and inspect every GPUI/Bite crate reachable in the locked graph. Check both published package contents and the corresponding source revision; resolve discrepancies before shipping. Repeat this audit when the lockfile changes.
2. **Build and startup matrix.** Keep the existing X11 smoke run as the baseline. Build with Wayland enabled, then launch from an actual Wayland session such as GNOME/KDE/Sway or a nested Weston session. Capture startup logs and the selected wgpu backend/adapter. Verify the window opens, the viewport submits frames, the background run completes, and no fallback path silently switches to a CPU image copy. Run once with X11-only and once with Wayland-only selection where the framework permits it, so an accidental XWayland run is visible.
3. **Resize and scale.** Exercise 1280×800, 1920×1080, and a narrow/tall window. Move the window between 1× and 2× scale displays, or use compositor scale settings if no two displays are available. Check for stale target dimensions, incorrect aspect ratio, clipping, blur, and input-coordinate drift. Compare GPUI logical bounds × scale factor with the actual wgpu color/depth target dimensions, including repeated rapid resizes and zero/minimized dimensions.
4. **Input and picking.** Exercise orbit, pan, zoom, reset, hierarchy selection, keyboard focus, and pointer release outside the viewport in both X11 and Wayland. Add a deterministic picking fixture with several overlapping known meshes; select each through a GPU ID/depth pass or a documented CPU ray test and assert the returned stable entity ID. Verify clicks on GPUI controls above the viewport do not become picks. This is a new capability; it is not covered by the current prototype.
5. **Pacing and adapter coverage.** Measure frame interval, CPU encode/submit time, GPU viewport time where timestamp queries are supported, and resize/repaint cost on the RTX 3080-class GPU and one integrated or lower-capability adapter. Test at the display's actual refresh rate and report it separately from requested frame rate. Verify a static scene does not cause unnecessary continuous simulation work, and that input remains responsive while the one-hour run is executing. Target at least 60 fps where the host refresh and adapter permit it; do not attribute a compositor refresh cap to renderer throughput.

## Sources

- [Upstream GPUI package manifest](https://github.com/zed-industries/zed/blob/main/crates/gpui/Cargo.toml) and [GPUI README](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md) — crate license, pre-1.0 status, and Linux feature guidance.
- [Upstream custom GPU pass discussion](https://github.com/zed-industries/zed/discussions/66371) and [external compositor proposal](https://github.com/zed-industries/zed/discussions/60572) — proposed integration shapes and their experimental status.
- [Upstream GPUI dependency-license issue and resolution history](https://github.com/zed-industries/zed/issues/55470) — report of a transitive-license problem and its closure after September 2026 changes.
- [Bite GPUI repository licensing statement](https://github.com/bite-gpui/bite-gpui) and [Bite GPUI documentation](https://bite-gpui.github.io/) — independent distribution, per-crate modular architecture, and published claims.
- [`gpui_interop` README](https://github.com/bite-gpui/gpui_interop/blob/main/README.md) — experimental status, same-device texture path, Linux shared-buffer path, and platform limits.
- [Local prototype notes](../prototypes/workbench-ui/README.md), [viewport decision](decisions/ui-3d-feasibility.md), and [direct-wgpu UX review](ux-review-wgpu.md) — pinned local versions and observed X11 behavior.

This document records technical evidence and follow-up gates. It is not a legal opinion or a production adoption decision.
