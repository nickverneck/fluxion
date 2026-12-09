# Independent source review: magnetic-probe chip clearance

**Verdict: approved; no remaining source blockers.**

The reviewer approved `main.rs` SHA-256 `351696bd216aaea6e7923faa4618917f1eb1a4f576dcf4444f3afaadd800f15a` and `viewport.rs` SHA-256 `19c2a7a7429aa21a714b9fafe64f870ff72c62a588a755355b36c404c32057c8`.

The review confirmed that projected terminal centers use the render/picker transform and current camera, including centers up to the rendered marker extent plus the clearance margin beyond canvas edges. The regression places a valid-depth marker center in `(-3 px, 0 px)`, verifies that its 19.575 px outer diamond overlaps the former 16 px chip inset, and asserts the colliding candidate is rejected. The reviewer also approved the one-line chip bounds, 24 px clearance, fixed UI keepouts, resize/camera recomputation, accessible status name, no-safe-slot Results fallback, and design/run/ledger/camera/sample invariance coverage.

Independent validation: `cargo +1.97.1 test --manifest-path prototypes/workbench-ui/Cargo.toml --features gpui-test-support magnetic_probe` passed **31 tests, 0 failed**. Native Wayland review is tracked separately because TestPlatform does not exercise compositor-level pointer dispatch.
