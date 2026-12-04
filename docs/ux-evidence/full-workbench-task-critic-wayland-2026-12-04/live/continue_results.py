import time
import task_driver as d
from task_driver import Atspi

d.save_relevant('results-start-1000x700')
# move to the middle retained report and expose exact sample values
prev=next(r['name'] for r in d.relevant() if r['name'].startswith('Previous retained simulation sample') and r['enabled'])
d.click_action(prev); time.sleep(.25); d.save_relevant('sample-previous-1000x700'); d.snap('sample-previous-full-1000x700'); d.screenshot('sample-previous-1000x700',1000,700)
try:
    exact=next(r['name'] for r in d.relevant() if r['name'].startswith('Show exact sample values'))
    d.click_action(exact); time.sleep(.25); d.save_relevant('sample-previous-exact-1000x700'); d.snap('sample-previous-exact-full-1000x700'); d.screenshot('sample-previous-exact-1000x700',1000,700)
except StopIteration: d.log('sample-exact-disclosure-missing')
# Return to the latest report; run-level ledger should remain at t=3 s.
next_name=next(r['name'] for r in d.relevant() if r['name'].startswith('Next retained simulation sample') and r['enabled'])
d.click_action(next_name); time.sleep(.25); d.save_relevant('sample-next-1000x700'); d.snap('sample-next-full-1000x700')
# Keyboard focus traversal, recording the target and visible outline for the first chart.
results=d.exact('Show Results view'); results.grab_focus(); time.sleep(.15); d.send_key('TAB'); time.sleep(.2); d.save_relevant('results-first-tab-focus-1000x700'); d.screenshot('results-first-tab-focus-1000x700',1000,700)
# End is explicitly documented on the Results view as moving to the energy ledger.
results=d.exact('Show Results view'); results.grab_focus(); time.sleep(.15); d.send_key('END'); time.sleep(.3); d.save_relevant('results-ledger-1000x700'); d.snap('results-ledger-full-1000x700'); d.screenshot('results-ledger-1000x700',1000,700)
# Restore the plot header, resize, and check the same retained result at the larger size.
results=d.exact('Show Results view'); results.grab_focus(); d.send_key('HOME'); time.sleep(.3); d.resize(1256,756)
d.save_relevant('results-header-1256x756'); d.snap('results-header-full-1256x756'); d.screenshot('results-header-1256x756',1256,756)
# Scroll to the ledger at 1256x756 and capture its readable rows.
results=d.exact('Show Results view'); results.grab_focus(); d.send_key('END'); time.sleep(.3)
d.save_relevant('results-ledger-1256x756'); d.snap('results-ledger-full-1256x756'); d.screenshot('results-ledger-1256x756',1256,756)
# Return to the design viewport and verify the same selected model entity and unsaved value.
d.click_action('Show Viewport view'); time.sleep(.3); d.save_relevant('returned-viewport-1256x756'); d.snap('returned-viewport-full-1256x756'); d.screenshot('returned-viewport-1256x756',1256,756)
d.log('final-state',window=d.win(),rows=d.relevant())
