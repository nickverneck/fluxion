# Energy display units — implementation evidence

Backlog item 33 adds a Results-only, view-state selector for cumulative energy
values. It defaults to joules and offers joules (J), watt-hours (Wh), and
kilowatt-hours (kWh). The implementation is in
`prototypes/workbench-ui/src/main.rs`.

## Scope and numerical behavior

- The selector changes only rendered values in the final residual dashboard
  tile and the final energy ledger. Each ledger row is converted, including the
  aggregate outbound/return wire stored-heat and wire-to-ambient terms.
- Conversion factors are exact constants: 1 Wh = 3,600 J and 1 kWh =
  3,600,000 J. Signed values are preserved. Non-J accessible values include
  the selected unit and the original exact joule value.
- The selected unit is Workbench view state and starts at J. It is not added to
  the project model, result snapshot, simulation state, ledger, or CSV format.
- The unavailable dashboard residual remains an em dash with the selected unit;
  an absent result is not rendered as measured zero energy.
- Absolute tolerance, residual, residual scale, allowed bound, and assessment
  remain in J. The tolerance panel names J visibly and explains that selection
  of a display unit does not change its inputs or assessment. Solver tolerance
  arithmetic and acceptance behavior are unchanged.
- The selector is an accessible RadioGroup with J/Wh/kWh RadioButtons. One
  selected option is the single sequential Tab stop; Left/Right updates
  selection and wraps. The selected option name announces the full unit name
  and symbol.

## Automated verification

Pure tests check exact conversion factors and positive, negative, and zero
values; display formatting; exact joule equivalents for every ledger term and
the residual; J/Wh/kWh names; one Tab stop; and bidirectional arrow wrapping.
The TestPlatform test clicks Wh, checks focus and view state, verifies the
completed run, result plot identity, ledger, tolerance inputs and assessment
stay unchanged, and exercises Right to kWh and wrap back to J. At both
1000×700 and 1256×756 it checks that all three painted options fit inside the
selector and window without overlap, then scrolls to the joule tolerance panel
and checks that it remains inside the window.

GPUI's TestPlatform does not activate AccessKit. `Window::debug_a11y_tree_json`
therefore returns `None` in this fixture, as it does for existing accessibility
tests that use the same adapter. Tree assertions are conditional when a tree is
available. Pure accessibility-name tests and TestPlatform state/focus tests
run here. A fresh native Wayland review subsequently confirmed the visible
selection and actual AT-SPI radio names and states at both target sizes. Orca
speech and physical input were not tested.

The implementation does not claim that changing display units changes stored
or simulated energy. Project persistence, CSV output, and solver tolerance
semantics remain joule-based.
