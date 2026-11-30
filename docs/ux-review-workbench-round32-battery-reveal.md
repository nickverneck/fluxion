# Battery voltage focus reveal — round 32

Date: 2026-11-30

## Scope and result

Round 31 showed that keyboard stops 20–23 are the Nominal voltage input and
Apply button, followed by the Voltage cutoff input and Apply button. At
1000×700 all four focus indicators were outside the visible inspector; at
1256×756 the lower cutoff controls were offscreen and Nominal voltage was at
the lower clip. This change reveals the specific control that receives focus
while preserving the existing Tab order and editable design model.

Each Battery editor records the painted bounds of its input and Apply button.
On Tab or Shift+Tab, the handler identifies the next stop and computes the
smallest vertical offset that puts that control inside the inspector viewport
with a 4 px margin for its focus outline. It clamps the result to the
scrollable range and notifies GPUI when the offset changes. If the focused
control is already inside the margin, the offset is unchanged. No editor was
hidden, no focus stop or model field changed, and keyboard traversal did not
apply the draft or activate any other control.

The reveal calculation has regression coverage for the eight Battery input /
Apply stops and their order, visible-control no-jump behavior, minimum
upper/lower reveal, and scroll-range clamping. The tests describe UI geometry;
they do not change or validate physical calculations. The fixed flat-OCV
battery and lumped thermal model boundaries are unchanged.

## Native Wayland verification

I used the native Wayland workbench under Hyprland 0.57.2 (`xwayland=false`)
at 1000×700 and 1256×756. Real Tab and Shift+Tab events were sent individually,
with a 0.8 s repaint wait before each screenshot. The Battery inspector stayed
selected, the Run # status remained blank, and no Apply action was activated.

At 1000×700, explicit stop captures 19–24 are
[stop 19](ux-evidence/workbench-round32-battery-reveal/21-stop-19-final-1000x700.png),
[20](ux-evidence/workbench-round32-battery-reveal/22-stop-20-final-1000x700.png),
[21](ux-evidence/workbench-round32-battery-reveal/23-stop-21-final-1000x700.png),
[22](ux-evidence/workbench-round32-battery-reveal/24-stop-22-final-1000x700.png),
[23](ux-evidence/workbench-round32-battery-reveal/25-stop-23-final-1000x700.png),
and [24](ux-evidence/workbench-round32-battery-reveal/26-stop-24-final-1000x700.png).
They show visible focus through the resistance Apply, both voltage inputs and
Apply buttons, then Project Name. The Battery input-to-Apply transition does
not scroll when both controls are visible.

The wide stops were recaptured from the cleaned final binary after temporary
diagnostic logging was removed:
[stop 19](ux-evidence/workbench-round32-battery-reveal/40-stop-19-1256x756.png),
[20](ux-evidence/workbench-round32-battery-reveal/41-stop-20-1256x756.png),
[21, Nominal Apply](ux-evidence/workbench-round32-battery-reveal/42-stop-21-1256x756.png),
[22, cutoff input](ux-evidence/workbench-round32-battery-reveal/43-stop-22-1256x756.png),
[23](ux-evidence/workbench-round32-battery-reveal/44-stop-23-1256x756.png),
and [24](ux-evidence/workbench-round32-battery-reveal/45-stop-24-1256x756.png).
The nominal input initially extended 10 px past the 420 px inspector viewport;
the reveal moved it by the minimum 14 px to fit the 4 px bottom inset. The
following Apply control already fit and caused no additional movement. The
cutoff input then scrolled into view when it received focus.

For the 1256×756 wrap recheck, I first captured Battery with its visible gold
focus marker, then sent 30 Tabs to Library, one more to Battery, and a 32nd to
Outbound. From the visibly focused Battery stop, 31 Shift+Tabs returned to
Battery. The workbench client remained mapped and alive at each captured
boundary. Evidence: [anchored start](ux-evidence/workbench-round32-battery-reveal/46-battery-anchored-before-cycle-1256x756.png),
[after 30 Tabs](ux-evidence/workbench-round32-battery-reveal/47-after-30-tabs-1256x756.png),
[after 31](ux-evidence/workbench-round32-battery-reveal/48-after-31-tabs-battery-1256x756.png),
[after 32](ux-evidence/workbench-round32-battery-reveal/49-after-32-tabs-outbound-1256x756.png),
and [after 31 reverse Tabs](ux-evidence/workbench-round32-battery-reveal/50-after-31-shift-tabs-battery-1256x756.png).

The round-31 independent critic had previously observed the client absent in
the capture after the 1256×756 wrap boundary. That run had no exit code or
matching log, so the cause was unknown. The anchored clean-build recheck did
not reproduce the disappearance. The original observation remains
unexplained; this pass does not establish its cause.

The 1000×700 full-cycle captures are
[Battery before the cycle](ux-evidence/workbench-round32-battery-reveal/27-battery-before-cycle-final-1000x700.png),
[after 30 Tabs](ux-evidence/workbench-round32-battery-reveal/28-after-30-tabs-1000x700.png),
[after 31](ux-evidence/workbench-round32-battery-reveal/29-after-31-tabs-battery-1000x700.png),
[after 32](ux-evidence/workbench-round32-battery-reveal/30-after-32-tabs-outbound-1000x700.png),
and [after 31 reverse Tabs](ux-evidence/workbench-round32-battery-reveal/31-after-31-shift-tabs-battery-1000x700.png).

## Automated checks

After removing temporary logging, I ran:

- `cargo fmt --check` — passed.
- `cargo +1.97.1 test --manifest-path Cargo.toml --quiet` — 99 passed, 0 failed.
- `cargo +1.97.1 clippy --manifest-path Cargo.toml --all-targets -- -D warnings` — passed.
- `cargo +1.97.1 build --manifest-path Cargo.toml` — passed.

## Independent reviews

The fresh [independent code review](ux-review-workbench-round32-battery-reveal-code-review.md)
found no blockers. It confirmed that the saved child bounds and scroll offsets
share the same coordinate space, reveal movement is minimal and clamped, and
Tab handling does not activate Apply or alter editor state.

The fresh [native Wayland UX critique](ux-review-workbench-round32-battery-reveal-critic.md)
passed at 1000×700 and 1256×756, including reverse traversal and the anchored
wide wrap check. It found no remaining actionable issue for backlog item 34.
Item 34 is complete. The wider P1 #11 remains open for screen-reader, high-DPI,
and task-based accessibility validation; this round does not claim to cover
those areas.
