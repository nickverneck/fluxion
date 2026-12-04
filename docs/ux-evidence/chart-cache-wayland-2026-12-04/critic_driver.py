#!/usr/bin/python3
import json
import os
import subprocess
import threading
import time
from pathlib import Path

import gi

gi.require_version('Atspi', '2.0')
from gi.repository import Atspi, GLib

ROOT = Path('/home/nick/dev/fluxion/docs/ux-evidence/chart-cache-wayland-2026-12-04')
WINDOW = os.environ.get('EC_TEST_WINDOW', 'address:0x55a37f549440')
APP_NAME = 'electrocad-workbench-prototype'
EVENTS = []
EVENT_LOCK = threading.Lock()


def mono():
    return time.monotonic_ns()


def log(data):
    print(json.dumps(data, ensure_ascii=False), flush=True)


def walk(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield from walk(child)


def app_node():
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        candidate = desktop.get_child_at_index(index)
        if candidate and candidate.get_name() == APP_NAME:
            return candidate
    raise RuntimeError('AT-SPI application not found')


def nodes():
    return list(walk(app_node()))


def find_exact(name):
    for node in nodes():
        if node.get_name() == name:
            return node
    raise RuntimeError(f'AT-SPI exact name not found: {name!r}')


def find_prefix(prefix):
    for node in nodes():
        name = node.get_name() or ''
        if name.startswith(prefix):
            return node
    raise RuntimeError(f'AT-SPI prefix not found: {prefix!r}')


def focused_nodes(candidates=None):
    if candidates is None:
        candidates = nodes()
    focus = []
    for node in candidates:
        if node.get_state_set().contains(Atspi.StateType.FOCUSED):
            focus.append({'name': node.get_name(), 'role': node.get_role_name()})
    return focus


def entry_value(node):
    try:
        return Atspi.Text.get_text(node, 0, -1)
    except Exception:
        return None


def send_key(key, mods=''):
    command = (
        'hl.dispatch(hl.dsp.send_shortcut({window="'
        + WINDOW
        + '",mods='
        + json.dumps(mods)
        + ',key='
        + json.dumps(key)
        + '}))'
    )
    started = mono()
    result = subprocess.check_output(['hyprctl', 'eval', command], text=True).strip()
    returned = mono()
    if result != 'ok':
        raise RuntimeError(f'Hyprland shortcut dispatch failed: {result}')
    return started, returned


def click(name):
    node = find_exact(name)
    action_count = node.get_n_actions()
    ok = action_count > 0 and node.do_action(0)
    log({'action': 'click', 'name': name, 'actions': action_count, 'ok': bool(ok), 'at_ns': mono()})
    if not ok:
        raise RuntimeError(f'AT-SPI click failed for {name!r}')
    return node


def set_entry(name, value):
    node = find_exact(name)
    ok = node.grab_focus()
    log({'action': 'focus-entry', 'name': name, 'ok': bool(ok), 'before': entry_value(node), 'at_ns': mono()})
    if not ok:
        raise RuntimeError(f'could not focus {name!r}')
    time.sleep(0.3)
    send_key('a', 'CTRL')
    time.sleep(0.1)
    for character in value:
        send_key(character)
        time.sleep(0.1)
    actual = entry_value(node)
    log({'action': 'entry-value', 'name': name, 'expected': value, 'actual': actual, 'at_ns': mono()})
    if actual != value:
        raise RuntimeError(f'entry mismatch for {name!r}: {actual!r} != {value!r}')


def relevant_labels():
    out = []
    for node in nodes():
        name = node.get_name() or ''
        if name.startswith((
            'Absolute simulation target time',
            'Battery capacity',
            'Apply battery capacity',
            'Load resistance',
            'Apply load resistance',
            'Run Until',
            'Pause',
            'Show Results view',
            'Current chart,',
            'Terminal/load chart,',
            'Wire temp chart,',
            'Sample ',
            'Complete ·',
            'Simulation complete',
            'Show exact data details',
            'Hide exact data details',
        )):
            row = {
                'name': name,
                'role': node.get_role_name(),
                'focused': node.get_state_set().contains(Atspi.StateType.FOCUSED),
                'enabled': node.get_state_set().contains(Atspi.StateType.ENABLED),
            }
            if node.get_role_name() == 'entry':
                row['value'] = entry_value(node)
            out.append(row)
    return out


def wait_for_completion(target, timeout_s):
    expected_sample = f'Sample {target} of {target}'
    expected_status = f'Complete · reached t = {target:.3f} s'
    started = mono()
    deadline = time.monotonic() + timeout_s
    last_logged = 0
    while time.monotonic() < deadline:
        current = relevant_labels()
        sample = next((x['name'] for x in current if x['name'].startswith(expected_sample)), None)
        status = next((x['name'] for x in current if x['name'] == expected_status), None)
        if sample and status:
            log({'action': 'simulation-complete', 'target_s': target, 'sample': sample, 'status': status, 'elapsed_ms': (mono() - started) / 1e6, 'at_ns': mono()})
            return
        now = mono()
        if now - last_logged >= 5_000_000_000:
            log({'action': 'simulation-progress', 'target_s': target, 'sample': sample, 'status': status, 'elapsed_ms': (now - started) / 1e6, 'at_ns': now})
            last_logged = now
        time.sleep(0.25)
    raise TimeoutError(f'run to {target}s did not finish; last UI rows={current!r}')


def focus_change_test(name, sequence, spacing_ms, prefix='rapid'):
    # Ensure each group starts on the named header tab, then record every focus
    # observation and state event through the interval before the next key.
    header = find_exact(name)
    focus_ok = header.grab_focus()
    settle_start = mono()
    time.sleep(0.15)
    candidates = [
        header,
        find_prefix('Current chart, Circuit current,'),
        find_prefix('Terminal/load chart, Battery terminal, Load,'),
        find_prefix('Wire temp chart,'),
    ]
    order = [node.get_name() for node in candidates]
    log({'action': 'sequence-start', 'label': prefix, 'focus_header_ok': bool(focus_ok), 'focus': focused_nodes(candidates), 'at_ns': settle_start})
    for index, (key, mods) in enumerate(sequence, 1):
        before = focused_nodes(candidates)
        current_name = before[0]['name'] if len(before) == 1 else None
        current_index = next((i for i, item in enumerate(order) if item == current_name), None)
        destination = None
        if current_index is not None:
            delta = -1 if 'SHIFT' in mods else 1
            target_index = current_index + delta
            if 0 <= target_index < len(order):
                destination = order[target_index]
        with EVENT_LOCK:
            event_start = len(EVENTS)
        started, returned = send_key(key, mods)
        deadline_ns = started + spacing_ms * 1_000_000
        changes = []
        last = None
        while mono() < deadline_ns:
            sample_started = mono()
            current_focus = focused_nodes(candidates)
            sample_ended = mono()
            if current_focus != last:
                changes.append({'start_ns': sample_started, 'end_ns': sample_ended, 'focus': current_focus})
                last = current_focus
            remaining = deadline_ns - mono()
            if remaining > 0:
                time.sleep(min(0.05, remaining / 1e9))
        at_deadline = focused_nodes(candidates)
        with EVENT_LOCK:
            observed_events = list(EVENTS[event_start:])
        this_key_events = [event for event in observed_events if started <= event['event_ns'] < deadline_ns]
        gained = next((event for event in this_key_events if event.get('detail1') == 1), None)
        expected_event = next((event for event in this_key_events if event.get('detail1') == 1 and event.get('name') == destination), None)
        screenshot_path = ROOT / f'{prefix}-{index:02d}-{key.lower()}-{mods.lower() or "forward"}.png'
        screenshot_started = mono()
        subprocess.Popen(['grim', '-g', '100,100 1256x756', str(screenshot_path)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        log({
            'action': 'key-result', 'label': prefix, 'step': index, 'key': key, 'mods': mods,
            'before': before, 'expected_focus': destination, 'dispatch_start_ns': started,
            'dispatch_return_ns': returned, 'dispatch_ms': (returned - started) / 1e6,
            'spacing_ms': spacing_ms, 'sample_changes': changes, 'focus_at_deadline': at_deadline,
            'focus_event_by_deadline': gained, 'expected_focus_event_by_deadline': expected_event,
            'event_latency_ms': (expected_event['event_ns'] - started) / 1e6 if expected_event else None,
            'matches_expected_by_deadline': bool(expected_event) and bool(at_deadline) and at_deadline[0]['name'] == destination,
            'screenshot': str(screenshot_path), 'screenshot_launch_ns': screenshot_started,
            'at_ns': mono(),
        })
        time.sleep(max(0.0, deadline_ns - mono()) / 1e9)
    time.sleep(0.2)
    final = focused_nodes(candidates)
    log({'action': 'sequence-end', 'label': prefix, 'focus': final, 'at_ns': mono()})
    return candidates


def isolated_and_rapid_tests():
    header_name = 'Show Results view'
    header = find_exact(header_name)
    if not header.get_state_set().contains(Atspi.StateType.SELECTED):
        click(header_name)
        time.sleep(1.0)
    # Wait until all 3 chart accessibles have the expected completed result
    # before measuring input responsiveness.
    ready_deadline = time.monotonic() + 30
    while time.monotonic() < ready_deadline:
        labels = relevant_labels()
        charts = [x['name'] for x in labels if x['name'].startswith(('Current chart,', 'Terminal/load chart,', 'Wire temp chart,'))]
        if len(charts) == 3 and any('700000 reports' in x for x in charts):
            break
        time.sleep(0.05)
    else:
        raise TimeoutError('completed 700k chart accessibles did not appear')
    time.sleep(0.5)
    log({'action': 'pre-focus-700k-state', 'labels': relevant_labels(), 'focus': focused_nodes(), 'at_ns': mono()})
    header = find_exact(header_name)
    if header.grab_focus():
        time.sleep(0.15)
    current = find_prefix('Current chart, Circuit current,')
    with EVENT_LOCK:
        event_start = len(EVENTS)
    started, returned = send_key('Tab')
    checkpoint_300 = started + 300_000_000
    changes = []
    last = None
    screenshot_at_300 = None
    while mono() < started + 1_000_000_000:
        sample_started = mono()
        focus = focused_nodes([header, current])
        sample_ended = mono()
        if focus != last:
            changes.append({'start_ns': sample_started, 'end_ns': sample_ended, 'focus': focus})
            last = focus
        if screenshot_at_300 is None and mono() >= checkpoint_300:
            screenshot_at_300 = ROOT / 'isolated-tab-300ms.png'
            subprocess.Popen(['grim', '-g', '100,100 1256x756', str(screenshot_at_300)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        remaining = started + 1_000_000_000 - mono()
        if remaining > 0:
            time.sleep(min(0.05, remaining / 1e9))
    focus_1s = focused_nodes([header, current])
    with EVENT_LOCK:
        key_events = list(EVENTS[event_start:])
    expected_event = next((e for e in key_events if e.get('detail1') == 1 and e.get('name') == current.get_name()), None)
    screenshot_1s = ROOT / 'isolated-tab-1s.png'
    subprocess.Popen(['grim', '-g', '100,100 1256x756', str(screenshot_1s)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    log({
        'action': 'isolated-first-tab', 'dispatch_start_ns': started, 'dispatch_return_ns': returned,
        'dispatch_ms': (returned - started) / 1e6, 'event_latency_ms': (expected_event['event_ns'] - started) / 1e6 if expected_event else None,
        'poll_changes': changes, 'focus_at_300ms': next((item['focus'] for item in changes if item['start_ns'] >= checkpoint_300), None),
        'focus_at_1s': focus_1s, 'events': key_events,
        'screenshots': [str(screenshot_at_300), str(screenshot_1s)], 'at_ns': mono(),
    })
    time.sleep(0.1)
    focus_change_test(header_name, [('Tab', ''), ('Tab', 'SHIFT'), ('Tab', '')], 300, 'cache-rapid-1')
    focus_change_test(header_name, [('Tab', ''), ('Tab', 'SHIFT'), ('Tab', '')], 300, 'cache-rapid-2')
    focus_change_test(header_name, [('Tab', ''), ('Tab', 'SHIFT'), ('Tab', '')], 300, 'cache-rapid-3')
    # Settled traversal includes the next chart and reverse navigation.
    candidates = [find_exact(header_name), find_prefix('Current chart, Circuit current,'), find_prefix('Terminal/load chart, Battery terminal, Load,')]
    header = candidates[0]
    header.grab_focus()
    time.sleep(0.15)
    settled_seq = [('Tab', ''), ('Tab', ''), ('Tab', 'SHIFT')]
    for index, (key, mods) in enumerate(settled_seq, 1):
        before = focused_nodes(candidates)
        started, returned = send_key(key, mods)
        time.sleep(1.0)
        after = focused_nodes(candidates)
        with EVENT_LOCK:
            observed = [e for e in EVENTS if started <= e['event_ns'] <= mono()]
        dest = next((e for e in observed if e.get('detail1') == 1), None)
        log({'action': 'settled-key', 'step': index, 'key': key, 'mods': mods, 'before': before, 'after': after, 'dispatch_ms': (returned-started)/1e6, 'first_focus_event_ms': (dest['event_ns']-started)/1e6 if dest else None, 'focus_event': dest, 'at_ns': mono()})
        subprocess.run(['grim', '-g', '100,100 1256x756', str(ROOT / f'settled-{index}.png')], check=True)


def run_until(target):
    set_entry('Absolute simulation target time in seconds', str(target))
    click('Run Until')
    wait_for_completion(target, timeout_s=240)


def p23_test():
    # The load role is a project-tree item. Select it, change only its design
    # value in memory, and preserve the 1000 Ah battery profile.
    click('Load: 24.00 Ω resistive')
    time.sleep(0.25)
    labels = relevant_labels()
    log({'action': 'selected-load-properties', 'labels': labels, 'at_ns': mono()})
    set_entry('Load resistance in ohms', '12')
    click('Apply load resistance')
    time.sleep(0.4)
    log({'action': 'load-applied-unsaved', 'labels': relevant_labels(), 'at_ns': mono()})
    run_until(3)
    click('Show Results view')
    time.sleep(1.0)
    capture_chart_state('p23-1256x756')
    # Expand full chart details and capture the exact, higher-precision
    # accessibility description for comparison with rounded axis labels.
    button_names = [x['name'] for x in relevant_labels() if x['name'].startswith('Show exact data details for Wire temp')]
    if button_names:
        click(button_names[0])
        time.sleep(0.2)
        log({'action': 'p23-expanded-details', 'labels': relevant_labels(), 'tree_text': matching_tree_text(), 'at_ns': mono()})
    # The second acceptance size is reached by a compositor resize of only
    # this isolated app window; project/result state remains in memory.
    command = 'hl.dispatch(hl.dsp.window.resize({window="' + WINDOW + '",x=1000,y=700,relative=false}))'
    subprocess.check_output(['hyprctl', 'eval', command], text=True)
    time.sleep(1.2)
    capture_chart_state('p23-1000x700')


def matching_tree_text():
    result=[]
    for node in nodes():
        name=node.get_name() or ''
        if 'Wire temp' in name or '25.006' in name or '25.007' in name or '25.023' in name:
            row={'name':name,'role':node.get_role_name(),'focused':node.get_state_set().contains(Atspi.StateType.FOCUSED)}
            try:
                row['text']=Atspi.Text.get_text(node,0,-1)
            except Exception:
                pass
            result.append(row)
    return result


def capture_chart_state(prefix):
    labels=relevant_labels()
    chart=next((x for x in labels if x['name'].startswith('Wire temp chart,')),None)
    summary=None
    for node in nodes():
        name=node.get_name() or ''
        if name.startswith('Y*') or name.startswith('Y axis range'):
            summary={'name':name,'role':node.get_role_name()}
    png=ROOT/(prefix+'.png')
    if prefix.endswith('1256x756'):
        geometry='100,100 1256x756'
    else:
        geometry='100,100 1000x700'
    subprocess.run(['grim','-g',geometry,str(png)],check=True)
    rows=matching_tree_text()
    log({'action':'chart-state','label':prefix,'chart_accessible_name':chart,'summary_accessible_text':summary,'related_tree_text':rows,'all_labels':labels,'screenshot':str(png),'window':hyprctl_client_state(),'at_ns':mono()})


def hyprctl_client_state():
    clients=json.loads(subprocess.check_output(['hyprctl','clients','-j'],text=True))
    client=next((c for c in clients if c['address']==WINDOW.replace('address:','')),None)
    if client is None:
        return None
    return {'address':client['address'],'workspace':client['workspace'],'size':client['size'],'at':client['at'],'floating':client['floating']}


def on_focus(event, data=None):
    try:
        record={'event_ns':mono(),'type':event.type,'name':event.source.get_name() if event.source else None,'detail1':event.detail1,'detail2':event.detail2}
    except Exception as error:
        record={'event_ns':mono(),'error':repr(error)}
    with EVENT_LOCK:
        EVENTS.append(record)


def main():
    # Re-enable AT-SPI only for this connected, continuous test session.
    subprocess.run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<true>'],check=True,stdout=subprocess.DEVNULL)
    Atspi.init()
    time.sleep(0.4)
    listener=Atspi.EventListener.new(on_focus,None)
    registered=listener.register('object:state-changed:focused')
    loop=GLib.MainLoop()
    threading.Thread(target=loop.run,daemon=True).start()
    time.sleep(0.2)
    log({'action':'session-start','at_ns':mono(),'listener_registered':bool(registered),'window':hyprctl_client_state(),'initial_labels':relevant_labels()})
    set_entry('Battery capacity in amp-hours','1000')
    click('Apply battery capacity')
    time.sleep(0.5)
    log({'action':'capacity-applied-unsaved','labels':relevant_labels(),'at_ns':mono()})
    run_until(700000)
    time.sleep(0.5)
    # Capture complete run before changing result view or design.
    subprocess.run(['grim','-g','100,100 1256x756',str(ROOT/'high-complete-1256x756.png')],check=True)
    log({'action':'high-run-header-screenshot','path':str(ROOT/'high-complete-1256x756.png'),'labels':relevant_labels(),'at_ns':mono()})
    isolated_and_rapid_tests()
    p23_test()
    log({'action':'final-unsaved-state','labels':relevant_labels(),'window':hyprctl_client_state(),'at_ns':mono()})
    with EVENT_LOCK:
        log({'action':'focus-event-summary','events':EVENTS})
    listener.deregister('object:state-changed:focused')
    loop.quit()
    subprocess.run(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Set','org.a11y.Status','IsEnabled','<false>'],check=True,stdout=subprocess.DEVNULL)
    log({'action':'session-end','at_ns':mono(),'atspi_enabled':subprocess.check_output(['gdbus','call','--session','--dest','org.a11y.Bus','--object-path','/org/a11y/bus','--method','org.freedesktop.DBus.Properties.Get','org.a11y.Status','IsEnabled'],text=True).strip()})


if __name__=='__main__':
    main()
