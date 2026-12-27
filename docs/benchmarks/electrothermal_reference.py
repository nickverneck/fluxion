"""Continuous electrothermal reference for Experiment 2.

Run python3 docs/benchmarks/electrothermal_reference.py with SciPy (tested
with 1.18.1). No Rust code or exported data is used. The two identical
wires have the same initial condition, so one representative temperature
suffices. All reported wire energies are totals for the pair.

This synthetic benchmark uses the project's nominal IACS copper assumptions,
constant conductivity and emissivity, and a battery without polarization or
temperature dependence. Each wire rejects heat to two ideal end contacts,
air, and a large black enclosure at the same fixed ambient temperature.
The battery's heat sink is separate. No cell or conductor is calibrated.
"""

from math import fsum, pi

import numpy as np
from scipy.integrate import solve_ivp
from scipy.optimize import brentq


OCV = 48.0  # V, constant while discharging
CHARGE = 250 * 3600  # C
INTERNAL = 0.08  # ohm
LOAD = 2.0  # ohm
AIR_C = 25.0
AIR_K = AIR_C + 273.15
BATTERY_C = 1000.0  # J/K
BATTERY_G = 2.0  # W/K

LENGTH = 0.5  # m per bare AWG 12 wire
DIAMETER = 0.127e-3 * 92 ** ((36 - 12) / 39)
AREA = pi * DIAMETER**2 / 4
SIDE = pi * DIAMETER * LENGTH
R20 = 1.7241e-8 * LENGTH / AREA
WIRE_C = 8890 * 385.1 * AREA * LENGTH  # J/K
AXIAL_G = 4 * 400 * AREA / LENGTH  # two parallel half-length paths, W/K
CONVECTION_G = 10 * SIDE  # W/K
RADIATION = 0.6 * 5.670374419e-8 * SIDE  # W/K⁴, unit view factor


def wire_powers(rise):
    """Current in A and heat rates in W for one wire at rise K above air."""
    resistance = R20 * (1 + 0.00393 * (AIR_C + rise - 20))
    amps = OCV / (INTERNAL + LOAD + 2 * resistance)
    heating = amps**2 * resistance
    convection = CONVECTION_G * rise
    radiation = RADIATION * ((rise + AIR_K)**4 - AIR_K**4)
    axial = AXIAL_G * rise
    net = heating - convection - radiation - axial
    return amps, net, convection, radiation, axial, heating


def derivatives(_time, state):
    wire, battery = state[:2]
    amps, net, conv, rad, axial, heating = wire_powers(wire)
    return [
        net / WIRE_C,
        (INTERNAL * amps**2 - BATTERY_G * battery) / BATTERY_C,
        -amps / CHARGE,
        OCV * amps,
        LOAD * amps**2,
        INTERNAL * amps**2,
        2 * heating,
        2 * conv,
        2 * rad,
        2 * axial,
        BATTERY_G * battery,
    ]


def balance(delta):
    """Check inputs minus outputs minus storage, excluding internal Joule heat."""
    dw, db, dz, chemical, load, cell_heat, wire_heat, conv, rad, axial, sink = delta
    wire_store = 2 * WIRE_C * dw
    battery_store = BATTERY_C * db
    terms = [chemical, -load, -wire_store, -battery_store, -conv, -rad, -axial, -sink]
    residual = fsum(terms)
    scale = fsum(map(abs, terms))
    # The 1e-7 J floor covers subtracting large cumulative terms and SOC
    # roundoff on the 43.2 MJ source. Check every transfer independently.
    discrepancies = [
        residual,
        chemical + OCV * CHARGE * dz,
        chemical - load - cell_heat - wire_heat,
        cell_heat - battery_store - sink,
        wire_heat - wire_store - conv - rad - axial,
    ]
    if not np.all(np.isfinite(discrepancies)) or max(map(abs, discrepancies)) > 1e-7:
        raise ArithmeticError(f"reference balance failed in J {discrepancies}")
    return f"signed_J={residual:.6g} abs_J={abs(residual):.6g} normalized={abs(residual)/scale:.6g}"


def reference():
    # For nonnegative resistance, I ≤ 48/2.08 A. Over 3600 s this implies
    # SOC > 0.90 and terminal voltage > 46 V. Neither 5% nor 40 V can trip.
    initial = np.array([0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0], dtype=float)
    solution = solve_ivp(
        derivatives, (0, 3600), initial, method="DOP853",
        t_eval=[100, 3600], atol=1e-13, rtol=1e-13,
    )
    if not solution.success:
        raise RuntimeError(solution.message)
    previous = initial
    for time, state in zip(solution.t, solution.y.T):
        wire, battery, soc, chemical, load, cell_heat, wire_heat, conv, rad, axial, sink = state
        amps = wire_powers(wire)[0]
        print(
            f"t_s={time:g} wire_C={AIR_C + wire:.15g} battery_C={AIR_C + battery:.15g} "
            f"I_A={amps:.15g} terminal_V={OCV - amps * INTERNAL:.15g} SOC={soc:.15g}\n"
            f"  chemical_J={chemical:.15g} load_J={load:.15g} "
            f"battery_heat_J={cell_heat:.15g} wire_heat_J={wire_heat:.15g}\n"
            f"  battery_store_J={BATTERY_C * battery:.15g} wire_store_J={2 * WIRE_C * wire:.15g} "
            f"battery_sink_J={sink:.15g} wire_sink_J={conv + rad + axial:.15g}\n"
            f"  wire_convection_J={conv:.15g} wire_radiation_J={rad:.15g} "
            f"wire_axial_J={axial:.15g}\n"
            f"  interval {balance(state - previous)}\n"
            f"  cumulative {balance(state - initial)}"
        )
        previous = state

    # Solve a separate steady heat balance over the valid Cu range.
    # Heating slope ≤ (48/2.08)² R20 α < 0.006 W/K, below convection
    # alone. The root is unique and stable. SOC continues to decrease.
    rise = brentq(lambda x: wire_powers(x)[1], 0, 200 - AIR_C, xtol=1e-13)
    amps, net, conv, rad, axial, heating = wire_powers(rise)
    print(
        f"thermal equilibrium under sustained 48 V  wire_C={AIR_C + rise:.15g} "
        f"battery_C={AIR_C + INTERNAL * amps**2 / BATTERY_G:.15g} "
        f"I_A={amps:.15g} terminal_V={OCV - amps * INTERNAL:.15g}\n"
        f"  per wire  heating_W={heating:.15g} convection_W={conv:.15g} "
        f"radiation_W={rad:.15g} axial_W={axial:.15g} residual_W={net:.6g}"
    )


if __name__ == "__main__":
    reference()
