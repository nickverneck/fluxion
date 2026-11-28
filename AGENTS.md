# Engineering instructions

ElectroCAD is a Rust-first, headless-capable scientific engineering application. Treat physical correctness and reproducibility as product requirements.

## Physics and numerics

- Store scientific values in SI and use `f64` by default. Rendering may use `f32` only after converting from validated simulation data.
- Give physical parameters explicit types, units, sign conventions, reference conditions, validity ranges, and provenance. Reject non-finite values and invalid domains at input boundaries.
- Keep design inputs separate from evolving simulation state. Keep simulation execution independent of UI frame rate, rendering, and wall-clock time.
- State the assumptions and fidelity of every model. Label analytical approximations and unsupported effects; never present a placeholder as validated physics.
- Track energy inputs, outputs, stored-energy changes, and the numerical residual with consistent integration conventions. Never double-count internal transfers or silently hide a conservation error.
- Prefer established numerical methods and libraries after checking capability, conditioning, license, platform support, maintenance, and MSRV. Do not write a sophisticated solver from scratch without a documented need and reference validation.
- Determinism is preferred. Where parallel or GPU execution changes reduction order or numerical precision, document and measure the effect.

## Architecture

- Keep `electrocad-simulation` usable without a desktop environment, GPUI, Bevy, or wgpu.
- Keep the project model and public simulation interfaces independent of UI and renderer types.
- Keep a single authoritative design model. UI views may have view state, but do not duplicate physical entities across schematic and 3D representations.
- Add crates only when there is a concrete responsibility; avoid empty scaffolding and circular dependencies.
- Record material/property provenance and valid operating ranges. Do not silently extrapolate beyond them.
- Avoid adding dependencies speculatively. Workspace MSRV must match actual pinned dependencies and be stated in CI/docs.

## Validation and changes

- Every numerical test should state the analytical/reference result, assumptions, tolerance, and reason for the tolerance.
- Validate calculations independently against known solutions; plausible plots are not evidence of correctness.
- Add tests and run formatting, compilation, linting, and tests after meaningful implementation changes when the task calls for validation.
- Keep performance work evidence-based: profile first and compare accuracy as well as speed.
- Document unresolved decisions, limitations, and failed validation rather than filling gaps with unsupported assumptions.

## MVP model limits

The first vertical slice is a lumped, resistive discharge model with a battery equivalent circuit, two conductors, a resistor load, and lumped wire thermal states. It is not SPICE, a field solver, an electrochemical cell model, or a distributed thermal solver. Preserve that boundary in APIs, UI copy, and result metadata.
