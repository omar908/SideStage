//! Authenticate exact manifest bytes before trusting versions, URLs, or payload hashes.
use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
// Legacy updater URL contract: GitHub redirects this to omar908/SideStage.
// Published clients validate this exact path; do not change it as a branding edit.
pub const REPOSITORY: &str = "omar908/stage-manager-prototype";
pub const MAX_MANIFEST: usize = 16 * 1024;
pub const MAX_PAYLOAD: u64 = 128 * 1024 * 1024;
pub const TARGET: &str = "windows-x86_64";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema: u32,
    pub version: String,
    pub target: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}
#[derive(Clone, Debug)]
pub struct VerifiedRelease(Manifest);
impl VerifiedRelease {
    pub fn manifest(&self) -> &Manifest {
        &self.0
    }
}
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
// v0.1.0 pins this exact asset name. Publish a byte-identical legacy alias after renaming.
pub fn asset_url(version: &str) -> String {
    format!(
        "https://github.com/{REPOSITORY}/releases/download/v{version}/stage-manager-prototype.exe"
    )
}
pub fn public_key(encoded: &str) -> Result<VerifyingKey, String> {
    let bytes = STANDARD
        .decode(encoded.trim())
        .map_err(|_| "Invalid update public key")?;
    let array: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "Invalid update public key length")?;
    VerifyingKey::from_bytes(&array).map_err(|_| "Invalid update public key".into())
}
pub fn verify_manifest(
    bytes: &[u8],
    signature: &[u8],
    key: &VerifyingKey,
    current: &str,
) -> Result<Option<VerifiedRelease>, String> {
    if bytes.is_empty() || bytes.len() > MAX_MANIFEST || signature.len() > 1024 {
        return Err("Update metadata exceeds its size limit".into());
    }
    let sig = STANDARD
        .decode(
            std::str::from_utf8(signature)
                .map_err(|_| "Invalid update signature")?
                .trim(),
        )
        .map_err(|_| "Invalid update signature")?;
    let sig = Signature::from_slice(&sig).map_err(|_| "Invalid update signature length")?;
    key.verify_strict(bytes, &sig)
        .map_err(|_| "Update signature verification failed")?;
    let m: Manifest =
        serde_json::from_slice(bytes).map_err(|_| "Invalid signed update manifest")?;
    let version = semver::Version::parse(&m.version).map_err(|_| "Invalid update version")?;
    let current = semver::Version::parse(current).map_err(|_| "Invalid running version")?;
    if m.schema != 1
        || m.target != TARGET
        || !version.pre.is_empty()
        || !version.build.is_empty()
        || m.version != version.to_string()
        || m.url != asset_url(&m.version)
        || m.size == 0
        || m.size > MAX_PAYLOAD
        || m.sha256.len() != 64
        || !m
            .sha256
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err("Unsupported or unsafe signed update manifest".into());
    }
    if version <= current {
        return Ok(None);
    }
    Ok(Some(VerifiedRelease(m)))
}
pub fn hash_reader(mut reader: impl Read) -> Result<(u64, String), String> {
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > MAX_PAYLOAD {
            return Err("Update payload exceeds its size limit".into());
        }
        hash.update(&buf[..n]);
    }
    Ok((size, hex(&hash.finalize())))
}
pub fn verify_payload(release: &VerifiedRelease, reader: impl Read) -> Result<(), String> {
    let (size, hash) = hash_reader(reader)?;
    if size != release.0.size || hash != release.0.sha256 {
        return Err("Update payload size/hash verification failed".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    fn fixture(version: &str) -> (SigningKey, Manifest) {
        let key = SigningKey::from_bytes(&[7; 32]);
        let m = Manifest {
            schema: 1,
            version: version.into(),
            target: TARGET.into(),
            url: asset_url(version),
            size: 3,
            sha256: hex(&Sha256::digest(b"abc")),
        };
        (key, m)
    }
    fn sign(k: &SigningKey, m: &Manifest) -> (Vec<u8>, Vec<u8>) {
        let bytes = serde_json::to_vec(m).unwrap();
        let sig = STANDARD.encode(k.sign(&bytes).to_bytes()).into_bytes();
        (bytes, sig)
    }
    #[test]
    fn legacy_asset_url_remains_compatible_with_published_clients() {
        assert_eq!(asset_url("0.1.1"), "https://github.com/omar908/stage-manager-prototype/releases/download/v0.1.1/stage-manager-prototype.exe");
    }
    #[test]
    fn valid_signature_and_payload_are_required() {
        let (k, m) = fixture("0.2.0");
        let (b, s) = sign(&k, &m);
        let r = verify_manifest(&b, &s, &k.verifying_key(), "0.1.0")
            .unwrap()
            .unwrap();
        verify_payload(&r, &b"abc"[..]).unwrap();
        assert!(verify_payload(&r, &b"abd"[..]).is_err());
        assert!(verify_payload(&r, &b"ab"[..]).is_err());
        assert!(verify_payload(&r, &b"abcd"[..]).is_err());
    }
    #[test]
    fn rejects_tampering_wrong_keys_and_missing_signatures() {
        let (k, m) = fixture("0.2.0");
        let (mut b, s) = sign(&k, &m);
        b[0] ^= 1;
        assert!(verify_manifest(&b, &s, &k.verifying_key(), "0.1.0").is_err());
        let (b, s) = sign(&k, &m);
        assert!(verify_manifest(
            &b,
            &s,
            &SigningKey::from_bytes(&[8; 32]).verifying_key(),
            "0.1.0"
        )
        .is_err());
        assert!(verify_manifest(&b, b"", &k.verifying_key(), "0.1.0").is_err());
    }
    #[test]
    fn never_offers_downgrades_current_or_prereleases() {
        for version in ["0.0.9", "0.1.0", "0.2.0-beta.1", "0.2.0+build"] {
            let (k, m) = fixture(version);
            let (b, s) = sign(&k, &m);
            assert!(!matches!(
                verify_manifest(&b, &s, &k.verifying_key(), "0.1.0"),
                Ok(Some(_))
            ));
        }
    }
    #[test]
    fn rejects_unsafe_even_correctly_signed_metadata() {
        for case in 0..7 {
            let (k, mut m) = fixture("0.2.0");
            match case {
                0 => m.url = "https://example.com/payload.exe".into(),
                1 => m.url = m.url.replace("https:", "http:"),
                2 => m.target = "other".into(),
                3 => m.schema = 2,
                4 => m.size = MAX_PAYLOAD + 1,
                5 => m.size = 0,
                _ => m.sha256 = "../payload".into(),
            }
            let (b, s) = sign(&k, &m);
            assert!(verify_manifest(&b, &s, &k.verifying_key(), "0.1.0").is_err());
        }
    }
    #[test]
    fn rejects_oversized_metadata_and_malformed_keys() {
        let (k, _) = fixture("0.2.0");
        assert!(
            verify_manifest(&vec![0; MAX_MANIFEST + 1], b"", &k.verifying_key(), "0.1.0").is_err()
        );
        assert!(public_key("bad").is_err());
    }
}
