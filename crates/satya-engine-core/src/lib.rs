//! Core dice math, `2d20xN` cascade engines, shared primitives, characteristics,
//! task resolution, action economy, and stealth/awareness rules (`satya-engine-core`).

pub mod action_catalog_stealth;
pub mod action_economy;
pub mod characteristics;
pub mod contested_cascade;
pub mod dice_pools;
pub mod dice_probabilities;
pub mod primitives;
pub mod task_resolution;

pub use action_catalog_stealth::*;
pub use action_economy::*;
pub use characteristics::*;
pub use contested_cascade::*;
pub use dice_pools::{
    SARLE_BIMODAL_THRESHOLD, try_median_gated_bimodal_pmf, try_order_statistic_pmf,
};
pub use dice_probabilities::*;
pub use primitives::*;
pub use satya_schema::CodedEnum;
pub use task_resolution::*;

#[cfg(test)]
mod tests;
