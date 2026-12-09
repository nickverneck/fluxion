# Save As cancellation status — native Wayland retest

**Date:** 2026-12-09 (America/New_York)<br>
**Revision:** `0355fc052f470dceb02b6dc0c413436e64afc65b` (reviewed changes uncommitted during the run)<br>
**Source SHA-256:** `4198926537732239f15ad99f2412e3e8410040cf67c8f51b72396cdbcbff7419`<br>
**Workbench binary SHA-256:** `ab776322a4f78db1ade4615c4ea8d98ba252c9a8ab8d42aeef067369259c76b8`<br>
**Environment:** Hyprland 0.57.2, native Wayland (`xwayland=false`), HDMI-A-1 at 3840×2160, scale 1.<br>
**Result:** Open → Cancel → Save As → Cancel shows the latest Save As feedback at both target sizes while preserving a dirty saved project and completed results.

## Method

Built and launched the current workbench with `CARGO_INCREMENTAL=0 ./prototypes/workbench-ui/run.sh`. A one-hour run completed at 3600 s and retained 3600 reports. I saved that initial design to the task-specific temporary file `/tmp/electrocad-cancel-validation-20261209/baseline.json`, then changed the project name in the UI so the saved baseline became dirty. The UI showed **UNSAVED CHANGES** before and after the picker cancellations.

At both 1000×700 and 1256×756, I activated Open through AT-SPI, canceled the native `xdg-desktop-portal-gtk` file picker with a compositor-injected Escape key, activated Save As through AT-SPI, and canceled its native picker the same way. The Workbench and both portal dialogs were native Wayland clients. No physical mouse or keyboard was used. The portal dialog exposes no named Cancel node in this AT-SPI bridge; Escape was sent to the portal client.

The temporary saved baseline was created only to exercise a dirty project with a real saved path. Its SHA-256 stayed `032c6ab8090de4c80e73624a97b7596074688539782b71c77697e2c45f583a38` before the cancellation checks, after the 1000×700 pass, and after the 1256×756 pass. The directory contained only that baseline file and was removed after the checks. No project was saved to the repository or user's project path.

Evidence curation replaced Markdown metadata hard-break trailing spaces with `<br>` and trimmed only trailing spaces in wrapped capability-list lines of `environment-before.txt`. The substantive recorded values are unchanged, and the evidence manifest below reflects the curated files.

## Results

- At **1000×700**, Open cancellation produced `Open canceled · current design preserved`. The following Save As cancellation replaced it with the exact AT-SPI status `Save As canceled · current project unchanged`.
- At **1256×756**, the same sequence produced the same Open and Save As statuses. The later Save As message was the only project-cancellation status in the accessibility tree.
- The project title remained `ElectroCAD - savedbaselinedirty`; the hierarchy remained Battery, Outbound wire, Return wire, and Load. The project stayed dirty after both cancellations.
- Results remained at 3600 s / 3600 reports with the same selected sample, four chart descriptions, completion status, and all eight energy-ledger values. Exact before/Open-cancel/Save-As-cancel comparisons are in [state-comparison.json](state-comparison.json).
- The visible one-line project status is ellipsized in the narrow project panel (`Save As canceled · curr…` at 1000×700); it clearly identifies the new cancellation, and AT-SPI exposes the full message. See [compact screenshot](save-as-cancel-dirty-1000x700.png), [wide screenshot](save-as-cancel-dirty-1256x756.png), and [path-visible wide screenshot](path-revealed-after-cancel-1256x756.png).
- Native picker screenshots and client metadata are in [the compact Open picker](open-picker-fullscreen.png), [compact Save As picker](save-as-picker-1000x700-fullscreen.png), [wide Open picker](open-picker-1256x756-fullscreen.png), and [wide Save As picker](save-as-picker-1256x756-fullscreen.png). AT-SPI snapshots preserve the status nodes at each size.

These are interface/state-preservation observations, not an independent validation of the simulated physics. Orca is not installed; spoken output was not tested. Scale 1.25, physical input, and other portal backends were not tested.

## Restoration

The test Workbench and portal windows were closed. The task-specific temporary baseline directory was removed after the unchanged file hash and contents were verified. Active workspace 4, the 3840×2160 scale-1 monitor, and the original cursor position `(3839, 1080)` were restored. Toolkit accessibility, screen-reader, and AT-SPI enabled values match their initial `false` state. The `xdg-desktop-portal-gtk` service remains running with no open dialog. See [restoration check](restoration-check.json).

Evidence files and hashes are listed in [SHA256SUMS](SHA256SUMS).
