//! Anatomical trauma, status/triage, movement/encumbrance/vehicles,
//! and environmental hazards & survival rules (`satya-engine-survival`).

pub mod environment_vehicles;
pub mod environmental_hazards;
pub mod health_survival;
pub mod status_and_triage;

pub use environment_vehicles::*;
pub use environmental_hazards::*;
pub use health_survival::*;
pub use status_and_triage::*;

#[cfg(test)]
mod tests;
