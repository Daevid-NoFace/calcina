//! Thermal material properties (SI units).

/// Temperature-dependent thermal properties of a material.
///
/// The solver evaluates every property at a temperature `t` [°C]. A constant
/// material ignores `t` and returns `true` from [`Thermal::is_constant`], which
/// lets the solver skip the nonlinear machinery.
pub trait Thermal {
    /// Thermal conductivity at `t` [°C] [W/(m·K)]
    fn k(&self, t: f64) -> f64;
    /// Density at `t` [°C] [kg/m³]
    fn rho(&self, t: f64) -> f64;
    /// Specific heat at `t` [°C] [J/(kg·K)]
    fn cp(&self, t: f64) -> f64;
    /// Specific heat [J/(kg·K)] when cooling or reheating at `t` [°C] below the maximum.
    /// Defaults to reversible behaviour.
    fn cp_spent(&self, t: f64) -> f64 {
        self.cp(t)
    }
    /// True if no property depends on temperature.
    fn is_constant(&self) -> bool {
        false
    }
}

/// Thermal properties of a homogeneous material (SI units).
pub struct Material {
    /// Thermal conductivity [W/(m·K)]
    pub k: f64,
    /// Density [kg/m³]
    pub rho: f64,
    /// Specific heat [J/(kg·K)]
    pub cp: f64,
}

impl Material {
    /// Thermal diffusivity α = k / (ρ·cp) [m²/s]
    pub fn diffusivity(&self) -> f64 {
        self.k / (self.rho * self.cp)
    }
}

impl Thermal for Material {
    fn k(&self, _t: f64) -> f64 {
        self.k
    }
    fn rho(&self, _t: f64) -> f64 {
        self.rho
    }
    fn cp(&self, _t: f64) -> f64 {
        self.cp
    }
    fn is_constant(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONCRETE: Material = Material {
        k: 1.6,
        rho: 2300.0,
        cp: 900.0,
    };

    #[test]
    fn diffusivity_of_concrete() {
        let alpha = CONCRETE.diffusivity();
        assert!((alpha - 7.729e-7).abs() < 1e-9);
    }
}
