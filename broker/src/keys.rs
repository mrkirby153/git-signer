use std::{collections::HashMap, io::Write};

use anyhow::{Context, Result, anyhow, bail};
use openpgp::{
    Cert, Packet,
    armor::Kind as ArmorKind,
    crypto::{KeyPair, Password},
    parse::Parse,
    policy::StandardPolicy,
    serialize::{
        SerializeInto,
        stream::{Armorer, Message, Signer},
    },
};
use sequoia_openpgp as openpgp;

pub struct Keyring {
    /// Signing-capable secret keys by uppercase hex fingerprint.
    keys: HashMap<String, KeyPair>,
    /// Armored public certificates, safe to hand to anyone verifying signatures.
    pub public: String,
}

pub struct Signature {
    pub armored: Vec<u8>,
    /// Fields gpg prints after `[GNUPG:] SIG_CREATED`.
    pub status: String,
}

impl Keyring {
    pub fn from_armored(armored: &[u8], passphrase: Option<&str>) -> Result<Self> {
        let policy = StandardPolicy::new();
        let mut keys = HashMap::new();
        let mut public = String::new();
        for cert in openpgp::cert::CertParser::from_bytes(armored).context("parse signing key")? {
            let cert: Cert = cert.context("parse signing key")?;
            public.push_str(&String::from_utf8(cert.armored().to_vec()?)?);
            let usable = cert
                .keys()
                .with_policy(&policy, None)
                .alive()
                .revoked(false)
                .for_signing()
                .secret();
            for ka in usable {
                let mut key = ka.key().clone();
                let fingerprint = key.fingerprint().to_hex();
                if key.secret().is_encrypted() {
                    let passphrase =
                        passphrase.ok_or_else(|| anyhow!("key {fingerprint} is encrypted"))?;
                    key = key
                        .decrypt_secret(&Password::from(passphrase))
                        .with_context(|| format!("decrypt key {fingerprint}"))?;
                }
                keys.insert(fingerprint, key.into_keypair()?);
            }
        }
        if keys.is_empty() {
            bail!("no usable secret signing keys were found");
        }
        Ok(Self { keys, public })
    }

    pub fn fingerprints(&self) -> impl Iterator<Item = &str> {
        self.keys.keys().map(String::as_str)
    }

    /// Finds the key whose fingerprint ends with `id`, a fingerprint or long key id.
    pub fn find(&self, id: &str) -> Option<(&str, &KeyPair)> {
        let mut matches = self.keys.iter().filter(|(fpr, _)| fpr.ends_with(id));
        let found = matches.next()?;
        matches
            .next()
            .is_none()
            .then_some((found.0.as_str(), found.1))
    }
}

pub fn sign_detached(keypair: KeyPair, payload: &[u8]) -> Result<Signature> {
    let mut armored = Vec::new();
    {
        let message = Message::new(&mut armored);
        let message = Armorer::new(message).kind(ArmorKind::Signature).build()?;
        let mut signer = Signer::new(message, keypair)?.detached().build()?;
        signer.write_all(payload)?;
        signer.finalize()?;
    }
    let status = status_line(&armored)?;
    Ok(Signature { armored, status })
}

fn status_line(armored: &[u8]) -> Result<String> {
    let Packet::Signature(sig) = Packet::from_bytes(armored)? else {
        bail!("signer produced a non-signature packet");
    };
    let created = sig
        .signature_creation_time()
        .ok_or_else(|| anyhow!("signature has no creation time"))?
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let issuer = sig
        .issuer_fingerprints()
        .next()
        .ok_or_else(|| anyhow!("signature has no issuer fingerprint"))?;
    Ok(format!(
        "D {} {} {:02x} {created} {}",
        u8::from(sig.pk_algo()),
        u8::from(sig.hash_algo()),
        u8::from(sig.typ()),
        issuer.to_hex(),
    ))
}
