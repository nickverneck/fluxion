# Native project file dialogs — live Wayland critique

Date: 2026-12-03

## Setup and method

I launched the current workbench with `./prototypes/workbench-ui/run.sh` in the
active Hyprland session. The workbench was native Wayland (`xwayland=false`) on
HDMI-A-1 at 3840×2160, scale 1. The session began with AT-SPI disabled; I
temporarily enabled it to invoke and inspect AccessKit actions, then restored
the disabled state. The live FileChooser backend was
`xdg-desktop-portal-gtk`; the Open prompt appeared as a native GTK portal
window. I used a temporary virtual keyboard for chooser keyboard input. No
physical keyboard or pointer was used, and Orca is not installed.

## Observed flows

- **Open chooser and cancellation:** The Project panel's `Open project` action
  opened a native chooser titled “Open File”. It opened in Recent and showed
  general files because the pinned GPUI prompt does not provide a JSON filter
  or an Open starting directory. Escape closed the chooser and returned the
  active window to ElectroCAD. The Project status exposed “Open canceled ·
  current design preserved”; the prior path and initial project remained.
  See [Open chooser](open-picker.png) and [after cancellation](open-cancel.png).
- **Dirty-project protection:** Selecting a valid V3 fixture through the
  chooser's Ctrl+L location entry triggered the existing confirmation:
  “Unsaved design changes will be replaced. Continue?” The `Replace` and
  `Keep editing` buttons were visible. Choosing `Keep editing` kept the current
  edited design and retained the selected path. See
  [dirty Open confirmation](dirty-open-confirmation.png).
- **Successful Open:** Reopening the fixture with a clean saved baseline
  loaded it. The project-name Text node read `70 point outbound context UX
  fixture`, confirming that the selected file reached the active project
  model. See [successful Open](open-success.png).
- **Save As discoverability and chooser defaults:** `Save project as…` was
  available as an accessible command in the Command palette. Its native Save
  File prompt opened in the current path's directory
  (`/tmp/electrocad-dialog-critic`) and suggested `valid-fixture.json`. The
  filename base was selected for editing. See
  [Save As chooser](save-as-picker.png).
- **Save As cancel and success:** Escape closed Save As without changing the
  editable path; after cancellation, AT-SPI still read
  `/tmp/electrocad-dialog-critic/valid-fixture.json`. I then selected a new
  temporary filename. The file was created as valid JSON, the editable path
  updated, and Project status read “Saved
  /tmp/electrocad-dialog-critic/saved-result.json”. See
  [saved status](save-as-success.png).
- **Focus return:** Before a second Open prompt, I gave the `Open project`
  button AT-SPI focus. After Escape closed the native chooser, Hyprland again
  reported the ElectroCAD window active and the Open button retained AT-SPI's
  focused state (`0x43001900`, including the Focused bit). See
  [focus after return](open-focus-return.png).

## Findings and follow-up tasks

1. **P2 — Make Save As easier to discover.** The Project panel has visible
   Save and Open buttons, while Save As is only in the Command palette. Add a
   visible Save As action or a clearly labeled project menu entry, and check
   its focus order and fit at compact and wide workbench sizes. The palette
   command itself is accessible and opened the native dialog successfully.
2. **P2 — Add an Open project file filter when the dialog API permits it.** The
   native Open dialog initially showed unrelated file types and GPUI's pinned
   API has no filter or initial-directory option. A JSON filter would reduce
   accidental selection of unsupported files; until the API supports this,
   the strict project loader remains the final validator and the typed path is
   available.

## Limits and cleanup

This pass did not test overwrite confirmation, an unavailable portal backend,
X11, physical input, or Orca speech. It verified app focus restoration through
AT-SPI after the native chooser closed, but did not inspect the portal window's
own AT-SPI tree. The live run did not begin with simulation results, so live
result-retention on Open cancellation was not checked here; the GPUI test
support case covers preservation of the existing run status.

The valid fixture, Save As output, keyboard helper, and raw captures were kept
outside the repository under `/tmp` and removed after review. The workbench was
closed, the original Ghostty window remained on workspace 1, and AT-SPI was
restored to `IsEnabled=false`. This was one native Wayland display at scale 1;
it is not an X11 or spoken screen-reader validation.
