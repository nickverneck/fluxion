#!/usr/bin/env python3
"""Capture the first compositor-sized paint and settled state after resize."""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import critic_driver as driver


def main() -> None:
    width, height, prefix = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
    before = driver.client()
    address = driver.address()
    start = time.monotonic_ns()
    driver.lua(
        f'hl.dispatch(hl.dsp.window.resize({{window="{address}",x={width},y={height},relative=false}}))',
        f'resize to {width}x{height} (transient capture)',
    )
    driver.lua(
        f'hl.dispatch(hl.dsp.window.move({{window="{address}",x=100,y=100,relative=false}}))',
        'keep review window at (100,100)',
    )
    deadline = time.monotonic() + 2.0
    observed = driver.client()
    while observed['size'] != [width, height] and time.monotonic() < deadline:
        time.sleep(0.002)
        observed = driver.client()
    if observed['size'] != [width, height]:
        raise RuntimeError(f'resize did not settle: {observed}')
    resize_ms = (time.monotonic_ns() - start) / 1e6
    driver.log('resize-size-observed', before=before['size'], after=observed['size'],
               milliseconds_since_dispatch=resize_ms)
    driver.capture(prefix + '-immediate')
    driver.snapshot(prefix + '-immediate')
    time.sleep(1.0)
    driver.capture(prefix + '-settled')
    driver.snapshot(prefix + '-settled')


if __name__ == '__main__':
    main()
