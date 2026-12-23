//! Mots de passe de session, code de partage et chiffrement des fichiers
//! partagés. Aucun algorithme maison : Argon2id et XChaCha20-Poly1305.

use argon2::Argon2;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

use crate::journal::random_bytes;
use crate::{Error, Result};

pub type Key = [u8; 32];
const NONCE: usize = 24;

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn from_hex(s: &str) -> Option<Vec<u8>> {
    if !s.is_ascii() || !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Clé tirée d'un texte secret. Volontairement lent (Argon2id).
pub fn derive(secret: &str, salt: &[u8]) -> Result<Key> {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(secret.as_bytes(), salt, &mut key)
        .map_err(|_| Error::refused("Code ou mot de passe inutilisable."))?;
    Ok(key)
}

/// Empreinte à enregistrer : « sel$empreinte ».
pub fn hash(secret: &str) -> Result<String> {
    let salt = random_bytes::<16>();
    Ok(format!(
        "{}${}",
        to_hex(&salt),
        to_hex(&derive(secret, &salt)?)
    ))
}

pub fn verify(secret: &str, stored: &str) -> bool {
    let Some((salt, hash)) = stored.split_once('$') else {
        return false;
    };
    let (Some(salt), Some(hash)) = (from_hex(salt), from_hex(hash)) else {
        return false;
    };
    derive(secret, &salt).is_ok_and(|k| {
        // Comparaison en temps constant.
        hash.len() == k.len() && k.iter().zip(&hash).fold(0, |d, (a, b)| d | (a ^ b)) == 0
    })
}

/// Code lisible et impossible à deviner (80 bits) : « K7QF-92XM-PT4D-HW3C ».
/// Sans I, O, 0 ni 1, qui se confondent.
pub fn new_code() -> String {
    const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let raw: Vec<char> = random_bytes::<16>()
        .iter()
        .map(|b| char::from(LETTERS[usize::from(b % 32)]))
        .collect();
    raw.chunks(4)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-")
}

/// Le code tel qu'il a été tapé, sans espaces, tirets ni minuscules.
pub fn clean_code(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Chiffre `data`. `context` n'est pas secret, mais il est scellé avec : un
/// fichier déplacé ou renommé ne s'ouvre plus.
pub fn seal(key: &Key, context: &str, data: &[u8]) -> Result<Vec<u8>> {
    let nonce = random_bytes::<NONCE>();
    let cipher = XChaCha20Poly1305::new(&(*key).into());
    let sealed = cipher
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: data,
                aad: context.as_bytes(),
            },
        )
        .map_err(|_| Error::refused("Chiffrement impossible."))?;
    Ok([nonce.as_slice(), &sealed].concat())
}

/// `None` : mauvaise clé, fichier abîmé ou pas encore complet.
pub fn open(key: &Key, context: &str, sealed: &[u8]) -> Option<Vec<u8>> {
    let (nonce, data) = sealed.split_first_chunk::<NONCE>()?;
    XChaCha20Poly1305::new(&(*key).into())
        .decrypt(
            &XNonce::from(*nonce),
            Payload {
                msg: data,
                aad: context.as_bytes(),
            },
        )
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mot_de_passe() {
        let h = hash("été 2026").unwrap();
        assert!(verify("été 2026", &h));
        assert!(!verify("ete 2026", &h));
        assert!(!verify("", "") && !verify("x", "abc") && !verify("x", "zz$zz"));
        assert_ne!(h, hash("été 2026").unwrap(), "le sel change");
    }

    #[test]
    fn chiffrement() {
        let k = derive("code", b"0123456789abcdef").unwrap();
        let s = seal(&k, "a", b"bonjour").unwrap();
        assert_eq!(open(&k, "a", &s).unwrap(), b"bonjour");
        assert!(open(&k, "b", &s).is_none(), "autre contexte");
        assert!(open(&derive("Code", b"0123456789abcdef").unwrap(), "a", &s).is_none());
        for i in 0..s.len() {
            let mut bad = s.clone();
            bad[i] ^= 1;
            assert!(open(&k, "a", &bad).is_none(), "octet {i} modifié");
            assert!(open(&k, "a", &s[..i]).is_none(), "coupé à {i}");
        }
    }

    #[test]
    fn code_de_partage() {
        let c = new_code();
        assert_eq!(c.len(), 19);
        assert_eq!(clean_code(&c.to_lowercase()), c.replace('-', ""));
    }
}
