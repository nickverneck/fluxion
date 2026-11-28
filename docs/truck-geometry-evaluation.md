# Truck STEP and tessellation evaluation (2026-11-28)

## Result

Truck is a viable Rust-native candidate for importing a bounded set of STEP boundary representations and producing render meshes. A small probe using the published crates imported and re-exported Truck's millimeter cube fixture and its torus fixture. The round trips preserved the sampled bounding-box extents, and the welded tessellations passed Truck's closed-shell check.

This is a feasibility result, not a production geometry decision. The test covered two simple upstream fixtures only. It does not establish broad STEP conformance, dimensional accuracy for arbitrary inputs, robust handling of malformed files, assembly preservation, or engineering-grade geometric tolerances.

## Version, maintenance, and licensing check

On 2026-11-28, `cargo info` reported `truck-stepio` 0.3.0 and `truck-meshalgo` 0.4.0 as the latest crates.io releases. Both declare Apache-2.0, and neither declares `rust-version`. Their crates.io release metadata dates both releases to 2024-09-20. The Truck repository itself had a commit on 2026-11-23, so repository development was active while the published crates were over two years behind. The `.cargo_vcs_info.json` embedded in the tested archives identifies the exact source commits: `c23d2c25c1cd83b615d35db72cc5a4432c693e17` for `truck-stepio` and `487292c3686c4efd4b4c01acef9ff86136f6f630` for `truck-meshalgo` / `truck-topology`. The experiment used the crates.io releases, not an unpinned Git dependency. The full transitive license graph still needs review before product integration.

`truck-stepio`'s crate-level status text says STEP input is future work, while the published crate also contains an `in` feature, `Table::from_step`, import tests, and an import/mesh/export test. Treat that status paragraph as stale; verify behavior against the exact crate release. Its documented export support is limited: it says models built with `truck-modeling` can be exported, but results of set operations cannot yet be exported.

The source repository's `resources4truck` submodule has no declared repository license in its GitHub metadata. The fixtures were downloaded only to temporary storage and were not copied into this repository.

## Reproduction

Environment: Rust `1.97.1` on Linux. The exact dependencies were pinned in a temporary Cargo project:

```toml
[dependencies]
truck-stepio = "=0.3.0"
truck-meshalgo = "=0.4.0"
truck-topology = "=0.6.0"
```

The complete harness is [truck-step-probe.rs](snippets/truck-step-probe.rs). To reproduce from the repository root:

The fixtures came from Truck's pinned test-resource submodule commit `9bf9de1426c5fc2f2b8d63f501dca0d3c53ebd91`:

```sh
curl -fL https://raw.githubusercontent.com/ricosjp/resources4truck/9bf9de1426c5fc2f2b8d63f501dca0d3c53ebd91/step/occt-cube.step -o /tmp/occt-cube.step
curl -fL https://raw.githubusercontent.com/ricosjp/resources4truck/9bf9de1426c5fc2f2b8d63f501dca0d3c53ebd91/step/occt-torus.step -o /tmp/occt-torus.step
sha256sum /tmp/occt-cube.step /tmp/occt-torus.step
# 1a1d1db351974ca8f34732c3aee32256c5eab108946ee40ebd48b5568b283f57  occt-cube.step
# 9f20f54fa321f9224f7557dfb2eb242415ca90ba581aec6dc90ea9ba6e0778b5  occt-torus.step
mkdir -p /tmp/truck-probe/src
cp docs/snippets/truck-step-probe.rs /tmp/truck-probe/src/main.rs
cat > /tmp/truck-probe/Cargo.toml <<'EOF'
[package]
name = "truck-probe"
version = "0.1.0"
edition = "2024"

[dependencies]
truck-stepio = "=0.3.0"
truck-meshalgo = "=0.4.0"
truck-topology = "=0.6.0"
EOF
CARGO_TARGET_DIR=/dev/shm/truck-probe-target cargo run --release --manifest-path /tmp/truck-probe/Cargo.toml -- /tmp/occt-cube.step /tmp/occt-torus.step
```

The fixtures were downloaded to `/tmp/occt-cube.step` and `/tmp/occt-torus.step`; Cargo compiled and ran successfully on Rust 1.97.1. It emitted future-incompatibility warnings for transitive `nom 3.2.1` and `quick-xml 0.22.0`; there were no Truck compile errors. The probe asserts exactly one imported shell, `ShellCondition::Closed` after welding/cleanup on both import and re-import, and the fixture's expected per-axis bbox extents. The bbox assertion uses absolute tolerance `1e-9` in fixture model units to allow f64 roundoff; it is a fixture regression tolerance, not a tessellation accuracy claim. Expected extents are 10 mm per side for the cube, and 24 × 24 × 4 mm for the torus (major/minor radii 10 mm / 2 mm in the fixture). The `0.01` tessellation argument is in fixture coordinate units; this evaluation did not derive it from a geometric error target.

## Observed output

| Fixture | STEP units / input extent | Imported shell | Tessellated mesh after welding | STEP round-trip |
|---|---|---|---|---|
| `occt-cube.step` | STEP declares `.MILLI.,.METRE.`; coordinates span 10 × 10 × 10 (mm) | 1 shell, 6 faces, 12 edges, 8 vertices | 24 positions, 12 triangles; `Closed`; extent 10 × 10 × 10 in model coordinates | 1 shell, 6 faces; extent remains 10 × 10 × 10; mesh `Closed` |
| `occt-torus.step` | STEP declares millimeters; torus radii 10 mm / 2 mm, extent 24 × 24 × 4 mm | 1 shell, 1 face, no explicit edges/vertices in the imported shell | 2,676 positions, 5,030 triangles; `Closed` | 1 shell, 1 face; extent remains 24 × 24 × 4 model units; mesh `Closed` |

The cube tessellation returned 24 positions for its 12 triangles. Truck's mesh documentation warns that tessellation of a solid is not necessarily closed; applying the welding/cleanup filter and checking `ShellCondition::Closed` is necessary for this test. The torus exercises curved geometry, but the probe did not compare its triangles against a certified surface-deviation bound.

## Integration limits and next step

- The cube fixture declares millimeters, and Truck returns its coordinates as `10.0` model units; its bbox remains `10.0` after STEP export/import. The import `Table` has no typed unit-context interface; unrecognized entities are retained as debug-formatted `Dummy` records. Separately, the `StepModel` writer hard-codes a millimeter unit context. ElectroCAD must parse and validate STEP unit assignments, convert coordinates to SI before they enter the physical project model, and convert to the writer's millimeter convention when exporting. This evaluation did not test round-tripping a non-millimeter fixture. Never assume Truck coordinates are meters.
- The demonstrated API converts shells. This probe did not preserve product/assembly hierarchy, names, colors, PMI, or material metadata. Those need explicit tests and adapters before the file can become the authoritative project geometry.
- `triangulation` returns a mesh that may need welding/cleanup. Its tolerance must be selected in known model units and its mesh quality must be independently bounded. The fixed tolerance used here is not an engineering recommendation.
- This probe tested only one planar solid and one analytic torus from Truck's own fixtures. Add pinned external fixtures for trimmed freeform faces, assemblies, rotated instances, multiple unit systems, and invalid/incomplete topology before claiming useful general STEP support.
- The exported shapes in this test came from imported B-rep shells. Boolean/set-operation export was not tested and is documented as unsupported by the crate status text.

**Recommendation:** keep Truck on the shortlist for native Rust B-rep conversion and render-mesh generation. Before adding it to production crates, build a non-authoritative import adapter that explicitly preserves units/metadata policy, applies bounded import/tessellation limits, and has fixture-based geometric checks. Do not let imported geometry acquire physical dimensions until the unit parser and conversion tests exist.

## Primary references

- [Truck repository](https://github.com/ricosjp/truck) and [the inspected repository commit](https://github.com/ricosjp/truck/commit/117470c2e2a8ce184177c6d76b41c8dd5b1b2935) (2026-11-23).
- [`truck-stepio` 0.3.0 on crates.io](https://crates.io/crates/truck-stepio/0.3.0), with [manifest](https://github.com/ricosjp/truck/blob/c23d2c25c1cd83b615d35db72cc5a4432c693e17/truck-stepio/Cargo.toml), [STEP API/status](https://github.com/ricosjp/truck/blob/c23d2c25c1cd83b615d35db72cc5a4432c693e17/truck-stepio/src/lib.rs), [round-trip tests](https://github.com/ricosjp/truck/blob/c23d2c25c1cd83b615d35db72cc5a4432c693e17/truck-stepio/tests/io/ioi.rs), and [`StepModel` output implementation](https://github.com/ricosjp/truck/blob/c23d2c25c1cd83b615d35db72cc5a4432c693e17/truck-stepio/src/out/topology.rs), which writes `.MILLI.,.METRE.` as its length unit.
- [`truck-meshalgo` 0.4.0 on crates.io](https://crates.io/crates/truck-meshalgo/0.4.0) and its [tessellation API and closure caveat at the packaged source commit](https://github.com/ricosjp/truck/blob/487292c3686c4efd4b4c01acef9ff86136f6f630/truck-meshalgo/src/tessellation/mod.rs).
- [Pinned fixture submodule revision](https://github.com/ricosjp/resources4truck/tree/9bf9de1426c5fc2f2b8d63f501dca0d3c53ebd91) and [cube fixture](https://github.com/ricosjp/resources4truck/blob/9bf9de1426c5fc2f2b8d63f501dca0d3c53ebd91/step/occt-cube.step).
