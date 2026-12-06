# Selected wire cross-section detail

## Scope

Properties now renders a read-only 2D circle for the selected conductor. It represents the nominal solid round bare-metal cross-section derived from the wire's current AWG configuration. The main viewport's 3D conductor surface remains at true SI scale and is unchanged. The cross-section diagram is a separate view-only aid; it does not edit the project, simulation result, energy ledger, sample, or camera.

The visible detail reports the nominal diameter in metric units, the conductor's current apparent diameter at the main camera target plane, the diagram circle's logical-pixel diameter, and the computed magnification. Its accessible description supplies full-precision SI diameter, apparent pixel diameter, and magnification values, and says that insulation and stranded construction are excluded. It also identifies the main 3D route centerline as the pick and measurement guide. The compact visible heading labels its size reference as the target plane because perspective apparent size changes with depth.

## Scale calculation

The detail uses the current `CameraState::metric_reference_scale` result also used by the main viewport scale overlay. That reference scale is measured at the camera target plane and is expressed in GPUI logical pixels:

```text
pixels_per_meter = reference_width_logical_px / reference_length_m
main_apparent_diameter_logical_px = nominal_awg_diameter_m * pixels_per_meter
diagram_magnification = diagram_circle_diameter_logical_px
                        / main_apparent_diameter_logical_px
```

The diagram circle is fixed at 32 logical pixels. Camera zoom, observed viewport canvas bounds, selected conductor, and committed AWG configuration are read during rendering; no display factor is guessed or cached across those inputs. An unavailable or invalid AWG diameter or target-plane apparent diameter produces an unavailable state. If those inputs are valid but the computed factor is outside the representable numeric range, the UI says so rather than incorrectly reporting that the viewport scale is unavailable. No invalid or unrepresentable factor is displayed.

The target-plane scale is a reference for perspective projection: apparent conductor size changes with depth. This is a display magnification for a 2D diagram, not a physical change to the 3D route.

## Model assumptions and limits

- The cross-section is a nominal solid round bare conductor based on the AWG diameter equation.
- No stranded construction, insulation, jacket, terminal, surface texture, or material microstructure is represented.
- The diagram is not a 3D enlargement or a rendered conductor cross-section mesh.
- The main 3D route's SI diameter, geometry, selection, and measurement behavior are not changed.
- The route centerline remains the pick and measurement guide.
- Full-precision display values reproduce the model's `f64` AWG-derived values; they do not imply manufacturer measurement precision or material tolerance data.

## Validation

Focused arithmetic tests compare AWG 14 against the standard nominal diameter equation `d = 0.005 × 92^((36 − AWG)/39) inch`, converted with `0.0254 m/in`, then verify the main apparent diameter and `32 px / apparent diameter` factor at 600 logical px/m. Tests also verify that doubling target-plane pixels per meter halves the factor; invalid, missing, overflowing scale and invalid AWG inputs never produce a factor, and an unrepresentable reciprocal is reported distinctly from a missing scale. The scale-bar conversion tests accept only finite positive logical pixels per meter.

TestPlatform coverage checks the read-only group and circle at 1000×700 and 1256×756, accessibility role/description, no additional Tab stop, and invariance of project revision/configuration/geometry, camera, run identity/status, ledger, reports, and plot data during passive rendering. A separate TestPlatform case checks that camera zoom, changed logical canvas bounds, selected role, and AWG configuration rederive the factor. TestPlatform's fake GPU canvas does not update its bounds when the simulated window is resized, so that case publishes a changed logical canvas measurement through the same Workbench state slot updated by the live viewport canvas observer. The separate compact/wide layout test does resize the GPUI window and checks rendered card fit and accessibility at both requested sizes.

Initial implementation validation (before the source-review wording follow-up):

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml`: 319 passed, 0 failed.
- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support`: 363 passed, 0 failed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings`: passed.
- `cargo check --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support`: passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml`: passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` and `git diff --check`: passed.

After the review follow-up, the complete TestPlatform suite passed **363/363**, including the overflow-label distinction and compact/wide interaction coverage. The focused `cross_section` filter passed **4/4**, and `bare_conductor_diameter_is_visible_accessible_and_tab_neutral_at_both_sizes` passed **1/1** after keeping the target-plane cue in the compact heading. Strict all-target Clippy, build, formatting, and diff checks passed on the final source. Independent source review found no blockers; see the [final source review](source-review-final.md).

Fresh native Wayland review at 1000×700 and 1256×756 confirmed the card's target-plane reference and factor refresh after local Inspect scale changes, resize, AWG changes, and wire-role selection. It measured AWG 12 at 0.0373602 px→856.526× for a 5 m full-route reference, then 1.264126 px→25.314× at 20 cm; AWG 14 at 1.002498 px→31.920× and AWG 0 at 5.081980 px→6.297× at 1000×700. The wide AWG 0 detail updated to 5.775583 px→5.543×; selecting Return AWG 12 showed 1.436658 px→22.274×. AT-SPI exposed a nonfocusable panel with the exact SI diameter, target-plane apparent size, factor, and model assumptions. The card fits in Properties after scroll and does not silently alter the main viewport scale. No new UX blocker was found. See the [Wayland report and captures](wayland-critic/report.md); its SHA256 manifest verifies from the repository root.

The earlier native true-scale route review remains useful context: AWG 14 was effectively one pixel at a 20 cm target-plane view and indistinguishable from its centerline at a 5 m full-scene fit; AWG 0 was visibly faceted locally. That evidence motivated this separate 2D diagram.
