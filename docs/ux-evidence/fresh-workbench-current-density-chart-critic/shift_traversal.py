import json, sys, time
import critic_driver as d
from gi.repository import Atspi
size=sys.argv[1]
steps=[]
for index in range(1,12):
    d.key('Tab','SHIFT')
    time.sleep(.15)
    nodes=d.nodes()
    focused=[d.row(n) for n in nodes if n.get_state_set().contains(Atspi.StateType.FOCUSED)]
    label='shift-tab-'+str(index)+'-'+size
    d.snapshot(label)
    d.capture(label)
    observed=focused[0] if focused else None
    steps.append({'shift_tab':index,'focused':observed})
    print(json.dumps(steps[-1],ensure_ascii=False))
(d.OUT/f'shift-focus-traversal-{size}.json').write_text(json.dumps({'size':size,'steps':steps},indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
