# Initial-sample Previous navigation — native Wayland critic

## Setup

Reviewed the current workbench on Hyprland 0.57.2, native Wayland
(`xwayland=false`), at scale 1 on a 3840×2160 display. The floating window was
tested at 1000×700 and 1256×756. The workbench ran the reduced-order demo to an
absolute target of 2 s, retaining two reports. I selected sample 1 by focusing
Previous at sample 2 and sending Return through Hyprland's `send_shortcut`
dispatcher. No design values were changed or saved.

AT-SPI `IsEnabled` was `false` before the review and temporarily set to `true`
to expose the AccessKit tree; it was restored to `false` after review.
GNOME's screen-reader preference was `false` and toolkit accessibility was
`true` before and after the check. No Orca process was active. After the
workbench closed, Hyprland returned to the original single tiled Ghostty window
at 3796×2116. No project file was created.

## First-sample keyboard traversal — passed at both sizes

At sample 1 of 2, the AT-SPI tree retained a Previous Button named
`Previous retained simulation sample, unavailable`. Its description remained
`Moves only the selected report sample.` and its `ENABLED` and `SENSITIVE`
states were absent. Next remained enabled.

At each window size, I focused the Wire-temp chart detail button with AT-SPI
`Component.GrabFocus` and sent a generated Tab key through Hyprland. Focus
skipped Previous and landed on enabled Next. AT-SPI reported Next as focused;
the screenshots show a visible focus ring on Next and no focus ring on
Previous. The disabled Previous button remained represented in the tree with
its unavailable explanation.

| Window | First-sample state and Tab result |
|---|---|
| 1000×700 | [Screenshot 43](43-disabled-previous-skipped-1000x700.png) |
| 1256×756 | [Screenshot 44](44-disabled-previous-skipped-1256x756.png) |

When Return moved from sample 2 to sample 1 while Previous itself was focused,
that existing focus remained on the now-disabled button until the next focus
movement. The sequential Tab retest confirmed that the disabled button is not
a Tab destination and that Next receives the visible focus indication. Keep
this activation-transition detail in mind if the sample controls later change
their focus behavior.

## Limits and cleanup

All keyboard events were generated through Hyprland, and focus was set through
AT-SPI. This does not verify a physical keyboard, Orca speech, or audible
output. The project was not saved.
