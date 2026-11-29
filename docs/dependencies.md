# Dependency evaluation (snapshot 2026-11-27; persistence dependencies rechecked 2026-11-29)

These are candidates, not blanket approvals. Verify the selected exact versions, feature graph, licenses, MSRV, platform builds, and integration behavior when a crate is introduced. Most metadata was inspected with `cargo info` on 2026-11-27; the exact Serde and serde_json releases adopted below were rechecked against their crate metadata and upstream manifests on 2026-11-29.

## Current workspace decision

The workspace and `rust-toolchain.toml` now pin Rust 1.97.1. This matches the checked MSRV for Bevy 0.20.1 while its GPUI integration is evaluated, and exceeds the checked MSRVs of the current common scientific/graphics candidates. If Bevy is rejected and the chosen stack needs only Rust 1.89, revisit lowering the workspace MSRV before adding more dependencies. The current minimal headless code should continue to build on the pinned stable toolchain.

## Recommended policy

Keep Phase 1 dependencies small. Based on the checked current versions, a broader stack using wgpu 30.0.2 needs at least Rust 1.87; nalgebra 0.35.0 needs 1.89; current Bevy 0.20.1 needs 1.97.1. Therefore:

- **If GPUI + direct wgpu + common scientific tooling are selected without Bevy, Rust 1.89 is sufficient for the checked candidates.** Recheck GPUI and component compatibility; their crate metadata does not currently declare `rust-version`.
- **If Bevy 0.20.1 is selected, the checked MSRV is Rust 1.97.1.** This is a meaningful cost and must be weighed against its renderer integration value.
- A lower MSRV is still possible if Phase 1 remains dependency-light and later dependencies are pinned accordingly; re-evaluate after the renderer decision.

The platform and integration checks remain required before dependency lock-in.

## Candidates

| Candidate | Evaluation | Initial decision |
|---|---|---|
| GPUI (Zed distribution) | Apache-2.0, published [`gpui` 0.2.2](https://crates.io/crates/gpui/0.2.2); upstream source calls it pre-1.0 and warns of API churn. The published package has Wayland/X11 features but does not declare `rust-version`. A prototype against Bite GPUI does not establish that the same renderer API exists in this package. [Versioned crate](https://crates.io/crates/gpui/0.2.2), [upstream README](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md). | Keep as candidate; select a pinned distribution and prove the viewport hook against it. |
| Bite GPUI + `gpui_interop` | The `bite-gpui` 1.25.203 crate metadata reports Apache-2.0, while the repository page identifies GPL-3.0; `gpui_interop` 0.2.1 reports Apache-2.0. Resolve this source/package license discrepancy and audit the full graph before adoption. Neither package declares an MSRV. The isolated prototype built Bite GPUI with `gpui_interop`, Bevy 0.20.1, and wgpu 30.0.2; a live X11/Vulkan run used one shared device. Version drift required compatibility edits. See the [prototype](../prototypes/ui-feasibility/README.md), [viewport decision](decisions/ui-3d-feasibility.md), [Bite package](https://crates.io/crates/bite-gpui/1.25.203), and [Bite repository](https://github.com/bite-gpui/bite-gpui). | Technically feasible, but license interpretation, maintenance, platform coverage, API stability, and distribution choice need review before adoption. |
| gpui-component | Apache-2.0 package 0.11.0; component library is in a separate community-maintained GPUI Kit repo and needs compatibility validation against the chosen GPUI version. [Repository](https://github.com/longbridge/gpui-kit). | Evaluate only after GPUI base works; no component dependency in headless crates. |
| wgpu | MIT/Apache-2.0, 30.0.2, Rust 1.87. Cross-platform GPU abstraction and compute/render APIs; feature selection can reduce backends. [Project](https://github.com/gfx-rs/wgpu), [docs](https://docs.rs/wgpu/30.0.2). | Selected for the initial viewport renderer in the isolated workbench prototype. The GPUI bridge still needs production distribution, Wayland, resize, DPI, and interaction validation. Keep GPU physics optional. |
| glam | MIT/Apache-2.0, 0.30.10, Rust 1.68.2. Small vector/matrix library with a focused graphics API. [Versioned docs](https://docs.rs/glam/0.30.10), [repository](https://github.com/bitshifter/glam-rs). | Used only in the isolated viewport for camera transforms and f32 rendering geometry; it is not used for scientific state. The prototype pins it exactly and should re-evaluate the version at renderer lock-in. |
| Bevy | MIT/Apache-2.0, 0.20.1, Rust 1.97.1. Full ECS/app/renderer stack built around wgpu; strong scene/render capability but its normal window/app ownership may conflict with GPUI's window and rendering ownership. [Versioned API](https://docs.rs/bevy/0.20.1/bevy/), [versioned crate](https://crates.io/crates/bevy/0.20.1). | Same-device offscreen integration is feasible in the Bite GPUI prototype, but Bevy is deferred in favor of direct wgpu's smaller renderer surface. Do not make simulation depend on Bevy. |
| Truck | Apache-2.0 Rust CAD kernel; modular B-rep/NURBS, topology, modeling, meshing, STEP IO and rendering crates. [Project](https://github.com/ricosjp/truck). | Defer until geometry import/edit/meshing is scoped; test kernel coverage and STEP fixtures first. |
| faer | MIT, 0.24.4, Rust 1.84, dense and sparse linear algebra with sparse LU/Cholesky/QR. Default features include Rayon and sparse linalg. [Docs](https://docs.rs/faer/0.24.4), [repository](https://codeberg.org/sarah-quinones/faer). | Leading pure-Rust sparse-solver candidate for MNA; benchmark conditioning, indefinite matrices, reuse, convergence diagnostics, and license/MSRV after constructing realistic circuits. |
| nalgebra | Apache-2.0, 0.35.0, Rust 1.89; mature vector/matrix/geometry types and dense factorizations. [Docs](https://www.nalgebra.rs/docs). | Good candidate for geometry/low-dimensional math if needed; not the default sparse MNA backend. |
| nalgebra-sparse | Apache-2.0, 0.12.0; provides sparse matrix computation alongside nalgebra. Its checked metadata reports unknown MSRV. [Docs](https://www.nalgebra.rs/docs). | Compare its actual factorization capabilities; matrix storage alone is not a sparse solve. |
| sprs | MIT/Apache-2.0, 0.11.6, Rust 1.88; sparse storage/operations and algorithms; its simple sparse Cholesky is separately gated due to LGPL considerations. [Repository](https://github.com/sparsemat/sprs). | Not the first MNA choice; MNA matrices may be indefinite and need robust LU. Check feature licenses before use. |
| `uom` | Apache-2.0/MIT, 0.38, Rust 1.68; typed dimensional quantities, SI and conversion support. [Repository](https://github.com/iliekturtles/uom), [docs](https://docs.rs/uom/0.38.0). | Preferred library to evaluate for units crate; verify Serde ergonomics and compile-time/API cost. If it obstructs clear public APIs, a narrow SI newtype layer is acceptable with explicit conversions. |
| Serde | Exact pin `1.0.229`, MIT/Apache-2.0, upstream declared MSRV 1.56. Derive is enabled only through a workspace dependency for the project DTO. [Versioned crate](https://crates.io/crates/serde/1.0.229). | Adopted by `electrocad-project` only. DTOs are explicit and versioned; simulation and units remain Serde-free. |
| serde_json | Exact pin `1.0.154`, MIT/Apache-2.0, upstream declared MSRV 1.71. [Versioned crate](https://crates.io/crates/serde_json/1.0.154). | Adopted as the V1 project document format. The current JSON DTO rejects unknown fields, unsupported versions, kinds, revisions, and material IDs. |
| Rayon | MIT/Apache-2.0, checked 1.12.0, Rust 1.80. Work-stealing parallel iterators. [Project](https://github.com/rayon-rs/rayon). | Add only after profiling independent field sampling/mesh jobs; avoid oversubscribing solver libraries that also parallelize. |
| crossbeam-channel | MIT/Apache-2.0, 0.5.17, Rust 1.60, MPMC channels. [Project](https://github.com/crossbeam-rs/crossbeam). | Defer until a real worker/UI or producer-consumer need appears. Use bounded channels for snapshots and explicit cancellation. |
| tracing | MIT, 0.1.44, Rust 1.65; structured spans/events; does not require Tokio. [Project](https://github.com/tokio-rs/tracing). | Adopt when solver jobs and diagnostics are present; keep formatting/subscriber choice in executable crates. |
| thiserror / anyhow | thiserror 2.0.21 needs Rust 1.77; anyhow for application context. | The pinned Rust 1.97.1 workspace supports the checked release. Add only when error context warrants it; avoid anyhow in library APIs. |
| Criterion | Apache-2.0/MIT, 0.8.2, Rust 1.86, statistics-driven microbenchmarking. [Project](https://github.com/criterion-rs/criterion.rs). | Add after a performance baseline and MSRV change; initial correctness tests do not require it. |

## Sparse solver choice

MNA assembly should use a sparse matrix representation, but do not equate sparse storage with a suitable solver. Circuit Jacobians can be nonsymmetric/indefinite (especially with ideal sources and nonlinear devices), so sparse Cholesky alone is not sufficient. Evaluate faer's sparse LU/QR alongside a maintained native scientific backend such as SuiteSparse KLU or SuperLU through a narrowly isolated adapter if its robustness/performance advantage outweighs FFI, build, and packaging costs. Compare realistic netlists for factorization correctness, singular/floating-node diagnostics, scaling, symbolic reuse across steps, and deterministic behavior. Preserve matrix diagnostics and report non-convergence clearly. No solver is selected for the eventual general MNA engine yet.

The current version, licensing, and bake-off review is in [the sparse MNA solver evaluation](mna-solver-evaluation.md). It is a research plan, not a measured solver comparison or final backend choice.

## Graphics and GPU policy

Keep render and physics backends independent. `wgpu` can be suitable for the 3D view; GPU field/solver computation must wait for an accuracy and data-transfer benchmark against a CPU `f64` reference. Never use `f32` shader math as the unexamined numerical source of truth. Bevy's convenience and feature set should be weighed against the extra app/window/render lifecycle and duplicate dependency surface if used inside GPUI. See the [viewport decision](decisions/ui-3d-feasibility.md); the prototype demonstrates the path with Bite GPUI, not upstream Zed GPUI 0.2.2.

## Validation gates before lock-in

1. Verify the exact release/revision and full license set (`cargo tree -e features`, license audit).
2. Confirm workspace MSRV on CI and Linux Wayland/X11 builds.
3. Build the smallest real integration prototype, not only a dependency graph.
4. Benchmark and test numerical behavior against declared reference problems.
5. Recheck upstream maintenance/activity and transitive native/system requirements before release.
