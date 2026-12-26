//! Loadout/carry, workshop & custom gear design, electronic warfare,
//! modular drones/AI co-design/cyber-prosthetics, and portable computing (`satya-engine-tech`).

pub mod electronic_warfare;
pub mod engineering_design;
pub mod loadout_carry;
pub mod portable_computing;
pub mod robotics_and_ai_design;

pub use electronic_warfare::*;
pub use engineering_design::*;
pub use loadout_carry::*;
pub use portable_computing::*;
pub use robotics_and_ai_design::*;

#[cfg(test)]
mod tests;
