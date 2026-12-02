use sha2::{Digest, Sha256};

pub const HEADER_ADMIN_DEVICE: &str = "x-tetra-device";
pub const HEADER_ADMIN_TIMESTAMP: &str = "x-tetra-timestamp";
pub const HEADER_ADMIN_NONCE: &str = "x-tetra-nonce";
pub const HEADER_ADMIN_SIGNATURE: &str = "x-tetra-signature";
pub const ADMIN_MAX_SKEW_SECS: i64 = 30;

/// Lowercase SHA-256 hex digest of arbitrary bytes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Canonical byte payload signed by `TetraAdmin` and verified by `tetra-server`.
/// Format: `{METHOD}\n{PATH}\n{TIMESTAMP}\n{NONCE}\n{SHA256_HEX(BODY)}`
pub fn admin_canonical_message(
    method: &str,
    path: &str,
    timestamp_secs: i64,
    nonce: &str,
    body: &[u8],
) -> Vec<u8> {
    let body_hash = sha256_hex(body);
    format!(
        "{}\n{}\n{}\n{}\n{}",
        method.to_ascii_uppercase(),
        path,
        timestamp_secs,
        nonce,
        body_hash
    )
    .into_bytes()
}
