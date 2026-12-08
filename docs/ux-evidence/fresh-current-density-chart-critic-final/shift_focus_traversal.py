import json, sys
import critic_driver as d
from gi.repository import Atspi
size=sys.argv[1]
expected=[
 'Hide exact data details for Wire current density chart',
 'Show exact data details for Wire temp chart',
 'Show exact data details for Terminal/load chart',
 'Show exact data details for Current chart',
 'Wire current density chart',
 'Wire temp chart',
]
d.atspi_click('Show exact sample values')
steps=[]
for index,target in enumerate(expected,1):
 d.key('Tab','SHIFT')
 focused=[d.row(n) for n in d.nodes() if n.get_state_set().contains(Atspi.StateType.FOCUSED)]
 observed=focused[0] if focused else None
 label=f'shift-tab-{index}-{size}'
 d.snapshot(label); d.capture(label)
 step={'step':index,'expected':target,'focused':observed}
 steps.append(step); print(json.dumps(step,ensure_ascii=False))
(d.OUT/f'shift-focus-traversal-{size}.json').write_text(json.dumps({'size':size,'start':'Show exact sample values','steps':steps},indent=2,ensure_ascii=False)+'\n')
