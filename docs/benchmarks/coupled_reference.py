"""Check the two-loop CSV against elliptic integrals, RL modes and ngspice.

Run after cargo build --release -p electrocad-electromagnetics --example coupled_loops.
Needs NumPy, SciPy and ngspice. Only the output under test is read from Rust.
"""
from math import log, sqrt, expm1
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory

import numpy as np
from scipy.special import ellipk, ellipe

MU = 1.25663706127e-6
RADIUS, GAP, WIRE = 0.1, 0.05, 0.001
L = MU * RADIUS * (log(8 * RADIUS / WIRE) - 1.75)
m = 4*RADIUS**2 / (4*RADIUS**2 + GAP**2)
M = MU * RADIUS * ((2-m)*ellipk(m) - 2*ellipe(m)) / sqrt(m)
R = 0.005
END = 0.001


def spice():
    deck = f"""Coupled coaxial loops with analytical mutual inductance
V1 supply 0 0.005
R1 supply p 0.005
Lp p 0 {L} ic=0
Ls s 0 {L} ic=0
K1 Lp Ls {M/L}
R2 s out 0.004
Rload out 0 0.001
.options method=trap reltol=1e-10 abstol=1e-13 vntol=1e-14
.control
set wr_singlescale
set numdgt=16
tran 50n {END} 0 50n uic
wrdata ref.dat i(Lp) i(Ls)
quit
.endc
.end
"""
    with TemporaryDirectory() as folder:
        Path(folder, "case.cir").write_text(deck)
        result = run(["ngspice", "-n", "-b", "case.cir"], cwd=folder,
                     capture_output=True, text=True, check=True)
        assert "aborted" not in result.stderr.lower(), result.stderr
        data = np.loadtxt(Path(folder, "ref.dat"))
    assert data[-1, 0] >= END and np.all(np.diff(data[:, 0]) > 0)
    return data


def simulate(n, load=0.001):
    result = run(["target/release/examples/coupled_loops", str(n), "512", str(load)],
                 capture_output=True, text=True, check=True)
    data = np.genfromtxt(result.stdout.splitlines(), names=True, delimiter=",")
    assert len(data) == n and data["time_s"][-1] == END
    return data


def main():
    ref = spice()
    # Sum and difference modes decay independently. Secondary current
    # equals half the difference of two exponentials for this 1 A drive.
    a, b = R/(L+M), R/(L-M)

    def integral(rate):
        return -expm1(-rate*END)/rate

    work = 0.001/4 * (integral(2*a) + integral(2*b) - 2*integral(a+b))
    print("L H", L, "M H", M, "reference secondary work J", work)
    previous = None
    for steps in (1000, 2000, 4000):
        data = simulate(steps)
        t = data["time_s"]
        ip, secondary = data["ip_a"], data["is_a"]
        plus, minus = -np.expm1(-a*t), -np.expm1(-b*t)
        exact = np.column_stack(((plus+minus)/2, (plus-minus)/2))
        measured = np.column_stack((ip, secondary))
        other = np.column_stack([np.interp(t, ref[:, 0], col) for col in ref[:, 1:].T])
        direct = np.max(abs(measured-other), axis=0)
        errors = np.max(abs(measured-exact), axis=0)
        load_error = abs(data["load_j"][-1] - work)
        metric = np.r_[errors, load_error, data["be_loss_j"][-1]]
        print(steps, "peak A errors", errors, "vs ngspice", direct,
              "ngspice vs modes", np.max(abs(other-exact), axis=0),
              "load error J", load_error, "peak interval J", max(data["interval_absolute_j"]),
              "net J", data["residual_j"][-1], "normalized", data["normalized"][-1])
        # Roundoff in the balance on a few µJ and the secant EMFs on a 5 mV
        # scale, including subtractive cancellation at late times.
        assert max(data["absolute_j"]) < 1e-18 and max(data["interval_absolute_j"]) < 1e-20
        assert max(abs(data["emf_s_v"] - R*secondary)) < 1e-13
        assert max(abs(data["emf_p_v"] + 0.005 - R*ip)) < 1e-13
        assert min(data["magnetic_j"]) >= 0 and max(secondary) < 0
        assert np.max(abs(other-exact)) < 1e-7
        if previous is not None:
            # First-order BE truncation dominates the small fixed polygon error.
            assert np.all((previous/metric > 1.8) & (previous/metric < 2.2))
        previous = metric

    # Fine-step targets below 0.05% of primary and 0.2% of secondary
    # peak, with secondary energy accurate to within 0.2%.
    assert np.all(errors < [5e-4, 1.2e-4]) and np.all(direct < [5e-4, 1.2e-4])
    assert load_error/work < 0.002
    light = simulate(4000, 1.)
    print("primary at 50 us, 1 mOhm and 1 Ohm loads", ip[199], light["ip_a"][199])
    assert ip[199] > light["ip_a"][199]


if __name__ == "__main__":
    main()
