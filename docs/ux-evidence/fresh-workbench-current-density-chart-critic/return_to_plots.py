import json, time
import critic_driver as d
from gi.repository import Atspi
rows=[]
for step in range(30):
    items=d.nodes()
    position=next((d.name(n) for n in items if d.name(n).startswith('Results scroll position: ')), 'unknown')
    upward=next((n for n in items if d.name(n)=='Scroll Results upward'),None)
    if position.endswith('top') or upward is None or not upward.get_state_set().contains(Atspi.StateType.ENABLED):
        break
    d.atspi_click('Scroll Results upward')
    time.sleep(.1)
    items=d.nodes()
    after=next((d.name(n) for n in items if d.name(n).startswith('Results scroll position: ')), 'unknown')
    rows.append({'step':step+1,'before':position,'after':after})
    if after.endswith('top'):
        break
print(json.dumps(rows,indent=2))
(d.OUT/'return-to-plots.json').write_text(json.dumps(rows,indent=2)+'\n')
