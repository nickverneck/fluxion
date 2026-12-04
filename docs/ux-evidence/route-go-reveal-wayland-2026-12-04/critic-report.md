# P2 #24 native Wayland review

## Setup

Built the current `electrocad-workbench-prototype` and ran it on native Wayland (`xwayland=false`) in workspace 3. The 70-point outbound fixture completed a 3 s run at both 1000×700 and 1256×756. Workspaces 1–2 and their Chrome windows were left unchanged.

## Edit route action

After measuring saved P1→P2, the result auto-revealed while the pinned **Edit route** action remained visible. At both sizes:

- AT-SPI Click on **Edit route** focused the existing point-number field and scrolled it and Go into view.
- Tab from the Measure button focused **Edit route**; Return focused the point-number field.
- The saved route stayed at x=0 m, and Run #1 remained complete at 3 s (sample 3/3 at 1256×756).

The focused point-number field bounds were y=384–413 at 1000×700 and y=346–377 at 1256×756. Screenshots and logs: `04-edit-route-click-1000.*`, `05-keyboard-edit-route-1000.log`, `16-edit-route-click-1256.*`, and `17-keyboard-edit-route-1256.log`.

## Route navigation and draft

Go selected P2 and then P1. At 1256×756, the pre-existing unapplied X draft first raised the expected **Discard route-coordinate draft and continue** confirmation; confirming discarded only the draft and navigated to P2. Returning to P1 and entering `0.1` left saved P1 at x=0 m and retained the completed 3 s run.

At 1000×700, X ended focused at y=433–464. At 1256×756, the first capture immediately after typing showed X below the Properties viewport at y=570–601. After a further 1 s settle, the production callback moved it into view at y=485–516. Screenshots/logs: `11-draft-01-1000.*`, `23-draft-1256.*`, and `24-draft-after-settle-1256.*`.

## Follow-up finding

At 1256×756, the draft-status message became obscured by the taller pinned route context after the new button was added. The settled AT-SPI bounds for the status were y=238–324, overlapping the pinned context; the screenshot shows only a narrow amber edge, not readable feedback. X is visible after the callback settles, but the feedback text is not. Review the pinned-context height or status placement before treating P2 #24 as complete.

AT-SPI emitted cache-signature warnings during these runs but returned the element names, text, states, and bounds recorded above. No source or project files were changed during this review.
