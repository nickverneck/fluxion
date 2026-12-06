#!/usr/bin/env python3
"""Record native compositor-injected viewport gestures for this Wayland review."""
import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import critic_driver as driver


def state(button: int, value: str) -> None:
    driver.lua(
        'hl.dispatch(hl.dsp.send_key_state({window=' + driver.json.dumps(driver.address())
        + ',key=' + driver.json.dumps(f'mouse:{button}') + ',state=' + driver.json.dumps(value)
        + ',mods=""}))',
        f'mouse:{button} {value}',
    )


def move(x: int, y: int, label: str) -> None:
    driver.lua(f'hl.dispatch(hl.dsp.cursor.move({{x={x},y={y}}}))', label)


def gesture(name: str, button: int, points: list[tuple[int, int]]) -> None:
    move(*points[0], f'{name} move to start {points[0]}')
    time.sleep(0.08)
    state(button, 'down')
    time.sleep(0.08)
    for index, point in enumerate(points[1:], 1):
        move(*point, f'{name} move {index} {point}')
        time.sleep(0.08)
    state(button, 'up')
    time.sleep(0.5)
    driver.log('pointer-gesture', label=name, button=button, points=points,
               cursor_after=driver.run(['hyprctl', 'cursorpos']))


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument('name')
    parser.add_argument('button', type=int, help='Linux evdev mouse code: left=272, right=273, middle=274')
    parser.add_argument('points', nargs='+', type=int)
    args = parser.parse_args()
    if len(args.points) % 2:
        raise SystemExit('points must be x y pairs')
    points = list(zip(args.points[::2], args.points[1::2]))
    gesture(args.name, args.button, points)


if __name__ == '__main__':
    main()
