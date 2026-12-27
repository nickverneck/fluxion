"""Continuous 50 Hz transformer reference with instantaneous thermal feedback.

Requires NumPy and SciPy. Run after building the transformer release example.
"""
from math import cos, pi, sqrt
from subprocess import run

import numpy as np
from scipy.integrate import solve_ivp

TURNS = np.array([200, 100])
PERMEANCE = 1.25663706127e-6 * 1500 * 8e-4 / 0.25
INDUCTANCE = PERMEANCE * np.outer(TURNS, TURNS) + np.diag([0.0024, 0.0006])
LENGTH = TURNS * [0.16, 0.18]
D = 0.000127 * 92**((36 - np.array([22, 20])) / 39)
AREA = pi * D**2 / 4
CAPACITY = 8890 * AREA * LENGTH * 385.1
COOLING = 10 * pi * D * LENGTH
PERIOD = 0.02


def resistance(t):
    return 1.7241e-8 * LENGTH / AREA * (1 + 0.00393 * (t - 20))


def reference(load):
    inverse = np.linalg.inv(INDUCTANCE)

    def rhs(t, y):
        v = 12*sqrt(2)*cos(100*pi*t)
        i, temp = y[:2], y[2:4]
        r = resistance(temp)
        di = inverse @ ([v, 0] - (r+[0, load])*i)
        air = COOLING * (temp-25)
        dt = (i*i*r - air) / CAPACITY
        return [*di, *dt, i[0]*v, load*i[1]**2, sum(air), i[0]**2,
                i[1]**2, (i[0]+0.5*i[1])**2]

    sol = solve_ivp(rhs, [0, 1], [0, 0, 25, 25, 0, 0, 0, 0, 0, 0],
                    method="DOP853", rtol=1e-11, atol=1e-13, dense_output=True)
    assert sol.success
    final = sol.y[:, -1]
    i, temp = final[:2], final[2:4]
    rms = np.sqrt((final[-3:] - sol.sol(1-PERIOD)[-3:])/PERIOD)
    peak = max(abs(PERMEANCE * (TURNS @ sol.sol(np.linspace(1-PERIOD, 1, 5001))[:2])))
    magnetic = 0.5*i @ INDUCTANCE @ i
    residual = final[4]-final[5]-final[6]-CAPACITY@(temp-25)-magnetic
    assert abs(residual) < 1e-10
    phasor = np.linalg.solve(np.diag(resistance(temp)+[0, load])
                             + 100j*pi*INDUCTANCE, [12., 0.])
    efficiency = load*abs(phasor[1])**2 / (12*phasor[0].real)
    print("RMS A", rms, "V", load*rms[1], "peak Wb", peak, "temp C", temp,
          "source, load, air J", final[4:7], "magnetic J", magnetic,
          "phasor V", load*abs(phasor[1]), "efficiency", efficiency, "balance J", residual)
    return np.r_[rms, peak, temp, final[4:7], magnetic, efficiency]


def main():
    fields = ["primary_rms_a", "secondary_rms_a", "magnetizing_rms_a", "peak_flux_wb",
              "tp_c", "ts_c", "source_j", "load_j", "cooling_j", "magnetic_j",
              "copper_only_efficiency"]
    expected = reference(8.)
    previous = None
    for n in (128, 256, 512, 1024):
        p = run(["target/release/examples/transformer", str(n), "50", "8"],
                text=True, capture_output=True, check=True)
        data = np.genfromtxt(p.stdout.splitlines(), names=True, delimiter=",")
        assert len(data) == 50 and data["time_s"][-1] == 1
        errors = abs(np.array([data[k][-1] for k in fields]) - expected)
        print(n, "errors", dict(zip(fields, errors.tolist())),
              "damping", data["be_loss_j"][-1], "J",
              "peak cycle residual", max(data["interval_absolute_j"]),
              "peak electrical residual", max(data["peak_electrical_residual_j"]))
        # Accumulation of capacity times small temperature differences.
        assert max(data["absolute_j"]) < 1e-10 and max(data["interval_absolute_j"]) < 1e-11
        assert max(data["normalized"]) < 1e-10 and max(data["interval_normalized"]) < 1e-10
        assert max(data["peak_electrical_residual_j"]) < 1e-13
        metric = np.r_[errors[:2], errors[6:8], data["be_loss_j"][-1]]
        if previous is not None:
            # First order BE. Other observables also include thermal splitting
            # or peak sampling error so test their absolute errors separately.
            assert np.all((previous/metric > 1.7) & (previous/metric < 2.3))
        previous = metric
    # At 1024 samples per cycle, bound RMS currents to 0.5 mA, flux
    # to 0.05 µWb, thermal splitting plus BE to 20 µK, and the copper
    # efficiency estimate to 0.02 percentage point. Energy limits allow
    # first-order BE truncation at this drive and load.
    bounds = [5e-4, 2e-4, 3e-5, 5e-8, 2e-5, 2e-5, 6e-3, 2e-3, 5e-6, 1e-6, 2e-4]
    assert np.all(errors < bounds)
    assert np.all(np.diff(data["rp_ohm"]) > 0) and np.all(np.diff(data["rs_ohm"]) > 0)


if __name__ == "__main__":
    main()
