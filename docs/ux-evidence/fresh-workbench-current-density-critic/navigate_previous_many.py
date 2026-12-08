import datetime, json, subprocess, sys, time
import gi
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi
Atspi.init()
count = int(sys.argv[1])
def client():
    rows = json.loads(subprocess.check_output(['hyprctl', 'clients', '-j'], text=True))
    return next(row for row in rows if row.get('class') == 'com.electrocad.workbench')
def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from walk(child)
def tree():
    c = client()
    desktop = Atspi.get_desktop(0)
    root = next(desktop.get_child_at_index(i) for i in range(desktop.get_child_count()) if desktop.get_child_at_index(i).get_process_id() == c['pid'])
    return list(walk(root))
nodes = tree()
sample = next((n.get_name() or '' for n in nodes if (n.get_name() or '').startswith('Sample ')), '')
button = next(n for n in nodes if (n.get_name() or '') == 'Previous retained simulation sample')
action = button.get_action_iface()
started = time.monotonic()
completed = 0
for i in range(count):
    if not action.do_action(0):
        break
    completed += 1
    if i % 100 == 99:
        time.sleep(0.01)
time.sleep(0.5)
nodes = tree()
end = next((n.get_name() or '' for n in nodes if (n.get_name() or '').startswith('Sample ')), '')
data = {'at': datetime.datetime.now().astimezone().isoformat(timespec='milliseconds'), 'event': 'rapid-previous-actions', 'start': sample, 'requested': count, 'completed': completed, 'end': end, 'elapsed_s': time.monotonic() - started, 'client': client()}
with open('docs/ux-evidence/fresh-workbench-current-density-critic/input-log.jsonl', 'a', encoding='utf8') as f:
    f.write(json.dumps(data, ensure_ascii=False) + '\n')
print(json.dumps(data, ensure_ascii=False))
