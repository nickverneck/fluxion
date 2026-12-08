import json, subprocess, sys, time
import gi
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi
Atspi.init()
count = int(sys.argv[1])
def client():
    rows = json.loads(subprocess.check_output(['hyprctl', 'clients', '-j'], text=True))
    return next(row for row in rows if row.get('class') == 'com.electrocad.workbench')
def app():
    pid = client()['pid']
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        root = desktop.get_child_at_index(i)
        if root and root.get_process_id() == pid:
            return root
    raise RuntimeError('Workbench not found in AT-SPI')
def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from walk(child)
def previous():
    return next(node for node in walk(app()) if (node.get_name() or '') == 'Previous retained simulation sample')
start = next((node.get_name() or '' for node in walk(app()) if (node.get_name() or '').startswith('Sample ')), '')
completed = 0
for i in range(count):
    node = previous()
    action = node.get_action_iface()
    if not action.do_action(0):
        break
    completed += 1
    if i % 100 == 0:
        time.sleep(0.01)
time.sleep(0.5)
end = next((node.get_name() or '' for node in walk(app()) if (node.get_name() or '').startswith('Sample ')), '')
print(json.dumps({'start': start, 'requested_previous_actions': count, 'completed': completed, 'end': end, 'client': client()}))
