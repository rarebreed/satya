//! Shared deterministic hashing (`SplitMix64`, `FNV-1a`) and HTML escaping utilities.

/// Canonical 64-bit FNV-1a offset basis (`0xcbf29ce484222325`).
pub const FNV1A64_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;

/// Canonical 64-bit FNV-1a prime (`0x0100000001b3`).
pub const FNV1A64_PRIME: u64 = 0x0100_0000_01B3;

/// Advances a 64-bit FNV-1a hash by one 64-bit word or byte value.
#[must_use]
#[inline]
pub const fn fnv1a64_step(hash: u64, value: u64) -> u64 {
    (hash ^ value).wrapping_mul(FNV1A64_PRIME)
}

/// Computes the 64-bit FNV-1a digest of an arbitrary byte slice.
#[must_use]
#[inline]
pub fn fnv1a64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A64_OFFSET_BASIS;
    for &b in bytes {
        hash = fnv1a64_step(hash, u64::from(b));
    }
    hash
}

/// SplitMix64 avalanche finalizer (pure deterministic mixing, never used as RNG state alone).
#[must_use]
#[inline]
pub const fn splitmix64_mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Advances `state` by the golden-ratio Weyl increment and returns [`splitmix64_mix`].
#[inline]
pub fn splitmix64_step(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    splitmix64_mix(*state)
}

/// Escapes `&`, `<`, `>`, `"`, and `'` for safe HTML/SVG/XML text and attribute interpolation.
#[must_use]
pub fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}
