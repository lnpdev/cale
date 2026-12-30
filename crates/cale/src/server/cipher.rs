//! Encrypts secrets before they go in the database.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

use anyhow::{Context, anyhow};
use chacha20poly1305::{
    Key, XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit},
};

const NONCE_SIZE: usize = 24;

pub struct Cipher(XChaCha20Poly1305);

impl Cipher {
    /// The key is in its own file, so a leaked database does not leak the secrets.
    /// It is created on the first start.
    pub fn open(data_dir: &Path) -> anyhow::Result<Self> {
        let path = data_dir.join("secret.key");
        let key: [u8; 32] = match fs::read(&path) {
            Ok(key) => key
                .try_into()
                .map_err(|_| anyhow!("{} is not a valid key", path.display()))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                create_key(&path).with_context(|| format!("failed to create {}", path.display()))?
            }
            Err(error) => {
                return Err(error).with_context(|| format!("failed to read {}", path.display()));
            }
        };
        Ok(Self(XChaCha20Poly1305::new(&Key::from(key))))
    }

    /// The result starts with the nonce, which is random and not secret.
    pub fn encrypt(&self, text: &str) -> anyhow::Result<Vec<u8>> {
        let mut nonce = [0u8; NONCE_SIZE];
        getrandom::fill(&mut nonce)?;
        let encrypted = self
            .0
            .encrypt(&XNonce::from(nonce), text.as_bytes())
            .map_err(|_| anyhow!("failed to encrypt"))?;
        Ok([nonce.as_slice(), &encrypted].concat())
    }

    /// Returns `None` when the data is damaged or was encrypted with another key.
    pub fn decrypt(&self, data: &[u8]) -> Option<String> {
        let (nonce, encrypted) = data.split_first_chunk::<NONCE_SIZE>()?;
        let text = self.0.decrypt(&XNonce::from(*nonce), encrypted).ok()?;
        String::from_utf8(text).ok()
    }
}

fn create_key(path: &Path) -> anyhow::Result<[u8; 32]> {
    let mut key = [0u8; 32];
    getrandom::fill(&mut key)?;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?
        .write_all(&key)?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decrypts_only_with_the_same_key() {
        let cipher = |key: u8| Cipher(XChaCha20Poly1305::new(&Key::from([key; 32])));
        let data = cipher(1).encrypt("PASSWORD=secret").unwrap();

        assert_eq!(cipher(1).decrypt(&data).as_deref(), Some("PASSWORD=secret"));
        assert_eq!(cipher(2).decrypt(&data), None);
    }
}
