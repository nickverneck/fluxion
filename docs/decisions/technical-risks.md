# Technical risks and unresolved decisions

## Risks to resolve with evidence

| Risk | Why it matters | Evidence / next action |
|---|---|---|
| GPUI renderer ownership vs custom scientific viewport | Direct wgpu is selected for the initial viewport, but production needs depth, picking, resize, DPI, Wayland, and low-copy display of simulation fields. GPUI is pre-1.0 and its renderer internals can change. | Continue the same-device direct-wgpu prototype; validate Wayland and high DPI. Resolve GPUI distribution/license and pin a maintainable render bridge before adoption. |
| Bevy inside GPUI | Bevy owns an app schedule, window integration, and wgpu renderer. A separate Bevy window may work but is a weak embedded viewport; device/texture sharing is not automatic. | Compare: embedded same-device texture; external OS window; Bevy as sole viewport/window with GPUI panels; direct wgpu integration; egui+wGPU fallback. Measure copies and interaction. |
| GPU/CPU precision | GPU render-friendly `f32` can materially affect scientific state and conservation; RTX 3080-class availability is not universal. | Keep numerical authority on CPU `f64` until validated GPU compute path agrees with reference tests and error bounds. |
| Sparse MNA solver | MNA includes saddle-point/indefinite and nonlinear Jacobian systems; some Rust sparse packages provide only formats or SPD Cholesky. | Benchmark faer sparse LU/QR and compare isolated FFI candidates. Test singular/floating nodes, pivoting, scaling, convergence, symbolic reuse, packaging. |
| Workspace MSRV | The workspace now pins Rust 1.97.1 to cover the current Bevy candidate while GPUI integration is evaluated. This may be unnecessarily high if the viewport fallback uses direct wgpu. | Recheck exact selected crate versions after the renderer decision; lower MSRV to the minimum verified for the accepted stack if Bevy is not adopted. |
| Coupled energy conservation | A sequentially coupled model can double count heat/power or show residual from inconsistent step quadrature. | Define transfer ownership and signs before adding each domain; test a closed system and expose residual. |
| Material data uncertainty/range | A material constant without source, reference conditions, or validity limits can look authoritative beyond its basis. | Add provenance and valid range with each supported dataset; make extrapolation explicit. |
| Geometry kernel scope | CAD B-rep/STEP import and robust tessellation have significant integration and input-validity work. | Defer Truck integration until geometric operations are needed; test real STEP units, trimmed surfaces, assemblies, tolerances, and supported export. |
| Solver model scope creep | The first resistor/battery/thermal model can be mistaken for a general circuit/multiphysics simulator. | Keep fidelity labels and supported-assumption metadata in every result. Do not promote model claims without references. |

## Decisions still open

- GPUI vs egui for application UI, after an actual viewport prototype.
- Bevy vs direct wgpu vs a dedicated engine/renderer for the central 3D view.
- Whether renderer and UI must share a GPU device or whether an explicit offscreen/external window boundary is acceptable.
- Whether to keep Rust 1.97.1 or lower it after the renderer/dependency choices.
- Sparse MNA solver and optional FFI fallback.
- Which project serialization format and schema migration policy.
- Thermal integration and error estimator once long-run convergence data exists.
