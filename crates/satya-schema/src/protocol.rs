//! Shared client-to-server and server-to-client HTTP REST & WebSocket protocol DTOs.
//!
//! Domain DTOs live in focused submodules (`dto_auth`, `dto_sessions`, `dto_combat_tracker`,
//! `dto_gm_vault`, `dto_ai_gm`, `dto_map_requests`) and are re-exported flatly here.

pub use crate::billing_dto::*;
pub use crate::campaigns_dto::*;
pub use crate::dto_ai_gm::*;
pub use crate::dto_auth::*;
pub use crate::dto_combat_tracker::*;
pub use crate::dto_gm_vault::*;
pub use crate::dto_map_requests::*;
pub use crate::dto_sessions::*;
pub use crate::tactical_map_dto::*;
pub use crate::world_clocks_dto::*;
