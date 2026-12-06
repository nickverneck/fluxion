# Fresh native Wayland UX review — Results magnetic probe

**Date:** 2026-12-05 (America/New_York)  
**Result:** The probe readout and controls worked at 1000×700 and 1256×756. The pass found two accessibility defects, now tracked as P2 backlog items 34 and 35.

## Environment and setup

The Workbench ran from `./prototypes/workbench-ui/run.sh` under Hyprland 0.57.2 on HDMI-A-1 at 3840×2160, 30 Hz, scale 1. Hyprland reported the ElectroCAD client as native Wayland (`xwayland=false`). The review used compositor-generated pointer and keyboard events; no physical input device was used.

I opened `/tmp/electrocad-magnetic-probe-review/electrocad.json`, which contains two 2 m routed conductors at x=±0.05 m. I ran to 5 s; Run #1 retained five reports and Results selected sample 5/5 at t=5 s. In Results, I changed the X probe coordinate from 0 to 0.01 m by keyboard, leaving Y=Z=0. The initial status asked for both route directions and displayed no fabricated zero field.

## Probe results and interaction

At 1000×700, scrolling Results exposed the complete probe card. The labels `Probe X/Y/Z`, their m units, Outbound/Return direction buttons, status, field values, and model assumptions were readable without overlap. At 1256×756, the full card fit above the energy ledger in one view. The Results charts and lower ledger require scrolling in the compact layout; this is separate from the probe card, which was fully visible at the captured middle position.

With Outbound set to Along and Return set to Against by pointer, AT-SPI exposed Bx=0 T, By=1.6576773213858038e−5 T, Bz=0 T, and |B|=1.6576773213858038e−5 T for sample 5. Changing Outbound to Against with Right changed By and |B| to 3.3232900702388122e−6 T. Space activated the focused option; Left returned Outbound to Along. Tab moved from the Outbound radio group to the selected Return option, and Shift+Tab returned to Outbound at 1000×700. The 1256×756 pass verified pointer selection, Right, Space, and Tab between the two groups. AT-SPI exposed each group as radio buttons with the selected state and one selected option per configured group.

The card states that it samples the selected retained report current as steady at the report endpoint, uses ideal zero-radius filament routes in vacuum, does not infer terminal connectivity, and is not an induction or transient Maxwell solution. The accessible group description contains the same assumptions. Moving from sample 5 to sample 4 changed By from 1.1589879104923887e−5 T to 1.1589879176557989e−5 T for the replacement project, consistent with the selected retained report current feeding the preview.

## Project replacement and failed-open behavior

I replaced the routed project with a second valid project named **Workbench replacement probe fixture**, with conductor paths at x=±0.07 m. After its 5 s run, the Results probe showed both direction groups unselected and the explicit `Choose Along or Against for both routes; current direction is not inferred.` status. The X coordinate remained 0.01 m; Y and Z remained 0 m. Run #2, the new project title, and five retained reports were visible.

I then opened a malformed JSON file. The panel showed **Open failed · invalid.json**; the window title remained **Workbench replacement probe fixture**, Run #2 remained complete at 5 s, and sample 5 plus the selected Outbound Along/Return Against directions and field result remained. No project was saved. See [replacement state](after-project-replacement-1256.png), [replacement run with directions reset](replacement-short-run-1256.png), and [failed-open state retained](after-failed-open-1256.png).

## Accessibility findings

### P2 backlog 34: Against descriptions contradict their names

At both sizes, the names correctly said **opposes stored vertex order**, but the Outbound and Return Against controls each used a description saying positive current **follows** saved vertex order. For example, the live Outbound Against node was:

```text
Name: Maps as “Outbound conventional current opposes stored vertex order”
Description: Maps positive discharge current for the Outbound route to its saved vertex order. Route terminal connectivity is not inferred.
```

The Return Against control had the same contradiction with “Return” substituted. The Along descriptions were consistent. Exact accessible nodes and states are in [the AT-SPI snapshot](sampled-field-1000.json); the fresh finding is tracked in [backlog item 34](../../../backlog.md).

### P2 backlog 35: an offscreen coordinate action activates the pinned Wh control

At 1000×700 with Results scrolled so the probe X entry was clipped above the scroll viewport, its AT-SPI node still reported `showing=true`, `focusable=true`, `enabled=true`, `focused=false`, with bounds `[236,165,151,29]`. The pinned Wh radio was `[293,164,37,29]`; the X entry center `[311.5,179.5]` overlaps the Wh center `[311.5,178.5]`. J was selected before the action. Invoking AT-SPI `Action.Click` on X returned success, but X remained unfocused and Wh became both selected and focused. The before/after trees are [before](probe-card-1000-mid.json) and [after](after-x-focus-1000.json); [the after screenshot](after-x-focus-1000.png) shows Wh selected.

At 1256×756 at the Results bottom, X was fully offscreen at `[304,-477,188,29]` but still reported `showing=true`, enabled, and focusable. Its AT-SPI `Action.Click` also returned success but left it unfocused; J remained selected and no other control changed. Compare [before](offscreen-coordinate-1256-before-action.json) and [after](after-offscreen-x-action-1256.json). By contrast, when X was visible, a synthetic pointer click focused the entry and keyboard editing changed it to 0.01 m; that visible path worked at compact size.

The offscreen behavior and exact nodes are tracked in [backlog item 35](../../../backlog.md). I did not invoke a real screen reader or audible speech.

## Cleanup and evidence

The Workbench and its `run.sh` process were closed without saving. Hyprland returned to the original Ghostty client only, at `(22,22)` and 3796×2116 on workspace 1. The cursor returned to `(600,265)`. The monitor geometry and workspace state match the before snapshot. `toolkit-accessibility`, screen-reader preference, and AT-SPI `IsEnabled` were all restored to `false`. The before/after state files are included here.

The pointer/keyboard events were compositor-generated, not physical-device input. This pass did not test Orca speech, physical input, high-DPI scaling, or field-solver correctness. The field values are live application output; independent numerical validation belongs to source review.

Evidence includes [the input log](input-log.jsonl), [visible probe at 1000×700](sampled-field-1000.png), [keyboard and field state at 1256×756](keyboard-radio-1256.png), [AT-SPI snapshots](after-failed-open-1256.json), and the [SHA-256 manifest](SHA256SUMS).
