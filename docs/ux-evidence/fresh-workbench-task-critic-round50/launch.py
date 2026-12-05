#!/usr/bin/env python3
import os
import subprocess
from pathlib import Path

root = Path(__file__).resolve().parent
binary = Path('/home/nick/dev/fluxion/target/workbench-ui/debug/electrocad-workbench-prototype')
with (root / 'app.log').open('w', encoding='utf-8') as log:
    proc = subprocess.Popen(
        [str(binary)],
        stdin=subprocess.DEVNULL,
        stdout=log,
        stderr=subprocess.STDOUT,
        env=os.environ.copy(),
        start_new_session=True,
    )
(root / 'launcher-pid.txt').write_text(f'{proc.pid}\n')
print(proc.pid)
