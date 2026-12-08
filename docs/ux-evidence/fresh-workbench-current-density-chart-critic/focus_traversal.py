import json, sys, time
import critic_driver as d
from gi.repository import Atspi
size=sys.argv[1]
expected=['Next retained simulation sample','Current chart','Terminal/load chart','Wire temp chart','Wire current density chart','Show exact data details for Current chart','Show exact data details for Terminal/load chart','Show exact data details for Wire temp chart','Show exact data details for Wire current density chart','Show exact sample values']
d.atspi_click('Previous retained simulation sample')
d.snapshot('previous-focus-start-'+size)
d.capture('previous-focus-start-'+size)
steps=[]
for index in range(1,12):
    d.key('Tab')
    time.sleep(.15)
    nodes=d.nodes()
    focused=[d.row(n) for n in nodes if n.get_state_set().contains(Atspi.StateType.FOCUSED)]
    label='tab-'+str(index)+'-'+size
    d.snapshot(label)
    d.capture(label)
    observed=focused[0] if focused else None
    target=expected[index-1] if index-1<len(expected) else 'first property control'
    steps.append({'tab':index,'expected':target,'focused':observed})
    print(json.dumps(steps[-1],ensure_ascii=False))
path=d.OUT/f'focus-traversal-{size}.json'
path.write_text(json.dumps({'size':size,'start':'Previous retained simulation sample','steps':steps},indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
