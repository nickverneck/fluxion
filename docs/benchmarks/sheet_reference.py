"""Independent triangular P2 Laplace FEM check. Requires scikit-fem 12.0.2.

Run after cargo build --release -p electrocad-circuit --example sheet.
"""
from subprocess import run

import numpy as np
from skfem import Basis, MeshTri, ElementTriP2, BilinearForm, asm, condense, solve
from skfem.helpers import dot, grad
from skfem.models.poisson import laplace


@BilinearForm
def radial(u, v, w):
    return 2*np.pi*(0.1+w.x[0])*dot(grad(u), grad(v))


def finite_elements(n, coaxial):
    grid = np.linspace(0., 0.1, n+1)
    basis = Basis(MeshTri.init_tensor(grid, grid), ElementTriP2())
    boundary = basis.get_dofs().all()
    values = basis.zeros()
    top = basis.doflocs[1, boundary] == 0.1
    values[boundary[top]] = np.sin(np.pi*basis.doflocs[0, boundary[top]]/0.1)
    if coaxial:
        values[boundary] = np.log(0.2/(0.1+basis.doflocs[0, boundary])) / np.log(2)
    stiffness = asm(radial if coaxial else laplace, basis)
    u = solve(*condense(stiffness, basis.zeros(), x=values, D=boundary))
    # Each rectangle's center is the midpoint DOF on a diagonal.
    i, j = np.rint(basis.doflocs * (20*n)).astype(int)
    centers = (i % 2 == 1) & (j % 2 == 1)
    order = np.lexsort((i[centers], j[centers]))
    return u[centers][order], (1 if coaxial else 0.01) * u @ (stiffness @ u)


def compare(coaxial):
    previous = None
    for n in (8, 16, 32, 64):
        ref, integral = finite_elements(n, coaxial)
        csv = run(["target/release/examples/sheet", str(n), "coaxial" if coaxial else "planar"], check=True,
                  capture_output=True, text=True).stdout
        data = np.genfromtxt(csv.splitlines(), names=True, delimiter=",")
        assert len(data) == 3*n*n
        peak = data[data["time_s"] == 1]
        k = np.pi/0.1
        if coaxial:
            v = np.log(0.2/peak["r_m"])/np.log(2)
            er = 1/(peak["r_m"]*np.log(2))
            field = np.hypot(peak["er_v_m"]-er, peak["ez_v_m"])
            current = np.hypot(peak["jr_a_m2"]-1e-9*er, peak["jz_a_m2"])
        else:
            x, y = k*peak["x_m"], k*peak["y_m"]
            v = np.sin(x)*np.sinh(y)/np.sinh(np.pi)
            ex = -k*np.cos(x)*np.sinh(y)/np.sinh(np.pi)
            ey = -k*np.sin(x)*np.cosh(y)/np.sinh(np.pi)
            field = np.hypot(peak["ex_v_m"]-ex, peak["ey_v_m"]-ey)
            current = np.hypot(peak["jx_a_m2"]-1e-9*ex, peak["jy_a_m2"]-1e-9*ey)
        errors = np.array([max(abs(peak["v"]-ref)), max(field), max(current),
                           abs(peak["field_j"][0]/(1e-11*integral)-1)])
        print(n, "vs FEM V, analytical V/m, A/m², vs FEM relative energy", errors,
              "FEM vs exact V", max(abs(ref-v)), "final heat J", data["heat_j"][-1],
              "residual J", data["residual_j"][-1], "normalized", data["normalized"][-1],
              "peak interval J", max(data["interval_absolute_j"]))
        assert max(data["interval_normalized"]) < 1e-11 and max(data["normalized"]) < 1e-11
        assert data["field_j"][-1] == 0 and data["heat_j"][-1] > 0
        if previous is not None:
            assert np.all((previous/errors > 3) & (previous/errors < 5))
        previous = errors
    # Below 0.01% of the potential scale, 0.015 V/m vector error and
    # 0.025% relative energy error for this smooth 64-cell benchmark.
    assert np.all(errors < [1e-4, 0.015, 1.5e-11, 2.5e-4])


if __name__ == "__main__":
    compare(False)
    compare(True)
