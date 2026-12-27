"""Reproduce the continuous-ODE references in discharge_reference.rs.

Run python3 docs/benchmarks/discharge_reference.py with SciPy (tested on
1.18.1). No Rust code or exported data is used. These tests compare
integrations of identical constitutive assumptions. They do not calibrate
a particular cell or conductor.
"""

from math import pi

import numpy as np
from scipy.integrate import quad, solve_ivp


def reference(
    name, *, wires, empty_v, capacity_ah, internal, load, cutoff_v, duration,
    air_c=25, polarization=None, trace_recovery=False,
):
    # Each wire is (AWG, length in m, initial Celsius temperature).
    # Nominal bare copper geometry and IACS resistance at 20 degrees.
    awg, length, initial_c = np.array(wires, dtype=float).T
    diameter = 0.127e-3 * 92 ** ((36 - awg) / 39)
    area = pi * diameter**2 / 4
    r20 = 1.7241e-8 * length / area
    capacity = area * length * 8890 * 385.1
    conductance = 10 * pi * diameter * length

    def resistance(temp):
        return r20 * (1 + 0.00393 * (temp - 20))

    def ocv(soc):
        return empty_v + (48 - empty_v) * soc

    def current(state):
        series = internal + load + resistance(state[1:3]).sum()
        return (ocv(state[0]) - state[3]) / series

    def derivatives(_time, state):
        temp, vp = state[1:3], state[3]
        amps = current(state)
        cooling = conductance * (temp - air_c)
        heating = amps**2 * resistance(temp)
        dvp = loss = 0.0
        if polarization:
            rp, cp = polarization
            dvp = (amps - vp / rp) / cp
            loss = vp**2 / rp
        return [
            -amps / (capacity_ah * 3600),
            *((heating - cooling) / capacity),
            dvp,
            amps * ocv(state[0]),
            cooling.sum(),
            amps**2,
            loss,
        ]

    def voltage_event(_time, state):
        return ocv(state[0]) - state[3] - current(state) * internal - cutoff_v

    def depletion_event(_time, state):
        return state[0] - 0.05

    # For dissimilar wires, also find when voltage would recover if the
    # circuit remained closed. Only the first crossing is a physical stop.
    voltage_event.terminal = not trace_recovery
    depletion_event.terminal = True
    result = solve_ivp(
        derivatives, (0, duration), np.array([1, *initial_c, 0, 0, 0, 0, 0]),
        method="DOP853", events=(voltage_event, depletion_event),
        atol=1e-13, rtol=1e-13,
    )
    if not result.success or not any(len(times) for times in result.t_events):
        raise RuntimeError(f"{name} failed to find a physical event")
    index = 0 if len(result.t_events[0]) else 1
    time = result.t_events[index][0]
    state = result.y_events[index][0]
    soc, t1, t2, vp, chemical, ambient, i2dt, loss = state
    wire_store = capacity @ (state[1:3] - initial_c)
    stored = 0.5 * polarization[1] * vp**2 if polarization else 0
    residual = chemical - i2dt * (internal + load) - wire_store - ambient - stored - loss
    print(
        f"{name}  t_s={time:.15g} soc={soc:.15g} T_C=({t1:.15g},{t2:.15g}) "
        f"I_A={current(state):.15g} U_V={ocv(soc):.15g} Vp_V={vp:.15g} "
        f"chemical_J={chemical:.15g} internal_J={i2dt * internal:.15g} "
        f"load_J={i2dt * load:.15g} wires_J={wire_store:.15g} "
        f"ambient_J={ambient:.15g} polarization_J={stored:.15g} "
        f"polarization_heat_J={loss:.15g} residual_J={residual:.5g}"
    )
    if trace_recovery:
        print(f"recovery if still connected  t_s={result.t_events[0][1]:.15g}")
    if name == "cooling":
        # At 42 V, I = 3 A and R = 6.5 ohm per wire. Integrate dt/dT
        # independently of the time-domain solver on this monotone segment.
        target = 20 + (6.5 / r20[0] - 1) / 0.00393

        def seconds_per_kelvin(t):
            r = resistance(t)[0]
            heating = 48**2 * r / (3 + 2 * r)**2
            return capacity[0] / (heating - conductance[0] * (t - air_c))

        time, error = quad(seconds_per_kelvin, initial_c[0], target, epsrel=1e-13, epsabs=1e-13)
        print(f"cooling quadrature  t_s={time:.15g} estimated_error_s={error:.5g}")


if __name__ == "__main__":
    reference(
        "affine", wires=[(12, 10, 25)] * 2, empty_v=36,
        capacity_ah=0.1, internal=0.08, load=2, cutoff_v=40, duration=20,
    )
    reference(
        "cooling", wires=[(22, 100, 190)] * 2, empty_v=48,
        capacity_ah=20, internal=2, load=1, cutoff_v=42, duration=1000,
    )
    reference(
        "asymmetric", wires=[(22, 100, 190), (12, 1000, 0)], empty_v=48,
        capacity_ah=20, internal=30, load=2, cutoff_v=16.2, duration=1000,
        air_c=95, trace_recovery=True,
    )
    for branch in (None, (0.2, 50)):
        reference(
            "early depletion", wires=[(12, 2, 25)] * 2, empty_v=48,
            capacity_ah=0.01, internal=0.08, load=0.5, cutoff_v=0, duration=100,
            polarization=branch,
        )
