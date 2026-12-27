"""Experiment 4 independent checks. Requires numpy and ngspice in PATH.

Run after cargo build --release -p electrocad-circuit --example switched.
The SPICE network uses complementary voltage-controlled switches. Compare
its transient output at every accepted ElectroCAD sample with the piecewise
closed forms. All times are in seconds and all initial stores are zero.
"""
import csv
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory

import numpy as np

EVENT = 0.003123
END = 0.008
R = 1 / (1 / 10 + 1 / 1000)
L = 0.01
C = 1e-5


def phase(kind, t, u, v0, i0):
    if kind == "RC":
        return u + (v0 - u) * np.exp(-t / (R*C)), 0.
    if kind == "RL":
        return 0., u/R + (i0 - u/R) * np.exp(-t * R/L)
    alpha = R/(2*L)
    omega = np.sqrt(1/(L*C) - alpha**2)
    a = v0 - u
    b = (i0/C + alpha*a) / omega
    envelope = np.exp(-alpha*t)
    y = a*np.cos(omega*t) + b*np.sin(omega*t)
    dy = omega*(b*np.cos(omega*t) - a*np.sin(omega*t))
    return u + envelope*y, C*envelope*(dy - alpha*y)


def exact(kind, times):
    early = times <= EVENT
    first = phase(kind, times[early], 10*R/10, 0, 0)
    initial = phase(kind, EVENT, 10*R/10, 0, 0)
    second = phase(kind, times[~early] - EVENT, 10*R/1000, *initial)
    return np.column_stack([np.concatenate((x, y)) for x, y in zip(first, second)
                            if np.ndim(x)])


def spice(kind):
    storage, observe = {
        "RC": ("C1 port 0 10u ic=0", "v(port)"),
        "RL": ("L1 port 0 10m ic=0", "i(L1)"),
        "RLC": ("L1 port out 10m ic=0\nC1 out 0 10u ic=0", "v(out) i(L1)"),
    }[kind]
    deck = f"""Switched {kind}, independent SPICE reference
Vs supply 0 10
Vh hi 0 PULSE(1 0 {EVENT-5e-10} 1n 1n 1 2)
Vl lo 0 PULSE(0 1 {EVENT-5e-10} 1n 1n 1 2)
Sh supply port hi 0 contacts
Sl port 0 lo 0 contacts
.model contacts SW(Ron=10 Roff=1000 Vt=0.5 Vh=0)
{storage}
.options reltol=1e-10 abstol=1e-13 vntol=1e-12 method=trap
.control
set wr_singlescale
set numdgt=16
tran 0.2u {END} 0 0.2u uic
wrdata ref.dat {observe}
quit
.endc
.end
"""
    with TemporaryDirectory() as folder:
        Path(folder, "case.cir").write_text(deck)
        result = run(["ngspice", "-n", "-b", "case.cir"], cwd=folder,
                     capture_output=True, text=True, check=True)
        assert "aborted" not in result.stderr.lower(), result.stderr
        raw = np.loadtxt(Path(folder, "ref.dat"), ndmin=2)
    assert raw[-1, 0] >= END and np.all(np.diff(raw[:, 0]) > 0)
    return np.vstack((np.zeros(raw.shape[1]), raw))


def compare(kind, rows, reference):
    def values(k):
        return np.array([float(row[k]) for row in rows])

    t = values("time_s")
    assert np.all(np.diff(t) > 0) and t[-1] == END and np.count_nonzero(t == EVENT) == 1
    fields = [k for k in ("capacitor_v", "inductor_a") if rows[0][k]]
    actual = np.column_stack([values(k) for k in fields])
    analytical = exact(kind, t)
    other = np.column_stack([np.interp(t, reference[:, 0], col)
                             for col in reference[:, 1:].T])
    errors = np.max(abs(actual - analytical), axis=0)
    direct = np.max(abs(actual - other), axis=0)
    baseline = np.max(abs(other - analytical), axis=0)
    damping = values("damping_j")[-1]
    print(kind, len(rows), fields, "max errors analytical", errors, "ngspice", direct,
          "ngspice vs analytical", baseline, "BE loss J", damping,
          "residual J", values("residual_j")[-1], "normalized", values("normalized")[-1],
          "peak interval J", max(values("interval_absolute_j")))
    # Roundoff allowance for small sub-joule balances and ~20k additions.
    assert max(values("interval_absolute_j")) < 1e-14
    assert max(values("absolute_j")) < 1e-13
    assert np.all(values("interval_damping_j") >= 0)
    return np.r_[errors, damping], direct, baseline


def main():
    cases = {kind: spice(kind) for kind in ("RC", "RL", "RLC")}
    previous = {}
    for tol in ("1e-4", "1e-6", "1e-8"):
        result = run(["target/release/examples/switched", tol], capture_output=True,
                     text=True, check=True)
        rows = list(csv.DictReader(result.stdout.splitlines()))
        for kind, ref in cases.items():
            measured, direct, baseline = compare(kind, [r for r in rows if r["case"] == kind], ref)
            if kind in previous:
                # BE is first order with a quadratic local error estimator.
                # A 100x tighter tolerance should reduce global error roughly 10x.
                assert np.all(measured < previous[kind] / 7)
            # Independent SPICE interpolation error below 10 microvolts
            # or 0.1 microampere. Fine-run BE targets are 0.04% of 10 V
            # and 0.012% of 1 A, allowing for the damped oscillation.
            scale = {"RC": [1e-5], "RL": [1e-7], "RLC": [1e-5, 1e-7]}[kind]
            assert np.all(baseline < scale)
            if tol == "1e-8":
                bounds = {"RC": [4e-4], "RL": [4e-5], "RLC": [4e-3, 1.2e-4]}[kind]
                assert np.all(direct < bounds) and np.all(measured[:-1] < bounds)
            previous[kind] = measured


if __name__ == "__main__":
    main()
