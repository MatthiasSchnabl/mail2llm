//! Resource limits for safe processing of untrusted mail input.

/// Maximum attachment payload extracted to disk (50 MiB).
pub const MAX_ATTACHMENT_BYTES: u64 = 50 * 1024 * 1024;
