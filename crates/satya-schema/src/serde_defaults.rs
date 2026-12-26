//! Shared `#[serde(default = "...")]` helper functions for `satya-schema`.

use crate::events::MessageVisibility;

pub(crate) const fn default_true() -> bool {
    true
}

pub(crate) const fn default_one_i32() -> i32 {
    1
}

pub(crate) const fn default_three_usize() -> usize {
    3
}

pub(crate) const fn default_five_i32() -> i32 {
    5
}

pub(crate) const fn default_ten_i32() -> i32 {
    10
}

pub(crate) const fn default_public_visibility() -> MessageVisibility {
    MessageVisibility::Public
}
