#!/usr/bin/env python3
"""Run a read-only native Wayland Workbench walkthrough for round 53."""
from __future__ import annotations

import importlib.util
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
ROOT_REPO = Path('/home/nick/dev/fluxion')
spec = importlib.util.spec_from_file_location('critic_driver', ROOT / 'critic_driver.py')
d = importlib.util.module_from_spec(spec)
sys.modules['critic_driver'] = d
spec.loader.exec_module(d)
CLASS = 'com.electrocad.workbench'


def command(args: list[str]) -> str:
    return subprocess.run(args, check=True, text=True, capture_output=True).stdout.strip()


def a11y(enabled: bool) -> None:
    command(['gdbus', 'call', '--session', '--dest', 'org.a11y.Bus',
             '--object-path', '/org/a11y/bus', '--method',
             'org.freedesktop.DBus.Properties.Set', 'org.a11y.Status',
             'IsEnabled', f'<{str(enabled).lower()}>'])


def install_rule(w: int, h: int) -> None:
    d.hypr(f'''if ElectroCADRound57Rule then ElectroCADRound57Rule:set_enabled(false) end
ElectroCADRound57Rule = hl.window_rule({{name="electrocad-round57",match={{class="{CLASS}"}},float=true,size={{{w},{h}}},center=true}})
hl.dispatch(hl.dsp.focus({{workspace="3"}}))''')


def selected_state(expected: str) -> dict:
    rows = [d.row(n) for n in d.nodes() if d.row(n)['role'] == 'tree item']
    chosen = [x for x in rows if x['selected']]
    target = next((x for x in chosen if x['name'].startswith(expected + ':')), None)
    if len(chosen) != 1 or target is None:
        raise RuntimeError(f'expected only {expected} selected, got {[x["name"] for x in chosen]}')
    if not any(d.row(n)['name'] == f'Properties for {expected}' for n in d.nodes()):
        raise RuntimeError(f'inspector does not identify {expected}')
    return target


def click_role(role: str, size: str, capture: bool = False) -> None:
    target = {
        'Battery': 'Battery: 48 V · 20 Ah',
        'Outbound wire': 'Outbound wire: Cu · AWG 12 · 2.00 m',
        'Return wire': 'Return wire: Cu · AWG 12 · 2.00 m',
        'Load': 'Load: 24.00 Ω resistive',
    }[role]
    d.click(target)
    row = selected_state(role)
    if capture:
        label = f'{size}-{role.lower().replace(" ", "-")}-selected'
        d.snapshot(label)
        d.capture(label)
    print(f'{size}: selected {role}; inspector matches; focused={row["focused"]}', flush=True)


def capture(label: str) -> None:
    d.snapshot(label)
    d.capture(label)


def role_tree_summary() -> list[str]:
    return [d.row(n)['name'] for n in d.nodes() if d.row(n)['role'] == 'tree item']


def wait_for_result(timeout: float = 8.0) -> None:
    # The previous run was accepted, but polling a guessed name missed its
    # result and yielded no useful state. Take one bounded post-action sample
    # so this review records the actual exposed completion labels.
    time.sleep(timeout)
    capture('post-run-1000x700')
    rows = [d.row(n) for n in d.nodes() if d.node_name(n)]
    (ROOT / 'post-run-accessible-nodes.json').write_text(
        json.dumps(rows, indent=2, ensure_ascii=False) + '\n')
    print('POST-RUN named nodes:', [r for r in rows if r['role'] in ('status bar', 'page tab', 'text', 'group')], flush=True)


def main() -> None:
    original_clients = json.loads((ROOT / 'clients-before.json').read_text())
    original_workspace = json.loads((ROOT / 'workspace-before.json').read_text())
    original_cursor = json.loads((ROOT / 'cursor-before.json').read_text())
    prior = (ROOT / 'atspi-enabled-before.txt').read_text().strip().lower()
    prior_enabled = '<true>' in prior or 'true' in prior
    prior_reader = (ROOT / 'screen-reader-before.txt').read_text().strip()
    if any(c.get('class') == CLASS for c in json.loads(command(['hyprctl', 'clients', '-j']))):
        raise RuntimeError('pre-existing Workbench found; preserve it and abort')
    binary = ROOT_REPO / 'target/workbench-ui/debug/electrocad-workbench-prototype'
    launch_log = (ROOT / 'workbench.log').open('ab')
    process = None
    try:
        a11y(True)
        env = os.environ.copy()
        env.pop('DISPLAY', None)
        env['XDG_SESSION_TYPE'] = 'wayland'
        env.setdefault('WAYLAND_DISPLAY', 'wayland-1')
        install_rule(1000, 700)
        process = subprocess.Popen([str(binary)], cwd=ROOT_REPO, env=env,
                                   stdout=launch_log, stderr=subprocess.STDOUT)
        (ROOT / 'pid.txt').write_text(f'{process.pid}\n')
        for _ in range(300):
            try:
                window = d.client(process.pid)
            except StopIteration:
                window = None
            if window:
                break
            if process.poll() is not None:
                raise RuntimeError(f'Workbench exited {process.returncode}; inspect workbench.log')
            time.sleep(.1)
        if not window or window['size'] != [1000, 700] or window['xwayland']:
            raise RuntimeError(f'unexpected native Wayland client: {window}')

        # Design hierarchy and editable-but-untouched property coverage.
        capture('initial-design-1000x700')
        print(f'ROLES 1000x700: {role_tree_summary()}', flush=True)
        for role in ('Outbound wire', 'Return wire', 'Load', 'Battery'):
            click_role(role, '1000x700', capture=(role in ('Outbound wire', 'Return wire')))

        # Read-only Library and camera controls.
        d.click('Library')
        capture('library-1000x700')
        library_names = [d.row(n)['name'] for n in d.nodes() if d.row(n)['name']]
        print('LIBRARY heading/cue nodes:', [x for x in library_names if 'Copper' in x or 'Aluminum' in x or 'Scroll' in x][:30], flush=True)
        d.click('Design')
        click_role('Battery', '1000x700')
        d.click('Show camera view controls')
        capture('camera-controls-1000x700')
        control_names = [d.row(n)['name'] for n in d.nodes() if d.row(n)['role'] == 'button' and ('camera' in d.row(n)['name'].lower() or 'axis' in d.row(n)['name'].lower() or 'view from' in d.row(n)['name'].lower())]
        print('CAMERA controls:', control_names, flush=True)
        for wanted in ('View from positive X side', 'Fit scene to viewport', 'Reset camera to default view'):
            n = next((n for n in d.nodes() if d.node_name(n) == wanted), None)
            if n and n.get_n_actions() and n.do_action(0):
                d.log('camera-action', target=wanted, ok=True)
                time.sleep(.3)
            elif wanted != 'View from positive X side':
                raise RuntimeError(f'missing/failed camera control: {wanted}')
        capture('camera-reset-1000x700')

        # Run the default one-hour model only in this temporary process.
        run_button = next((n for n in d.nodes() if d.node_name(n) == 'Run 1 hour'), None)
        if run_button is None or run_button.get_n_actions() == 0 or not run_button.do_action(0):
            raise RuntimeError('Run 1 hour action unavailable')
        d.log('simulation-action', target='Run 1 hour', ok=True)
        wait_for_result()
        d.click('Show Results view')
        time.sleep(.7)
        capture('results-top-1000x700')
        d.click('Previous retained simulation sample')
        capture('results-previous-sample-1000x700')
        d.click('Next retained simulation sample')
        capture('results-final-sample-restored-1000x700')
        for i in range(12):
            btn = next((n for n in d.nodes() if d.node_name(n).startswith('Scroll Results downward') and d.row(n)['enabled']), None)
            if btn is None:
                break
            if not btn.do_action(0):
                raise RuntimeError('Results downward action failed')
            time.sleep(.16)
        capture('results-lower-1000x700')
        result_names = [d.row(n)['name'] for n in d.nodes() if d.row(n)['name']]
        print('RESULTS content:', [x for x in result_names if any(k in x for k in ('ENERGY', 'Energy ledger', 'RESIDUAL', 'CURRENT', 'sample', 'joule'))][:80], flush=True)
        for unit_name, label in (
            ('Use watt-hours (Wh) for energy display', 'results-energy-wh-1000x700'),
            ('Use kilowatt-hours (kWh) for energy display', 'results-energy-kwh-1000x700'),
        ):
            n = next((n for n in d.nodes() if d.node_name(n) == unit_name), None)
            if n is not None:
                d.click(unit_name)
                capture(label)
        # Restore view to top without changing the result.
        for _ in range(12):
            btn = next((n for n in d.nodes() if d.node_name(n).startswith('Scroll Results upward') and d.row(n)['enabled']), None)
            if btn is None:
                break
            btn.do_action(0)
            time.sleep(.12)

        # Repeat representative Results and viewport inspection at the wider size.
        d.resize(1256, 756)
        capture('results-top-1256x756')
        d.click('Design')
        click_role('Return wire', '1256x756', capture=True)
        d.click('Library')
        capture('library-1256x756')
        d.click('Design')
        d.click('Show Results view')
        time.sleep(.3)
        capture('results-1256x756')

        # Current-head P3 #61 chart-group focus and disclosure check. The chart
        # script intentionally steps one retained sample backward before its
        # state-neutral Tab/Shift+Tab traversal.
        import importlib.util
        saved_argv = sys.argv[:]
        for size in ('1256x756', '1000x700'):
            if size == '1000x700':
                d.resize(1000, 700)
            sys.argv = ['chart_group_focus.py', size]
            spec = importlib.util.spec_from_file_location('chart_group_focus_round57', ROOT / 'chart_group_focus.py')
            chart = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(chart)
        sys.argv = saved_argv
        d.snapshot('chart-focus-final-1000x700')
        d.capture('chart-focus-final-1000x700')
        print('Chart group focus/disclosure traversal completed at 1256x756 and 1000x700.', flush=True)
        print('Walkthrough complete: no project field edit, project save, or fixture mutation.', flush=True)
    finally:
        if process is not None and process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=5)
        launch_log.close()
        try:
            d.hypr('if ElectroCADRound57Rule then ElectroCADRound57Rule:set_enabled(false) end')
        except Exception as exc:
            print(f'window-rule cleanup warning: {exc}', file=sys.stderr)
        try:
            cursor = original_cursor
            d.hypr(f"hl.dispatch(hl.dsp.cursor.move({{x={cursor['x']},y={cursor['y']}}}))")
            workspace = str(original_workspace.get('name', '1'))
            d.hypr(f'hl.dispatch(hl.dsp.focus({{workspace={json.dumps(workspace)}}}))')
            original_focus = next((x for x in original_clients if x.get('focusHistoryID') == 0), None)
            if original_focus:
                subprocess.run(['hyprctl', 'dispatch', 'focuswindow', f"address:{original_focus['address']}"], check=False, capture_output=True, text=True)
        except Exception as exc:
            print(f'desktop restoration warning: {exc}', file=sys.stderr)
        a11y(prior_enabled)
        for name, cmd in (
            ('workspace-after.json', ['hyprctl', 'activeworkspace', '-j']),
            ('cursor-after.json', ['hyprctl', 'cursorpos', '-j']),
            ('clients-after.json', ['hyprctl', 'clients', '-j']),
            ('monitors-after.json', ['hyprctl', 'monitors', '-j']),
        ):
            (ROOT / name).write_text(command(cmd) + '\n')
        (ROOT / 'atspi-enabled-after.txt').write_text(command(['gdbus', 'call', '--session', '--dest', 'org.a11y.Bus', '--object-path', '/org/a11y/bus', '--method', 'org.freedesktop.DBus.Properties.Get', 'org.a11y.Status', 'IsEnabled']) + '\n')
        (ROOT / 'screen-reader-after.txt').write_text(command(['gsettings', 'get', 'org.gnome.desktop.a11y.applications', 'screen-reader-enabled']) + '\n')
        (ROOT / 'toolkit-accessibility-after.txt').write_text(command(['gsettings', 'get', 'org.gnome.desktop.interface', 'toolkit-accessibility']) + '\n')
        (ROOT / 'hyprland-config-after.sha256').write_text(command(['sha256sum', str(Path.home() / '.config/hypr/hyprland.conf')]) + '\n')


if __name__ == '__main__':
    main()
