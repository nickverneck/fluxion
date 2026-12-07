# ADR: Compositor presentation feedback is not a current release gate

## Status

Accepted for the current engineering Workbench scope. Revisit if the product
adds a user-facing frame-latency diagnostic or a time-critical visual workflow.

## Context

The Workbench targets responsive rendering at 60 FPS or higher where practical,
but the pinned GPUI API does not expose the Wayland connection or surface to the
application. Exact per-commit presentation feedback would need an optional
`wp_presentation` binding and event/clock metadata plumbing in GPUI's Linux
backend, followed by a diagnostics API and maintained backend changes.

Existing measurements answer narrower questions. GPUI's frame callback supports
pacing but does not identify when a particular surface commit was presented.
The GPU timestamp feasibility prototype measured only the viewport command
buffer, not GPUI's text and panel passes, final surface composition, or
compositor presentation. Neither is an end-to-end frame-presentation measure.

## Decision

Exact compositor presentation feedback is not a release gate for the current
engineering Workbench. Its present scope has no user-facing frame-latency
diagnostic or time-critical visual interaction that depends on per-commit
presentation timestamps. The cost of extending and maintaining the pinned Linux
backend is not justified for the current product need.

Keep the presentation metric unavailable. Do not infer a presented-frame rate
from GPUI frame callbacks, viewport GPU timestamps, or CPU draw timings. Retain
the 60 FPS goal as a practical responsiveness target; this decision does not
claim that the target has been met or waive future end-to-end performance
validation.

## Consequences and revisit criteria

- The application adds no Wayland protocol binding, GPUI fork, or presentation
  timestamp API for this release scope.
- Unsupported or unmeasured presentation timing remains explicitly unavailable;
  it is not shown as zero and is not replaced by a proxy metric.
- Reopen this decision if a user-facing frame-latency/cadence diagnostic is
  required, if a time-critical visual interaction needs evidence of display
  timing, or if release acceptance begins depending on confirmed presented
  frames rather than rendering/pacing callbacks.
- A future implementation must request feedback for the same surface commit,
  handle both `presented` and `discarded` events, retain the compositor clock ID
  and available output/refresh metadata, detect protocol support, and report
  unsupported or discarded samples explicitly. Validate the signal against
  end-to-end behavior before using it to claim a frame-rate target.

## References

- [Wayland presentation and GPU timestamp feasibility](../ux-evidence/wayland-presentation-gpu-timestamp-feasibility.md)
- [Independent source review](../ux-evidence/wayland-presentation-gpu-timestamp-source-review.md)
