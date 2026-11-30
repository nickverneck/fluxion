# Round 40 dirty-state label UX retest

Date: 2026-11-30

## Setup

Retested the fresh workbench prototype as a native Wayland client on Hyprland 0.57.2 at scale 1. The isolated client ran on workspace 3 and was resized to exactly 1000×700 and 1256×756 logical pixels. I used only `/tmp/electrocad-round40-project.json` for project persistence. Workspaces 1 and 2 were preserved. No simulation action was triggered.

## Observed transitions

- **Fresh launch, 1000×700:** Header showed `NEW PROJECT`; project panel showed `New`. The built-in 48 V discharge design was present, with idle simulation metrics. [Evidence](ux-evidence/workbench-round40/01-new-project-1000x700.png)
- **Design edit, 1000×700:** Selected Outbound and changed its material from Copper to Aluminum. Header changed to `UNSAVED CHANGES`; panel changed to `Unsaved`, with save guidance. [Evidence](ux-evidence/workbench-round40/02-unsaved-after-edit-1000x700.png)
- **Resize while unsaved, 1256×756:** Both unsaved labels remained visible. The design hierarchy, properties, and simulation controls remained usable in the resized layout. [Evidence](ux-evidence/workbench-round40/03-unsaved-after-resize-1256x756.png)
- **Save, 1256×756:** Expanded the path field, set `/tmp/electrocad-round40-project.json`, and saved. Header showed `SAVED PROJECT`; panel showed `Saved` and the saved path. [Evidence](ux-evidence/workbench-round40/04-saved-after-save-1256x756.png)
- **Edit after Save, 1256×756:** Changed Outbound from Aluminum to Copper. Header returned to `UNSAVED CHANGES`; panel returned to `Unsaved`. [Evidence](ux-evidence/workbench-round40/05-unsaved-after-save-edit-1256x756.png)
- **Open confirmation and replacement, 1256×756:** Open on the saved path prompted, “Unsaved design changes will be replaced. Continue?” I selected `Replace`. [Confirmation evidence](ux-evidence/workbench-round40/06-open-replacement-confirmation-1256x756.png)
- **Reopened, 1256×756:** The Aluminum design from the file was restored; header showed `SAVED PROJECT`, panel showed `Saved`, and the status reported the file opened. [Evidence](ux-evidence/workbench-round40/07-reopened-saved-1256x756.png)
- **Reopened, 1000×700:** Resizing the reopened project back to 1000×700 retained `SAVED PROJECT` and `Saved`. [Evidence](ux-evidence/workbench-round40/08-reopened-saved-1000x700.png)

## Result and limits

The New → Unsaved → Saved → Unsaved → Open/Replace → Saved status transitions were visible and consistent. The initial New state and first edit were captured at 1000×700; the successful Save, post-save edit, and replacement confirmation were exercised at 1256×756. The saved state was verified at both sizes. No simulation was run, and this was a UI-state check rather than physics validation.

The temporary project file and temporary screenshots were removed after retaining the evidence images in the repository.
