# Selected route marker zoom — independent source review

## Review outcome

No blocking source issue found. The implementation keeps marker size in window-logical pixels across zoom/depth and converts it through the current GPUI scale factor into backing pixels. It places the marker around the selected route point in clip-space X/Y while retaining that point's clip-space Z/W. Route geometry and selection semantics remain unchanged.

## Findings

- The WGSL offset conversion is consistent with the render target: X adds `2 * dx / width` to NDC and Y subtracts `2 * dy / height`; multiplying by clip W before writing `@builtin(position)` preserves the requested post-projection pixel offset under perspective.
- `gpu.bounds()` is logical-sized in the draw closure, and target dimensions are rounded after multiplying by `gpu.scale_factor()`. Marker radii multiply by the same factor, so the ratio of offset to backing extent stays constant at high DPI and fractional scales.
- The Rust `CameraUniform` layout is 80 bytes (64-byte `mat4x4` plus 16-byte `vec4`), matching the WGSL offsets/alignment. `Vertex` attributes are contiguous `Float32x3`, `Float32x4`, and `Float32x2`; ordinary scene/route vertices initialize their offsets to zero.
- Marker segments are emitted after their selected route, and the shared route pipeline uses `LessEqual` depth testing. Since marker endpoints share the selected center position and the shader changes neither clip Z nor W, ordinary foreground occlusion and near/far clipping remain active.
- The renderer uses viewport dimensions clamped to at least 1 px and rejects non-finite/non-positive scale factors before constructing the uniform/marker batch.
- The marker builder receives the normalized display-space saved vertex and does not mutate project geometry. Existing selection-role/index guards remain in place.
- New tests emulate the shader projection for portrait/square/landscape sizes, 1×/2× scaling, zoom/depth ranges, edge crossing, and near/far clipping. They verify exact world-position preservation and equal projected depth. This is good CPU regression coverage, but it does not exercise actual GPU rasterization or depth occlusion; the separate native Wayland pass is still required before marking the backlog item complete.

## Validation run

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml selected_marker -- --nocapture` — 6 passed, 0 failed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets -- -D warnings` — passed.

The implementation report records the broader 185-test suite, prototype build, formatting, and diff checks. I did not rerun those checks in this review. Native Wayland rendering at 1000×700 and 1256×756 remains pending.

## Follow-up

The Wayland critic should verify visible marker size at both window sizes, compare near/far zoom, and ensure the marker still disappears behind genuinely nearer geometry. If a representative occluding surface is unavailable in the route-only view, report that limitation instead of treating CPU depth equality as live occlusion evidence.
