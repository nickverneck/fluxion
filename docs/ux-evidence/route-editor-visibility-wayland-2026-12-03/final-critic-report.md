# Final P2 #21 Wayland review

## Result

Built and launched the refined `electrocad-workbench-prototype` on native Wayland (`xwayland=false`) at 1000×700 and 1256×756. The saved 70-point outbound fixture loaded and completed a 3 s run at each size.

At both sizes, the Measure target and button stayed pinned while Properties scrolled. Measuring saved P1→P2 exposed the primary chord-distance result. At 1000×700 the card became fully visible after one Properties scroll step. The card remains in the scrollable body and is filtered to the matching saved route and point.

The Go P2→P1 flow focused X and revealed it. Typing `.1` kept the focused field fully visible despite the draft-feedback row:

- **1000×700:** X bounds were y=433–464 after typing; saved P1 stayed x=0 m and the result remained complete at 3 s.
- **1256×756:** X bounds were y=485–516 after typing; saved P1 stayed x=0 m and sample 3/3 remained complete at 3 s.

The production frame-callback path passed at both sizes. No saved geometry or completed simulation result changed.

## Follow-up UX finding

After Measure auto-reveals its result, the Go point editor is far above the current Properties position. At 1256×756, a direct AT-SPI activation of the offscreen Go button returned success without changing P1. The route-number entry was around y=−3,800 px after the result reveal. It took **57 additional Up-arrow activations** at 64 px per step, following an initial 10-step attempt and one ineffective Down attempt, before the Go row was visibly usable. Keep the result scrollable, and add a one-action way to return to route editing or restore the editor position after viewing the result. Verify Tab focus on Go remains visible.

## Evidence

All screenshots are unscaled client captures. Logs include AT-SPI names, states, text and bounds; AT-SPI emitted cache-signature warnings, but returned the values used for this review.

- Compact result and pinned controls: `final-1000-after-measure.png`, `final-1000-measure-scrolled.png`, `final-pinned-scroll-1000.log`.
- Compact Go and draft: `final-enter-go-p2-1000.log`, `final-go-p1-after-p2-1000.log`, `final-draft-1000.log`, `final-1000-draft-01.png`.
- Wide result and pinned controls: `final-1256-after-measure.png`, `final-pinned-scroll-1256.log`.
- Wide scroll effort and Go: `final-scroll-up55-1256.log`, `final-go-visible-1256.log`, `final-go-p2-1256.log`, `final-go-p1-after-p2-1256.log`.
- Wide draft and preserved run: `final-draft-1256.log`, `final-1256-draft-01.png`.

The refined implementation passed the 287-test suite, strict Clippy, formatting, and build before this review; this review rebuilt the current binary successfully. No source or project files were changed. Workspace 2 is active again, its two Chrome windows retain their original positions and sizes, and the workbench remains isolated on workspace 3.
