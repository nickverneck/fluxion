# Battery polarization sample-voltage source review

**Result:** No blocking source or state-invariance issue found in P2 #23.

## Review

- The Battery summary shows `Vp(0) = 0 V` only when the configured branch is
  active. Its existing nonfocusable accessible description also states the
  initial condition, active or disabled state, Rp/Cp units when active, and
  discharge-only/flat nominal OCV model limits.
- `result_sample_polarization_voltage` reads `battery_polarization_voltage`
  from the selected retained `StepReport`. It identifies active values as
  endpoint instantaneous values in volts; active status requires both
  polarization resistance and capacitance metadata. A disabled branch is
  labeled `disabled (no branch)` rather than presenting its stored zero as an
  enabled state. Incomplete metadata yields an explicit unavailable message.
- `result_sample_copy` uses that same selected report and exact report time for
  compact and full-precision copy. The exact accessible summary includes the
  sample position/time, full-precision endpoint `Vp`, and says interval energy
  totals are separate. The visible selected-sample inspector exposes a named
  paragraph for Vp; its group and details-control descriptions also distinguish
  endpoint Vp from interval-integrated energy.
- The pinned-navigation integration test builds three successive reports by
  stepping the real active `SimulationModel`. It checks the selected endpoint
  value/time changes on Next and boundary navigation while preserving model
  config, dirty state, run identity, cumulative time, and energy ledger, at
  1000×700 and 1256×756. Unit coverage checks active exact/compact values and
  disabled metadata copy.
- No simulation, project, or energy-ledger calculation is added or changed by
  this presentation path. Values come from `StepReport`; the existing ledger
  remains cumulative at the run endpoint as sample navigation changes.

I inspected source, tests, and the implementation validation report; I did
not modify production code or rerun the suites.
