//! Rectangular section with per-face exposure: the one place that turns a
//! `b` × `h` section into a mesh plus boundary conditions.
//!
//! Shared by the CLI, the WASM boundary and the validation tests, so every
//! front end uses the same model. Lengths are in metres [m], temperatures in °C.
//! Origin: bottom-left corner, x to the right, y up (see [`crate::mesh`]).

use crate::fire::Gas;
use crate::mesh::{Mesh, face};
use crate::standards::ec2_2004::Ec2Concrete;
use crate::thermal2d::Boundary;

/// Convection coefficient on exposed faces, ISO 834 [W/(m²·K)]; radiation is added separately.
/// EN 1992-1-2:2004 Annex A, A(2).
pub const H_EXPOSED: f64 = 25.0;
/// Convection coefficient on unexposed faces [W/(m²·K)]: 4 plus radiation (EN 1991-1-2 §3.1).
/// The 9 W/(m²·K) alternative lumps radiation in and is not used.
pub const H_UNEXPOSED: f64 = 4.0;
/// Surface emissivity of concrete [-], on all faces (EN 1992-1-2 Annex A, A(2)).
pub const EMISSIVITY: f64 = 0.7;
/// Ambient gas temperature on unexposed faces [°C].
pub const T_AMBIENT: f64 = 20.0;
/// Initial temperature [°C].
pub const T_INITIAL: f64 = 20.0;
/// Fixed time step [s].
pub const DT: f64 = 30.0;
/// Default concrete: EN 1992-1-2 Annex A, A(2): moisture 1.5 % by weight,
/// 2300 kg/m³ at 20 °C, lower-limit conductivity.
pub const DEFAULT_CONCRETE: Ec2Concrete = Ec2Concrete {
    moisture: 1.5,
    rho_20: 2300.0,
};

/// What a face is exposed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exposure {
    /// ISO 834 fire: h = 25 W/(m²·K), ε = 0.7
    Fire,
    /// Ambient air at 20 °C: h = 4 W/(m²·K), ε = 0.7
    Ambient,
    /// No heat flow through the face (symmetry plane or insulated)
    Adiabatic,
}

/// Rectangular section and what each face is exposed to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectSection {
    /// Width b [m]
    pub b: f64,
    /// Height h [m]
    pub h: f64,
    /// Exposure of the face at y = 0
    pub bottom: Exposure,
    /// Exposure of the face at x = b
    pub right: Exposure,
    /// Exposure of the face at y = h
    pub top: Exposure,
    /// Exposure of the face at x = 0
    pub left: Exposure,
}

/// Rounds a length ratio to the nearest integer, half up, ignoring float noise.
///
/// `(145.0 / 1000.0) / 0.01` is 14.499999999999998 although the exact ratio is 14.5;
/// the tiny relative nudge makes such near-halves round up like an exact .5 does.
fn round_ratio(r: f64) -> usize {
    (r * (1.0 + 1e-9)).round() as usize
}

impl RectSection {
    /// Number of cells `(nx, ny)` for a target `cell` size [m]: `round(b/cell)`, `round(h/cell)`.
    ///
    /// Panics unless `b`, `h`, `cell` are finite and positive and both counts are ≥ 1
    /// (callers must validate user input first).
    pub fn cells(&self, cell: f64) -> (usize, usize) {
        for (name, v) in [("b", self.b), ("h", self.h), ("cell", cell)] {
            assert!(
                v.is_finite() && v > 0.0,
                "{name} must be finite and positive, got {v}"
            );
        }
        let nx = round_ratio(self.b / cell);
        let ny = round_ratio(self.h / cell);
        assert!(
            nx >= 1 && ny >= 1,
            "cell {cell} is too large for {} x {}",
            self.b,
            self.h
        );
        (nx, ny)
    }

    /// Structured mesh with cells of about `cell` [m] (see [`RectSection::cells`]).
    pub fn mesh(&self, cell: f64) -> Mesh {
        let (nx, ny) = self.cells(cell);
        Mesh::rectangle(self.b, self.h, nx, ny)
    }

    /// Boundary conditions for [`crate::thermal2d::solve`]; adiabatic faces are not listed.
    ///
    /// Panics if no face is exposed to fire.
    pub fn boundaries(&self) -> Vec<(usize, Boundary)> {
        let faces = [
            (face::BOTTOM, self.bottom),
            (face::RIGHT, self.right),
            (face::TOP, self.top),
            (face::LEFT, self.left),
        ];
        assert!(
            faces.iter().any(|(_, e)| *e == Exposure::Fire),
            "at least one face must be exposed to fire"
        );
        faces
            .into_iter()
            .filter_map(|(face, e)| {
                let (h, gas) = match e {
                    Exposure::Fire => (H_EXPOSED, Gas::Iso834),
                    Exposure::Ambient => (H_UNEXPOSED, Gas::Constant(T_AMBIENT)),
                    Exposure::Adiabatic => return None,
                };
                Some((
                    face,
                    Boundary::Convection {
                        h,
                        emissivity: EMISSIVITY,
                        gas,
                    },
                ))
            })
            .collect()
    }

    /// Linear interpolation of nodal field `t` [°C] at (x, y) [m], on the mesh of cell size `cell`.
    ///
    /// Barycentric on the containing triangle of the rising-diagonal split
    /// ([n0, n1, n3] below the diagonal, [n0, n3, n2] above); points do not snap to nodes.
    /// Points outside the section are clamped to the nearest edge cell (extrapolation).
    pub fn interpolate(&self, cell: f64, t: &[f64], x: f64, y: f64) -> f64 {
        let (nx, ny) = self.cells(cell);
        let (hx, hy) = (self.b / nx as f64, self.h / ny as f64);
        let i = ((x / hx).floor().max(0.0) as usize).min(nx - 1);
        let j = ((y / hy).floor().max(0.0) as usize).min(ny - 1);
        let (u, v) = (x / hx - i as f64, y / hy - j as f64);
        let id = |i: usize, j: usize| t[j * (nx + 1) + i];
        let (t0, t1, t2, t3) = (id(i, j), id(i + 1, j), id(i, j + 1), id(i + 1, j + 1));
        if u >= v {
            t0 + (t1 - t0) * u + (t3 - t1) * v
        } else {
            t0 + (t3 - t2) * u + (t2 - t0) * v
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn cells_match_integer_mm_rounding() {
        for d in 100..=2000u32 {
            let m = d as f64 / 1000.0;
            let s = RectSection {
                b: m,
                h: m,
                bottom: Exposure::Fire,
                right: Exposure::Ambient,
                top: Exposure::Ambient,
                left: Exposure::Ambient,
            };
            let want = ((d as f64) / 10.0).round() as usize;
            assert_eq!(s.cells(0.01), (want, want), "{d} mm");
        }
    }

    use super::*;

    fn section(bottom: Exposure, right: Exposure, top: Exposure, left: Exposure) -> RectSection {
        RectSection {
            b: 0.3,
            h: 0.6,
            bottom,
            right,
            top,
            left,
        }
    }

    fn fire_bottom() -> RectSection {
        section(
            Exposure::Fire,
            Exposure::Adiabatic,
            Exposure::Ambient,
            Exposure::Ambient,
        )
    }

    #[test]
    fn mesh_matches_cell_size() {
        let s = fire_bottom();
        assert_eq!(s.cells(0.01), (30, 60));
        assert_eq!(s.cells(0.0125), (24, 48));
        let m = s.mesh(0.01);
        assert_eq!(m.nodes.len(), 31 * 61);
        assert_eq!(m.triangles.len(), 2 * 30 * 60);
        let last = m.nodes.last().unwrap();
        assert!((last[0] - 0.3).abs() < 1e-12 && (last[1] - 0.6).abs() < 1e-12);
    }

    #[test]
    fn boundaries_follow_exposure() {
        let bcs = fire_bottom().boundaries();
        let faces: Vec<usize> = bcs.iter().map(|(f, _)| *f).collect();
        assert_eq!(faces, [face::BOTTOM, face::TOP, face::LEFT]);
        let Boundary::Convection { h, emissivity, gas } = bcs[0].1 else {
            panic!("expected convection");
        };
        assert_eq!((h, emissivity), (25.0, 0.7));
        assert!(matches!(gas, Gas::Iso834));
        let Boundary::Convection { h, gas, .. } = bcs[1].1 else {
            panic!("expected convection");
        };
        assert_eq!(h, 4.0);
        assert!(matches!(gas, Gas::Constant(t) if t == 20.0));
    }

    #[test]
    #[should_panic(expected = "at least one face")]
    fn boundaries_need_a_fire_face() {
        let a = Exposure::Ambient;
        section(a, a, a, a).boundaries();
    }

    #[test]
    #[should_panic(expected = "cell must be finite and positive")]
    fn cell_must_be_positive() {
        fire_bottom().mesh(0.0);
    }

    #[test]
    #[should_panic(expected = "b must be finite and positive")]
    fn dims_must_be_finite() {
        let mut s = fire_bottom();
        s.b = f64::NAN;
        s.mesh(0.01);
    }

    #[test]
    #[should_panic(expected = "too large")]
    fn cell_larger_than_section_panics() {
        fire_bottom().mesh(1.0);
    }

    #[test]
    fn interpolation_is_exact_on_linear_field() {
        let s = RectSection {
            b: 0.15,
            h: 0.6,
            ..fire_bottom()
        };
        let cell = 0.6 / 9.0;
        let (nx, ny) = s.cells(cell);
        assert_eq!((nx, ny), (2, 9));
        let mesh = s.mesh(cell);
        let f = |x: f64, y: f64| 3.0 + 40.0 * x - 25.0 * y;
        let t: Vec<f64> = mesh.nodes.iter().map(|n| f(n[0], n[1])).collect();
        for (x, y) in [
            (0.0, 0.0),
            (0.15, 0.6),
            (0.071, 0.333),
            (0.0213, 0.0667),
            (0.149, 0.01),
        ] {
            assert!((s.interpolate(cell, &t, x, y) - f(x, y)).abs() < 1e-9);
        }
    }
}
