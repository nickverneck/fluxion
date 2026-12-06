# Fresh source review: polarization event-search plateau fix

**Result:** No blocking source or state-atomicity issue found in the post-fix
cutoff search.

## Review

- The local-valley trigger now requires strict descent from the left sample
  while allowing equality with the right sample. A constant `f64` voltage
  trace therefore cannot invoke golden-section refinement at every point; a
  flat-bottomed sampled valley is refined once at its leading edge.
- The 3600 s regression exercises the former budget-exhaustion case with about
  57,600 intervals, a terminal voltage plateau above cutoff, and no event. It
  checks full elapsed time and energy residual. This is under the configured
  65,536 candidate-evaluation cap and does not alter the documented sample-gap
  guarantee.
- The interior-crossing regression remains compatible with this trigger: a
  strict sampled descent followed by a rise is still refined, while an
  adjacent sampled above-to-below crossing is localized directly. Candidate
  solves continue to start from the original step state.
- The event-budget error still occurs before replacing caller state. The
  enabled path forms and assigns a new state only after event candidates,
  integrals, and the energy ledger succeed. Branch-disabled dispatch remains
  on the pre-existing `step_without_polarization` path.

I inspected the changed source, regression, and event-fix notes. I did not edit
production code/tests or rerun the test suite. The event-fix report's workspace
count predates this added regression; refresh its final validation count after
the parent runs workspace validation on the current snapshot.
