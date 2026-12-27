"""Compare the electromechanical experiment to a continuous SciPy DOP853 solve."""
from math import pi
from subprocess import run

import numpy as np
from scipy.integrate import solve_ivp


def reference(load, rl=None):
    length = np.array([2., 12., 12.])
    d = 0.000127*92**((36-np.array([14., 22., 20.]))/39)
    area = pi*d*d/4
    capacity = 8890*385.1*area*length
    h = 10*pi*d*length

    def rhs(t, y):
        i, w, z, tb, ta, tm = y[:6]
        j, tg = y[7:9]
        r = 1.7241e-8*length/area*(1 + 0.00393*(np.array([ta, tm, tg])-20))
        di = (20+4*z - (0.08+0.04+2*r[0]+r[1])*i - 0.1*w)/0.01
        dw = (0.1*i - (0.001+load)*w - 0.08*j)/0.002
        dj = (0.08*w-(r[2]+rl)*j)/0.008 if rl is not None else 0.
        dt = (np.array([i*i, i*i, j*j])*r - h*(np.array([ta, tm, tg])-25))/capacity
        return [di, dw, -i/7200, (0.08*i*i-2*(tb-25))/1000, *dt[:2], load*w*w, dj, dt[2], (rl or 0.)*j*j]

    result = solve_ivp(rhs, [0, 5], [0, 0, 0.9, 25, 25, 25, 0, 0, 25, 0],
                       method="DOP853", rtol=1e-12, atol=1e-13, dense_output=True)
    assert result.success
    return result.sol


def measured(load, step, rl=None):
    p = run(["target/release/examples/drive", str(load), str(step)] + ([] if rl is None else [str(rl)]), capture_output=True,
            text=True, check=True)
    return np.genfromtxt(p.stdout.splitlines(), names=True, delimiter=",")


def main():
    load = 0.002
    ref = reference(load)
    print("Reference at 5 s", ref(5.))
    fields = ["current_a", "speed_rad_s", "soc", "battery_c", "positive_c",
              "motor_c", "mechanical_load_j"]
    previous = None
    for step in (0.004, 0.002, 0.001, 0.0005):
        rows = measured(load, step)
        assert rows["time_s"][-1] == 5.
        observed = np.array([rows[k] for k in fields])
        error = np.max(abs(observed-ref(rows["time_s"])[:7]), axis=1)
        print(step, "peak errors", error, "peak interval J", max(rows["interval_absolute_j"]),
              "net J", rows["residual_j"][-1], "normalized", rows["normalized"][-1])
        assert max(rows["absolute_j"]) < 1e-8 and max(rows["interval_absolute_j"]) < 1e-10
        assert max(rows["normalized"]) < 1e-9
        if previous is not None:
            assert np.all((previous/error > 3.5) & (previous/error < 4.5))
        previous = error
    # Require sub-2 mA and sub-0.1 mK accuracy at the finest step,
    # allowing 25% over the estimated quadratic truncation from dt=1 ms.
    assert np.all(error < [2e-3, 1.3e-3, 4e-9, 1e-7, 1.5e-6, 6e-5, 1.2e-5])
    unloaded = measured(0., 0.001)
    print("No useful load", unloaded["current_a"][-1], unloaded["speed_rad_s"][-1],
          unloaded["soc"][-1])
    assert unloaded["current_a"][-1] < rows["current_a"][-1]
    assert unloaded["speed_rad_s"][-1] > rows["speed_rad_s"][-1]
    assert unloaded["soc"][-1] > rows["soc"][-1]


def chain():
    ref = reference(0., 2.)
    print("Chain 5 s reference", ref(5.))
    fields = ["current_a", "speed_rad_s", "soc", "battery_c", "positive_c",
              "motor_c", "generator_a", "generator_c", "load_j"]
    previous = None
    for step in (0.004, 0.002, 0.001, 0.0005):
        rows = measured(0., step, 2.)
        observed = np.array([rows[k] for k in fields])
        expected = np.delete(ref(rows["time_s"]), 6, axis=0)
        error = np.max(abs(observed-expected), axis=1)
        print(step, "chain peak errors", error, "peak interval J", max(rows["interval_absolute_j"]),
              "net J", rows["residual_j"][-1], "normalized", rows["normalized"][-1])
        assert max(rows["absolute_j"]) < 1e-8 and max(rows["interval_absolute_j"]) < 1e-10
        assert max(rows["normalized"]) < 1e-9
        # Rebuild the shaft and generator balances independently. These
        # are internal transfers excluded from the outer whole-system ledger.
        shaft = rows["motor_conversion_j"] - rows["friction_j"] - rows["generator_conversion_j"]
        generated = rows["load_j"] + rows["generator_heat_j"] + 0.004*rows["generator_a"]**2
        assert max(abs(shaft-0.001*rows["speed_rad_s"]**2)) < 1e-8
        assert max(abs(generated-rows["generator_conversion_j"])) < 1e-8
        if previous is not None:
            assert np.all((previous/error > 3.4) & (previous/error < 4.6))
        previous = error
    # The generator adds one dynamic current and thermal node. Bound peak
    # error to 50 µA, 0.2 µK and 12 µJ for its current, temperature and work.
    assert np.all(error < [2e-3, 1.3e-3, 4e-9, 1e-7, 1.5e-6, 6e-5, 5e-5, 2e-7, 1.2e-5])
    light = measured(0., 0.001, 10.)
    print("10 ohm final", {k: light[k][-1] for k in ("opposing_nm", "speed_rad_s", "current_a", "soc", "load_j")})
    for k in ("opposing_nm", "current_a"):
        assert rows[k][-1] > light[k][-1]
    for k in ("speed_rad_s", "soc"):
        assert rows[k][-1] < light[k][-1]


if __name__ == "__main__":
    main()
    chain()
