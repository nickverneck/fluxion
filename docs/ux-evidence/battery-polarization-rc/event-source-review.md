# Polarization voltage cutoff event source review

**Result:** No blocking source, state-atomicity, project-schema, or ledger issue
found in the P2 #21/#22 changes. This was an independent source inspection; I
did not rerun the test suites.

## Review

- The enabled branch dispatch is isolated in `step_with_polarization`; the
  legacy disabled-branch solver and cutoff path remain in place. The new
  event-search resolution is derived from the minimum material-valid-range
  loop resistance for the RC pole, maximum current and wire resistance for a
  one-kelvin heating scale, and finite cooling time constants. Candidate times
  are sampled in ascending order from the original wire temperatures and
  polarization voltage.
- The scan checks adjacent above-to-below samples and refines sampled local
  minima before returning. Root localization re-solves each duration from the
  original step state, maintains an above/below bracket, and returns the
  below-cutoff candidate. Voltage and SOC candidates are compared before a
  single final state is formed. A budget or solve error returns before the
  caller's state is replaced; the initial-at-cutoff case only marks the state
  stopped at its existing time.
- The explicit 65,536-evaluation bound accounts for initial and requested-end
  solves. A scan that cannot satisfy its maximum-gap requirement fails early;
  minimum or root refinement also fails explicitly if it exhausts the bound.
  There is no hidden endpoint-monotonicity assumption in the enabled path.
- The event-search guarantee is appropriately bounded: every below-cutoff
  interval strictly wider than the configured maximum sample gap contains a
  sample. The implementation and docs disclose that sub-gap excursions,
  tangencies, and multiple extrema within one gap are not certified as the
  globally earliest event. This is a documented numerical limit, not a claim
  of exhaustive event detection.
- Event truncation uses the selected candidate's exact branch charge,
  current-squared and polarization-voltage-squared integrals, capacitor energy
  change, and wire thermal result. The report endpoint corresponds to the
  localized solve; interval ledger terms use that solve's integral moments.
  The independent regression also checks the stated above/below/recovered
  fixture, localized time, state, temperature validity, no-crossing control,
  and event energy terms.
- Project V6 requires the nullable polarization field, uses model revision 2,
  and keeps strict DTOs. V1–V5 continue through their version-specific DTOs
  with revision 1 and construct `polarization: None`; V6 conversion validates
  branch quantities through the SI quantity constructors and the simulation
  model. CLI output and CSV include the active model assumptions and the
  endpoint-observable/interval-integral convention.

## Documentation note

The earlier [branch source review](source-review.md) now marks its cutoff
concern resolved and links the event-fix and plateau reviews. The
[event-fix report](cutoff-event-fix.md) and [numerical methods section](../../numerical-methods.md)
document the implemented scan and its limits.
