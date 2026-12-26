//! Skills trees, economy & black-market procurement, psyche & social combat,
//! lifepath generation, character legality auditing, and canonical walkthroughs (`satya-engine-character`).

pub mod character_audit;
pub mod economy_gear;
pub mod lifepath_catalog;
pub mod lifepath_economy;
pub mod lifepath_hobbies_events;
pub mod lifepath_specialties;
pub mod psyche_social;
pub mod skills_catalog;
pub mod skills_trees;
pub mod social_combat;
pub mod walkthroughs;

pub use character_audit::*;
pub use economy_gear::*;
pub use lifepath_catalog::*;
pub use lifepath_economy::*;
pub use lifepath_hobbies_events::*;
pub use psyche_social::*;
pub use skills_trees::*;
pub use social_combat::*;
pub use walkthroughs::*;

#[cfg(test)]
mod tests;
