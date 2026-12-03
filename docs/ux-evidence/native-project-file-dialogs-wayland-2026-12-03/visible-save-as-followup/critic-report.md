# Visible Save As action — live Wayland follow-up

Date: 2026-12-03

## Setup and method

I launched the workbench with `./prototypes/workbench-ui/run.sh` in Hyprland
0.57.2 on HDMI-A-1 at scale 1. The workbench was native Wayland
(`xwayland=false`). I resized its client surface to exactly 1000×700 and
1256×756 logical pixels. The original session had AT-SPI disabled; I enabled
it for this check and restored `org.a11y.Status.IsEnabled=false` afterward.

This review used AccessKit's live AT-SPI tree/actions and Hyprland's synthetic
key-state dispatcher. It did not use a physical keyboard or pointer. Orca was
not used.

## Layout and accessibility

At both client sizes, Save, Save As, and Open appear in one Project-panel row.
The full “Save As” string does **not** fit its button: it extends past the
button's right border into Open and is clipped/overlapped. The full-window
captures make the row look compact; the enlarged row crops make the defect
clear. See [1000×700](initial-1000x700.png), [1256×756](initial-1256x756.png),
[1000×700 row crop](save-as-row-crop-1000x700.png), and [1256×756 row
crop](save-as-row-crop-1256x756.png).

At 1000×700, the live AT-SPI node for the visible action was named `Save
project as`, had Button role, was enabled, and exposed a `click` action. Its
visible label was “Save As”. The focused state was assigned to Project name
through AT-SPI Component focus, then a synthetic Tab was sent through Hyprland
between controls. The observed sequence was:

`Project name → Save project → Save project as → Open project → Show project path → Open command palette`

At this compact height, the path field is collapsed; the Path toggle is the
next visible project control. Save As received the focus between Save and
Open, as intended. See [focused Save As](save-as-focused-1000x700.png).

## Activation and cancellation

With the Save As button focused at 1000×700, a synthetic Return key opened the
native GTK portal “Save File” chooser. Escape closed it and returned to the
workbench. The Project status exposed `Save As canceled · current project
unchanged`. See [the Save chooser](save-chooser-1000x700.png).

This fresh session had no retained simulation results, so it could not verify
live result preservation. The path field was collapsed during the check; I
did not read the hidden path value before and after cancellation. Existing
GPUI test-support coverage checks cancellation state preservation. No project
was saved, and no `electrocad.json` was created.

## Finding and follow-up

**P2 — Fix Save As label overflow at compact and wide sizes.** Make the full
visible label fit inside its own hit target without crossing into Open, or use
a shorter visible label while retaining the accessible name `Save project as`.
Retest the row, focus ring, and keyboard activation at 1000×700 and 1256×756.

## Cleanup and limits

The workbench was closed, AT-SPI was restored to `false`, and the original
Ghostty window was restored as the only tiled window on workspace 1. Temporary
files were not created. This check covers native Wayland at scale 1 only; it
does not establish X11, Orca speech, or physical-input behavior.
