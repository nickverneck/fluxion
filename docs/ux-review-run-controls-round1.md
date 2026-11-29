# Run controls: live UX review, round 1

Linux X11, i3, current uncommitted prototype launched with `run.sh`; inspected at 1000×700 and 1256×756 client sizes. This is an interaction review, not independent physics validation or screen-reader testing.

## Findings and tasks

1. **Successful completion reads as an error.** Run Until 10 s reached 10.000 s / 10 reports, but the status immediately said “Invalid target · target must be later than current simulation time.” Run 1 hour likewise reached 3600 s / 3600 reports with the same error. Single Step from 3600 to 3601 s did so too. Keep the completion/step status visible; validate the target for the next action without replacing the outcome.
2. **Results misstate why the run stopped.** The result heading said “one-hour end” after a single step at 1 s, Run Until 10 s, Pause at 1170 s, and Cancel at 3474 s. Show the actual stop reason and distinguish an interim snapshot from a final result.
3. **A single report has no visible plot mark.** After the first Single Step, all three plots showed axes and legends but no data point. Draw a visible sample marker for a one-report result.
4. **Disabled controls enter the keyboard focus order.** At 1256×756, Tab from the target field traversed the disabled Run Until and Pause controls; Pause had a bright focus outline despite being unavailable. Skip disabled actions or clearly communicate their disabled state to keyboard and assistive-technology users.
5. **The minimum-size layout clips existing viewport controls.** At 1000×700 in the initial Viewport tab, the enlarged simulation panel leaves the bottom row of the snap-view widget clipped below the viewport. Keep all six controls visible or provide an accessible alternative at the declared minimum size.

## Observed tasks

- Pointer Single Step from the initial state produced 1.000 s and one report. Run Until 10 s extended that same run to ten reports. Cancel at the stopped target retained its plots and values and discarded the resumable session.
- Run 1 hour followed immediately by Pause stopped at 1170 s with a 3600 s resume target. Resume followed immediately by Cancel stopped at 3474 s; the snapshot and 3474 reports remained visible, and Resume became unavailable. This covers an active-worker cancellation on this run, not every completion race.
- A fresh one-hour run produced 3600 reports. Extending it to 100000 s stopped at battery SOC cutoff, displayed 34344.323 s and 5.00% SOC, retained 34345 reports, and disabled Run Until, Resume, and Single Step.
- At the larger size, Tab focus was visible and Enter activated Single Step, extending the one-hour result to 3601 s / 3601 reports. Pointer interactions worked for the exercised controls. The result and status findings above apply at both sizes.
- Inspect result retention and status across additional timing races and with assistive technology after the findings are fixed. Wayland and high-DPI behavior remain untested.
