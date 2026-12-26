//! Ballistics, ranged combat, explosives/arsenal, melee & Tactical Triad combat (`satya-engine-combat`).

pub mod ballistics;
pub(crate) mod ballistics_barriers;
pub(crate) mod ballistics_catalog;
pub mod combat;
pub mod combat_techniques;
pub mod explosives_and_arsenal;
pub mod martial_styles;
pub mod melee_damage;
pub mod melee_engagement;
pub mod ranged_combat;

pub use ballistics::*;
pub use combat::*;
pub use combat_techniques::*;
pub use explosives_and_arsenal::*;
pub use martial_styles::*;
pub use melee_damage::*;
pub use melee_engagement::*;
pub use ranged_combat::*;

#[cfg(test)]
mod tests;
