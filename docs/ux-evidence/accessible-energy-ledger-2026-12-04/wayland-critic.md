# Accessible energy ledger — native Wayland critic

**Date:** 2026-12-04
**Platform:** Hyprland 0.57.2, native Wayland, 3840×2160 at scale 1
**Test window:** separate PID 286821; 1000×700 and 1256×756
**Result:** visible ledger passes; exact ledger values fail the assistive-technology acceptance check.

## Workflow

Using a separate, unsaved workbench process, I selected Load, changed its
resistance from 24 Ω to 12 Ω, applied it, set Run Until to 3 s, and completed
Run #1 at 3.000 s with three retained reports. I used the same completed run
while resizing from 1000×700 to 1256×756. No project was saved.

At both sizes, I moved the selected report from sample 3 to sample 2. The
sample panel reported **t = 2 s** while the ledger Group description continued
to identify the cumulative run snapshot at **t = 3 s**. The ledger values
visibly remained the 3 s totals. The completion status and Load selection/value
were retained.

The visible ledger values were:

| Ledger entry | Visible value |
|---|---:|
| Battery chemical decrease | 5.711805e2 J |
| Battery internal-resistance heat | 3.776009e0 J |
| Load energy | 5.664013e2 J |
| Wire stored heat · aggregate | 9.946382e-1 J |
| Net wire-to-ambient convection · aggregate | 8.516898e-3 J |
| Numerical residual | −7.927686e-15 J |

The six-digit display formatting matches the earlier pre-change capture for
the same 12 Ω / 3 s run. This review did not independently validate the
simulation arithmetic.

## Accessibility result

The AT-SPI tree exposed a named `Run energy ledger` panel with its boundary and
snapshot-time description, a named `Energy ledger entries, values in joules`
list, six `list item` rows with the intended names and sign descriptions, and
the named `NO LIMIT · choose and apply both tolerances` status. The residual
description includes its balance equation and clarifies that it is numerical
imbalance rather than a physical transfer.

The exact values were not exposed. At both window sizes, each of the six
ListItems had **zero children**, and direct `Atspi.Text.get_text` calls failed
with `Unknown interface 'org.a11y.atspi.Text'`. No exact Joule value appeared
in any accessible name, description, or Text content. The expected values
were visible in the screenshots but unavailable through the tested
accessibility interfaces. No TextRun descendants appeared in the AT-SPI tree.

Because no accessible value nodes or text were present, this review cannot
confirm duplicate-value behavior or spoken announcements. It confirms the
source's synthetic TextRun values do not reach the tested native AT-SPI tree.
No Orca speech or human-rated listening test was performed.

## Evidence

- [Full AT-SPI snapshot at 1000×700](live/ledger-1000x700.json) and [text-interface snapshot](live/ledger-1000x700-text.json).
- [ListItem Text probe at 1000×700](live/list-item-text-probe-1000x700.json) and [all-node interface probe](live/atspi-all-nodes-1000x700.json).
- [Ledger rows at 1000×700: first rows](live/ledger-up-3-1000x700.png) and [ambient/residual rows](live/ledger-down-1-1000x700.png).
- [Full AT-SPI snapshot at 1256×756](live/ledger-1256x756.json) and [text-interface snapshot](live/ledger-1256x756-text.json).
- [ListItem Text probe at 1256×756](live/list-item-text-probe-1256x756.json) and [all-node interface probe](live/atspi-all-nodes-1256x756.json).
- [Ledger rows at 1256×756: first rows](live/ledger-up-3-1256x756.png) and [ambient/residual rows](live/ledger-down-1-1256x756.png).
- [Sample 2 at 1000×700](live/sample-two-1000x700.json), [sample 2 at 1256×756](live/sample-two-1256x756.png), and the [1000×700 completion and selected-sample accessibility snapshot](live/ledger-1000x700-relevant.json).

Input was synthetic: AT-SPI actions, injected keyboard input, and an injected
pointer click. The AT-SPI adapter logged an unknown-signature warning during
tree updates; names, roles, descriptions, extents, and Text-interface results
were still captured. This was not a physical-device test.

## Cleanup

Only critic-owned PID 286821 was closed. Workspace 2 is active; AT-SPI is
disabled, toolkit accessibility is restored to `true`, and screen-reader mode
is `false`. The original PID 259162 remains alive on workspace 3 at
`(100,100)`, 1256×756, native Wayland. See [pre-cleanup state](live/pre-cleanup-state.json)
and [cleanup state](live/cleanup-state.json).
