# Final P2 #24 source review

Fresh independent review found no blocking source issue. The pinned Inspect/Edit actions share one row. Edit route follows the Measure controls in Tab order at index 78, then focuses the existing point-number input and uses its existing scroll target. It adds no route state and does not mutate the design or simulation.

Ordinary unapplied drafts now show a compact visible `Draft not applied` status beside Reset draft and adjacent to the coordinate inputs. Its full explanation remains the accessible status label. Pending-navigation confirmation text and its Discard/Keep actions retain their original position and behavior. The regression checks pinned bounds, status ordering/intersection, X visibility, Go reveal, and preservation of saved geometry, draft, measurement, and run at compact and wide sizes.

The GPUI harness manually invokes scroll targets because it does not run the production next-frame callback; it checks that the status intersects Properties rather than claiming the entire status card fits its 100 px viewport. The [native Wayland retest](status-retest.md) verified the production callback, full visible status, and focused X at both sizes.

Validation reported by the implementation agent:

- `cargo test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support` — 287 passed.
- `cargo clippy --manifest-path prototypes/workbench-ui/Cargo.toml --all-targets --features gpui-test-support -- -D warnings` — passed.
- `cargo build --manifest-path prototypes/workbench-ui/Cargo.toml` — passed.
- `cargo fmt --manifest-path prototypes/workbench-ui/Cargo.toml -- --check` — passed.
- `git diff --check` — passed.
