//! The signature of a new version, made on the author's own PC. GitHub alone is then not enough to put
//! a program on people's PCs: whoever gets into the account still does not have the key.
//!
//! `tools/signature.ps1` makes the key and signs. As long as `assets/update-key.txt` holds no key,
//! versions are not signed and nothing is checked here.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use windows::Win32::Security::Cryptography::{
    BCryptDestroyKey, BCryptImportKeyPair, BCryptVerifySignature, BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_FLAGS,
    BCRYPT_KEY_HANDLE,
};

/// The public key, as Windows writes it (an ECDSA P-256 `BCRYPT_ECCPUBLIC_BLOB`), in base64.
const KEY: &str = include_str!("../assets/update-key.txt");

fn key() -> String {
    // Only builds for trying things out may be given another.
    let other = std::env::var("BBROWSER_UPDATE_KEY").ok().filter(|_| cfg!(debug_assertions));
    other.as_deref().unwrap_or(KEY).trim().to_string()
}

/// Whether new versions must be signed.
pub fn is_required() -> bool {
    !key().is_empty()
}

/// What is signed: the version goes with the program, or an old one with a known flaw could be passed
/// off as new.
fn message(version: &str, sha256: &str) -> String {
    format!("bBrowser {} {}", version.trim_start_matches('v'), sha256.to_ascii_lowercase())
}

/// Whether `signature` (base64) was made with the key for this version of the program.
pub fn is_valid(version: &str, sha256: &str, signature: &str) -> bool {
    let digest = crate::update::sha256(message(version, sha256).as_bytes());
    let (Some(digest), Ok(key), Ok(signature)) = (digest, STANDARD.decode(key()), STANDARD.decode(signature.trim())) else { return false };
    let digest: Vec<u8> = (0..digest.len() / 2).filter_map(|i| u8::from_str_radix(&digest[2 * i..2 * i + 2], 16).ok()).collect();
    let mut handle = BCRYPT_KEY_HANDLE::default();
    unsafe {
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut handle, &key, 0).is_err() {
            return false;
        }
        let valid = BCryptVerifySignature(handle, None, &digest, &signature, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(handle);
        valid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made by `tools/signature.ps1 -Essai`, with a key that was thrown away.
    const TEST: &str = include_str!("../assets/update-key-test.txt");

    #[test]
    fn only_the_signed_version_of_the_signed_program_passes() {
        let lines: Vec<&str> = TEST.lines().collect();
        let sha = "ab".repeat(32);
        std::env::set_var("BBROWSER_UPDATE_KEY", lines[0]);
        assert!(is_required());
        assert!(is_valid("v1.2.3", &sha, lines[1]));
        assert!(is_valid("1.2.3", &sha.to_uppercase(), lines[1]));
        assert!(!is_valid("1.2.4", &sha, lines[1]));
        assert!(!is_valid("1.2.3", &"ac".repeat(32), lines[1]));
        assert!(!is_valid("1.2.3", &sha, ""));
        std::env::set_var("BBROWSER_UPDATE_KEY", "");
        assert!(!is_valid("1.2.3", &sha, lines[1]));
        std::env::remove_var("BBROWSER_UPDATE_KEY");
    }
}
