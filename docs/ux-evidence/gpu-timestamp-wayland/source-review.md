# Independent source and evidence review

Fresh read-only review of the isolated P1 #4 timestamp-query prototype found no acceptance blockers. The reviewer checked explicit opt-in and capability gating, unsupported-feature reporting and device-creation retry behavior, viewport-only query bracketing, one in-flight asynchronous readback with nonblocking polling, tick ordering and timestamp-period conversion, and the contents of the evidence bundle.

The initial evidence audit did not assert sample indices were consecutive. That check was added to `audit.py`; the reviewer then verified the assertion, reran the audit, and confirmed the run-evidence checksum set. The final 16-run bundle also independently passes `audit.py` and the current complete checksum manifest.

The query prototype is a temporary patch against pinned `bite-gp-wgpu 1.25.203`; no product code or dependency override is included in this evidence commit. A full standalone test of the packaged GPUI crate was unavailable because its normalized registry manifest omits its workspace `gpui` dev dependency. The exact feature-gate module instead passed a separate one-test offline harness, and the workbench profiler suite passed 358 tests with strict Clippy, formatting, and build checks.

This review accepts only the bounded diagnostic experiment. Its samples cover the viewport command stream on the recorded RTX 3080/Vulkan/driver combination; they do not establish compositor presentation time, general timestamp precision, or whole-application GPU performance. A persistent integration still requires a GPUI API hook or maintained patch/fork.
