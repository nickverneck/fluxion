# Independent source review: GPUI measure-callback attribution

**Result: Pass; no blocking source or accounting issue found.**

Reviewed the temporary GPUI patch, Workbench journal hook, capture report, patch-verification record, and validation output for commit `83c17c5`.

## Findings

- The callback timer is guarded by both the debug-profiler feature and the per-frame diagnostic opt-in. In the callback wrapper, the gate is checked only after the window core and frame-state handles are downcast; the timer begins before the App downcast and `Window` wrapper construction, matching the report's stated boundary. The scope includes the callback body and these later wrapper/context operations. It excludes `MeasureContext::handles()` and the initial window/frame-state downcasts.
- Callback timing is accumulated as an outermost-interval union. Every callback invocation increments the count; entry while another callback is active increments the nested count. Nested callback time is therefore included once in the duration. The outer callback closes the interval, so sequential callback intervals are summed without overlap. The capture logs report zero nested callbacks, consistent with the invocation totals and the interval model.
- Root `Window::compute_layout` timing uses a depth counter and accumulates only outermost intervals, including nested layout calls once. Callback tracking is active only while this depth is nonzero. Frame counters/durations and the root sample are reset at `layout_roots` entry; the callback counters and durations are snapshotted immediately after the root prepaint call.
- The GPUI phase values and journal labels preserve the intended limits: callback time is a subset of compute-layout time; `compute_layout - callback_union` is a residual that includes layout-engine and GPUI work outside callback intervals; the root bounds/traversal bucket and surrounding prepaint residual are not described as pure element hooks or Taffy node time. Checked subtraction makes the attribution sample unavailable if interval totals do not reconcile.
- App-side retention is bounded to 60 root-attribution samples. Dropped and unavailable samples are counted separately, and callback invocation totals are computed from the retained matching samples. The output is emitted after the fixed capture rather than on every frame. Unit coverage checks zero/missing data, sample summaries, callback counts, and the 60-sample bound.
- The report's numeric summary matches the logged sample counts and displayed precision. Its interpretation is appropriately limited to aggregate callback cost for this fixed scene; it does not name a costly callback, attribute time to individual elements/nodes, claim pure Taffy timing, infer GPU execution/presentation timing, or claim a causal instrumentation-overhead estimate. The noisy 1256×756 control B and opposite comparison directions are disclosed.
- Feature gates and validation are consistent: profiling fields are behind GPUI's `profiler` feature; the environment opt-in is debug-only and evaluates false in release. The recorded default/profiler checks, 353 profiler tests, release check, debug build, formatting, diff check, and Clippy passed. The report identifies the pre-existing warnings.
- This is temporary diagnostic instrumentation in a disposable detached worktree. The Cargo path patch targets an ignored extracted registry copy; no maintained GPUI fork or product dependency decision is introduced.

## Independent patch verification

I copied the pristine `bite-gp-authoring 1.25.203` registry source, extracted the committed Workbench manifest/lockfile/source from `83c17c5`, applied `temporary-source.patch` with `patch --dry-run` and then applied it. All five resulting files byte-matched the measured GPUI and Workbench files. The clean application and comparisons passed.

The capture evidence remains limited to one fixed scene, one Linux/Wayland host, and the declared debug-profiler configuration. The next optimization step still needs callback-family attribution or a controlled element-level experiment before selecting a contributor.
