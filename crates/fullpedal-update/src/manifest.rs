//! The release manifest: what the newest release is, where its packages are and what
//! changed in every release before it.

use std::collections::BTreeMap;

use anyhow::{Context, ensure};
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};

/// Published as `latest.json` with every release, signed as `latest.json.minisig`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Manifest {
    pub version: Version,
    pub date: String,
    /// The release's page.
    pub url: String,
    /// Packages the app can install itself, by [`platform`](crate::platform).
    #[serde(default)]
    pub assets: BTreeMap<String, Asset>,
    /// Release notes, newest first, up to and including `version`.
    #[serde(default)]
    pub releases: Vec<Release>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Lowercase hex.
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Release {
    pub version: Version,
    pub date: String,
    pub sections: Vec<Section>,
}

/// One kind of change, such as Added or Fixed, and its entries as Markdown.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Section {
    pub kind: String,
    pub items: Vec<String>,
}

impl Manifest {
    /// Parses `bytes` once `signature` checks out against one of `keys`. Nothing unsigned
    /// reaches the parser.
    pub fn verify(bytes: &[u8], signature: &str, keys: &[PublicKey]) -> anyhow::Result<Self> {
        let signature = Signature::decode(signature).context("reading the signature")?;
        ensure!(!keys.is_empty(), "this build has no update key");
        ensure!(
            keys.iter()
                .any(|key| key.verify(bytes, &signature, false).is_ok()),
            "the update manifest's signature doesn't match"
        );
        serde_json::from_slice(bytes).context("reading the update manifest")
    }

    pub fn is_newer_than(&self, current: &Version) -> bool {
        self.version > *current
    }

    /// The notes for every release after `current`, newest first.
    pub fn changes_since(&self, current: &Version) -> impl Iterator<Item = &Release> {
        self.releases
            .iter()
            .filter(move |r| r.version > *current && r.version <= self.version)
    }

    pub fn asset(&self, platform: &str) -> Option<&Asset> {
        self.assets.get(platform)
    }
}

/// Reads a minisign public key, either a whole `.pub` file or its key line.
pub fn public_key(text: &str) -> anyhow::Result<PublicKey> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("untrusted comment:"))
        .context("empty public key")?;
    PublicKey::from_base64(line).context("reading the public key")
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn manifest() -> Manifest {
        let release = |v: &str| Release {
            version: v.parse().unwrap(),
            date: "2026-12-20".into(),
            sections: vec![Section {
                kind: "Fixed".into(),
                items: vec![format!("Something in {v}")],
            }],
        };
        Manifest {
            version: "0.3.0".parse().unwrap(),
            date: "2026-12-20".into(),
            url: "https://example.com/v0.3.0".into(),
            assets: BTreeMap::from([(
                "macos".into(),
                Asset {
                    name: "FullPedal-0.3.0-macos.zip".into(),
                    url: "https://example.com/FullPedal-0.3.0-macos.zip".into(),
                    size: 3,
                    sha256: "00".into(),
                },
            )]),
            releases: vec![release("0.3.0"), release("0.2.1"), release("0.2.0")],
        }
    }

    fn sign(bytes: &[u8]) -> (PublicKey, String) {
        let pair = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519)
            .unwrap();
        let signature = minisign::sign(
            None,
            &pair.sk,
            Cursor::new(bytes),
            Some("latest.json"),
            None,
        )
        .unwrap();
        let key = public_key(&pair.pk.to_box().unwrap().to_string()).unwrap();
        (key, signature.to_string())
    }

    #[test]
    fn verifies_and_parses() {
        let bytes = serde_json::to_vec(&manifest()).unwrap();
        let (key, signature) = sign(&bytes);
        let parsed = Manifest::verify(&bytes, &signature, &[key]).unwrap();
        assert_eq!(parsed, manifest());
    }

    #[test]
    fn rejects_tampered_bytes() {
        let bytes = serde_json::to_vec(&manifest()).unwrap();
        let (key, signature) = sign(&bytes);
        let mut tampered = bytes.clone();
        let at = tampered.iter().position(|b| *b == b'3').unwrap();
        tampered[at] = b'9';
        assert!(Manifest::verify(&tampered, &signature, &[key]).is_err());
    }

    #[test]
    fn rejects_other_keys() {
        let bytes = serde_json::to_vec(&manifest()).unwrap();
        let (_, signature) = sign(&bytes);
        let (other, _) = sign(b"other");
        assert!(Manifest::verify(&bytes, &signature, &[other]).is_err());
        assert!(Manifest::verify(&bytes, &signature, &[]).is_err());
    }

    #[test]
    fn lists_changes_after_the_installed_version() {
        let m = manifest();
        let versions = |current: &str| {
            m.changes_since(&current.parse().unwrap())
                .map(|r| r.version.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(versions("0.2.0"), ["0.3.0", "0.2.1"]);
        assert_eq!(versions("0.1.0"), ["0.3.0", "0.2.1", "0.2.0"]);
        assert_eq!(versions("0.3.0"), Vec::<String>::new());
        assert!(m.is_newer_than(&"0.2.1".parse().unwrap()));
        assert!(!m.is_newer_than(&"0.3.0".parse().unwrap()));
    }

    #[test]
    fn ignores_fields_it_doesnt_know() {
        let mut value = serde_json::to_value(manifest()).unwrap();
        value["future"] = serde_json::json!({"anything": 1});
        let parsed: Manifest = serde_json::from_value(value).unwrap();
        assert_eq!(parsed, manifest());
    }
}
