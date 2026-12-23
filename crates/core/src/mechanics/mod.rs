//! Reduced concrete geometry, bending and shear resistance, and anchorage warnings.

pub mod anchorage;
pub mod check;
pub mod comparison;
mod equilibrium;
mod flexure;
mod geometry;
pub mod isotherm500;
pub mod zones;

pub use equilibrium::{
    BarLaw, BarResult, Bending, CompressionBlock, ConcreteResult, Convergence, Equilibrium,
    EquilibriumError, LimitState, SteelBar, solve, solve_with_laws,
};
pub use flexure::{aci_flexure, shear};
pub use geometry::{AreaMoments, ReducedSection};
