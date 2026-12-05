# Project file dialogs

The workbench exposes Save, Save As, and Open in the Project panel; Save As
and Open are also available in the command palette. All picker actions use
the prompt APIs already included in the pinned `bite-gpui` 1.25.203 package;
no dialog dependency was added. The project path remains editable: pressing
Enter in that field opens a typed path, and Save writes to the current typed
path.

## Behavior and state safety

- Open asks GPUI for one file. A chosen path is placed in the editable path
  field, then the existing dirty-design and route-point-draft confirmation
  runs. Replace goes through strict project parsing and validation before the
  active model is changed. Failed loads preserve the current design and
  results.
- Canceling Open keeps the previous path, design, and results. A portal failure
  is shown in the Project status area, and the typed path flow remains
  available.
- Save As starts in the current path's existing parent directory when
  possible, otherwise the application's current directory. The current file
  name is suggested. On selection, the latest valid design is written through
  the existing sibling-temporary-file-and-rename save path. The editable path,
  saved path, and design baseline update only after the write succeeds. A
  successful Save As therefore makes the current design clean; canceling it
  preserves the prior path and any dirty state.
- Save As has a visible Project-panel action with the accessible name “Save
  project as”; its visible label is “Save As” at compact and wide sizes. Save
  and Save As share the first action row, with Open on its own full-width row
  below so each label has room. The Command palette entry remains available.
  Project-panel keyboard order is Name, Path, Save, Save As, Open, then Path
  toggle and any replacement-confirmation actions.
- Native paths that cannot be represented by the editable UTF-8 path field are
  rejected with an error rather than silently converted to a different path.

## Pinned API limits

`PathPromptOptions` in GPUI 1.25.203 supports file/directory selection,
multiple-selection, and an accept-label prompt. It has no Open file filters and
no initial Open directory. Consequently, the Open dialog can select any file;
the project loader reports a clear format/validation error for unsupported
files. Save prompts accept an initial directory and suggested filename.

A focused inspection of the pinned platform crates confirmed that a project
filter cannot be enabled from the workbench call site. The same options type
is consumed by the Linux portal request, macOS `NSOpenPanel`, and Windows
`IFileOpenDialog` implementations. Linux's transitive `ashpd` client exposes
portal filters, but GPUI does not pass filter metadata through. A maintained
cross-platform enhancement to GPUI would therefore extend its options type
and each platform adapter, then validate chooser behavior on all supported
systems. A local fork for this single filter would add that maintenance
burden; keep the typed-path fallback and strict project parsing until
upstream support or a broader file-picker evaluation makes the extension
worthwhile. The inspected
sources were the pinned 1.25.203 packages in the local Cargo registry; no GPUI
source or platform adapter was modified.

## Open-file filter evaluation (2026-12-05)

The focused extension paths were compared against the pinned 1.25.203
adapters. On Linux, ashpd 0.13.13 can add a `*.json` `FileFilter`, and it is
already present transitively. A direct ashpd request from the workbench would
not have GPUI's parent-window identifier, though: GPUI obtains it from its
private display connection when issuing the portal request. Setting the portal
request to modal without a parent is best-effort and can produce a detached
chooser. Falling back to GPUI after an ashpd error would show an unfiltered
dialog and usually repeat the same portal failure. This Linux-only route is
not selected.

A consistent filter would extend `PathPromptOptions` with a filter contract
and thread it through the Linux, macOS, Windows, and test-platform adapters.
The native mappings are ashpd `FileFilter`, `NSOpenPanel` allowed file/content
types, and Windows `IFileOpenDialog::SetFileTypes`. An extension-only contract
maps most consistently. Adding a public field also affects external struct
literals; this pinned release would require a reproducible local GPUI patch or
fork and continued cross-platform adapter maintenance. No application or
workspace dependency change is justified for this one chooser hint.

**Decision:** defer the native `.json` filter until the pinned GPUI API gains a
parent-aware cross-platform filter option or a broader file-picker replacement
is chosen. Keep Open's typed-path flow and strict parser. A dialog filter would
improve file discovery, but it would not replace project-format validation.
The P2 backlog separates this completed feasibility decision from the still
open user-facing filter feature. This section records source inspection only;
it does not claim native filter presentation was tested.

On Linux, the pinned GPUI implementation sends Open and Save requests through
the XDG Desktop Portal FileChooser interface using `ashpd`, which is already a
transitive dependency. A running `xdg-desktop-portal` service and a desktop
backend that implements FileChooser must be available in the user's session.
Portal activation, backend availability, response delivery, and chooser UI are
outside ElectroCAD's control. If the interface is missing or fails, GPUI
returns an error that the workbench displays. The typed path field is the
fallback. The GPUI test platform simulates chosen paths and cancellation, but
does not verify a real portal service.

The implementation is covered by GPUI test-support cases for Open selection,
Open cancellation, Save As selection, Save As cancellation, failed Save As,
dirty confirmation, and saved-baseline updates. A fresh native Hyprland
Wayland review confirmed GTK portal Open cancel and selection, dirty-state Keep,
successful V3 Open, Save As cancel and save, accessible status, focus return,
and Save chooser directory/name defaults. The original observations and
captures are preserved in the [live critic report](ux-evidence/native-project-file-dialogs-wayland-2026-12-03/critic-report.md).
The first critic found that Save As was hard to discover while it lived only
in the palette. A visible Project-panel action was added; a fresh live check
found text overlap in the original three-button row, so the controls now use
two rows (Save/Save As, then full-width Open). A second fresh Wayland review
confirmed no overlap at 1000×700 or 1256×756, the expected focus sequence,
and native chooser activation/cancellation from the Save As button. See the
[original portal review](ux-evidence/native-project-file-dialogs-wayland-2026-12-03/critic-report.md),
[first visible-action review](ux-evidence/native-project-file-dialogs-wayland-2026-12-03/visible-save-as-followup/critic-report.md),
and [final two-size layout review](ux-evidence/native-project-file-dialogs-wayland-2026-12-03/save-as-layout-retest/critic-report.md).
Open displayed unrelated file types because the pinned API has no JSON filter.
X11, Orca speech, overwrite confirmation, and a missing-portal failure remain
unverified; see the open follow-ups in [backlog](backlog.md).

## References

- [Pinned GPUI `App` prompt APIs](https://github.com/bite-gpui/bite-gpui/blob/ac14881fe55e95c7aa3d581a3a7493b4184a76d7/crates/gpui/src/app.rs)
- [Pinned GPUI `PathPromptOptions`](https://github.com/bite-gpui/bite-gpui/blob/ac14881fe55e95c7aa3d581a3a7493b4184a76d7/crates/gp-platform/src/prompt.rs)
- [XDG Desktop Portal FileChooser interface](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.FileChooser.html)
