//! Named constants for the memory module.

/// Display ceiling for a single process memory value (1 TiB). Bogus/overflowing
/// process memory values are clamped to this instead of substituting total RAM.
pub const MAX_DISPLAY_RAM_BYTES: u64 = 1_u64 << 40;
