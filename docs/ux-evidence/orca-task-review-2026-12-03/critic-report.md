# Live Orca review — 2026-12-03

## Scope and method

Reviewed the ElectroCAD workbench in native Hyprland Wayland with Orca 51.2 and AT-SPI enabled. Navigation/activation used Hyprland synthetic Tab/Enter events, with AT-SPI `GrabFocus` also used to focus a few named controls for inspection; no physical keyboard or pointer was used. The review covered project name/path and actions, hierarchy selection, representative design inputs, both energy-residual tolerance inputs, the one-hour run, and retained Results samples. No design properties were edited and no project was saved.

The Orca debug log records speech strings dispatched by Orca. The temporary Speech Dispatcher setup also delivered its speech stream to PipeWire, but this review did not include human listening, so it makes no claim about intelligibility or audio quality. The captured viewport screenshots are `results-last-sample.png` and `results-tolerance-placeholder.png`.

## Observations

### Focus and announcement sequence

1. Focused Project name → `Project name entry 48 V discharge bench` → name and keyboard-editing description.
2. Focused project path → `ElectroCAD project file path entry electrocad.json` → relative-path and editing description; then focused Save, Save As, and Open. Actions were inspected but not activated.
3. Moved through Battery, Outbound, Return, and Load hierarchy rows; selected Outbound. Then focused Outbound AWG, initial temperature, and shared ambient temperature inputs. Labels/help were spoken, values were silent.
4. Focused `Run 1 hour` and activated it with synthetic Enter. Orca repeated the focused button description but did not announce run completion or Results readiness.
5. Focused Absolute tolerance, then Relative tolerance; both announced `Required` despite the “Leave blank” descriptions.
6. Focused Previous at sample 3600 and activated it: Orca announced sample 3599 plus its exact values. Tabbed to Next and activated it: Orca announced sample 3600, the unavailable state, and its exact values.

The one-hour run was triggered through the focused `Run 1 hour` button; the command palette was not separately exercised in this pass.

### Project and hierarchy

- The project-name entry announced `Project name entry 48 V discharge bench`; its description gave the stored-name constraints and text-editing shortcuts. The project-path entry announced `ElectroCAD project file path entry electrocad.json`, followed by its path semantics and shortcuts. Both exposed the `Text` interface.
- Save, Save As, and Open were announced with clear button names; Save As and Open had useful action descriptions. None was activated.
- Battery, Outbound, Return, and Load hierarchy rows were announced with names and keyboard guidance. The Outbound row included its design summary (`Cu · AWG 12 · 2.00 m`). Selecting Outbound with synthetic Return updated its selected state without a separate selection-change utterance.

### Design input values — actionable

- `Outbound wire conductor size in AWG` was announced as `Outbound wire conductor size in AWG entry`, followed by `Enter a whole AWG size from 0 through 40.` Its AT-SPI interfaces were `Accessible`, `Action`, and `Component`; it had no `Text` or `Value` interface, and Orca did not announce the current `12` AWG value.
- The same missing-value pattern was observed for `Outbound wire initial temperature in °C` and `Shared ambient temperature in °C`. Their labels and range/help descriptions were spoken, but their current values were absent and their interfaces likewise lacked `Text`/`Value`.
- By comparison, `Absolute simulation target time in seconds` exposed `Text` and `Value` and announced its current value, `3600`.

### Tolerance inputs — actionable wording mismatch

- The blank `Absolute tolerance · J` and `Relative tolerance · fraction` controls exposed `Text` but not `Value`. Their placeholder attribute was `Required`, although the help text explicitly said `Leave blank until choosing an explicit tolerance.` The accessible REQUIRED and INVALID_ENTRY states were both false.
- Orca announced `Absolute tolerance · J entry Required` and `Relative tolerance · fraction entry Required`, then explained each accepts a finite nonnegative number and may be left blank. This is a contradictory cue for users who rely on the spoken placeholder. No tolerance was entered or applied.

### Results navigation and announcements

- The accessible `Run 1 hour` button announced its name and the description `Run the read-only demonstration model for one simulated hour from its initial state.` Activating it produced 3,600 retained reports through one simulated hour.
- With focus remaining on `Run 1 hour`, no completion or Results-ready announcement appeared in the Orca speech output. The focused button label/description was spoken again; the new result state was not announced. Treat this as a completion-announcement gap in the reviewed workflow.
- The chart group exposed a useful accessible description containing report count, series/units, time range, displayed axis range, and envelope rules. However, the group was not focusable in the observed tree, and `Component.GrabFocus()` did not move focus or trigger speech. This pass did not establish whether Orca browse/object navigation can reach that group.
- The retained-sample controls worked and produced exact spoken sample data. On Previous, Orca announced `Sample 3599 of 3600 · t = 3599 s`, followed by: `Selected values are from one retained StepReport. Visible values are rounded to eight significant digits. The exact shortest round-trip f64 values are: Sample 3599 of 3600 · t = 3599 s. Circuit current: 1.9915955384195454 A · Battery terminal voltage: 47.84067235692643 V · Load voltage: 47.79829292206909 V. End-of-step conductor temperatures: Outbound · Cu AWG12: 25.327233609873584 °C (end-of-step) · Return · Cu AWG12: 25.327233609873584 °C (end-of-step).. Conductor temperatures are after the thermal step; simulation data and energy accounting are not changed by sample selection.`
- On Next, Orca announced `Sample 3600 of 3600 · t = 3600 s`, then `Next retained simulation sample, unavailable grayed`, followed by the full current sample description and values. The endpoint sample values included 1.9915955384195454 A, 47.84067235692643 V battery terminal, 47.79829292206909 V load, and 25.327233609875993 °C for both conductors. The sample changes were announced accurately; the repeated endpoint description is verbose, and `end-of-step)..` contains a doubled period.

## Recommended follow-up

1. Expose current numeric design values through an accessible value/text interface and ensure Orca reads them when each control receives focus.
2. Remove or replace the `Required` placeholder for optional blank tolerance controls; retain their explanation that blank means the default/no explicit limit.
3. Announce a concise run-complete state and make Results availability discoverable without moving focus manually.
4. Review chart group focus/navigation support and shorten repeated sample narration while preserving accessible exact values on demand.

## Evidence and limitations

- `orca-speech-excerpts.txt` contains selected Orca `SPEECH OUTPUT` log lines, including the first-to-previous-to-next sample utterances.
- `results-last-sample.png` and `results-tolerance-placeholder.png` show the reviewed Results state and tolerance placeholder.
- This was a compact accessibility task review, not a full keyboard audit or screen-reader usability study. The app, Orca, and speech path were active, but no human-rated audio assessment was performed.
