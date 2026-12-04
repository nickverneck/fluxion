# Nominal bare-conductor diameter in the wire inspector

## Behavior

The selected wire inspector now shows a read-only **Bare conductor diameter** property next to the AWG control. Its compact metric label uses the existing presentation formatter; a second visible line identifies the nominal AWG basis and states that insulation is excluded. For the current AWG model, the expected examples are:

| AWG | Display |
| ---: | --- |
| 0 | ≈8.25146 mm |
| 12 | ≈2.05253 mm |
| 40 | ≈79.8711 µm |

The value is derived at render time from `WireConfig::diameter()`, using the existing nominal bare-conductor AWG diameter equation, `0.127 mm × 92^((36 − AWG)/39)`. It is not stored as another project or simulation parameter. The full-precision f64 meter value is exposed in the accessible name and description as scientific text with 17 significant digits; tests parse that text and require an exact round trip to the derived `f64`. Invalid AWG/diameter derivation produces an explicit “unavailable” property and error detail rather than a guessed number.

The summary is a non-focusable accessibility group and adds no Tab stop. It does not represent insulation, bend radius, a swept solid, terminal positions, or any new physical geometry in the renderer.

## Automated coverage

- Unit tests verify metric display for AWG 0, 12, and 40, exact SI round trip, explicit insulation scope, recalculation for a changed AWG candidate, and the invalid AWG unavailable state.
- GPUI TestPlatform checks the Outbound property at 1000×700 and 1256×756, verifies visible bounds after scrolling Properties, checks the accessible name/description, and confirms Tab skips the read-only summary. Rendering/scrolling leaves project configuration and revision, route geometry, camera, run ID/status, result ledger, reports, and plot data unchanged.

## Validation

- Focused `bare_conductor_diameter` tests — 4 passed.
- Full `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — 313 passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support --all-targets -- -D warnings` — passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.

## Limits and follow-up

This readout exposes a dimension already implied by the AWG model. It does not add a 3D tube: at route-fit scale a nominal AWG 12 conductor is subpixel, and true-scale tube rendering also needs a documented bend/join model. Insulation and component/terminal geometry remain unmodeled. The [fresh source review](source-review-final.md) found no blockers. The [initial native Wayland review](wayland-critic.md) verified the readout and recorded the superseded copy; the [copy-correction retest](copy-correction-wayland.md) confirms the updated badge and route summary at both sizes, and records a compact selected-wire caption clipping follow-up under backlog item 8.
