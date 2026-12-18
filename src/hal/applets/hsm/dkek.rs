//! Import OpenSC sc-hsm-tool DKEK shares. Only the decrypted share goes to the card.
use super::{Apdu, PFError, error, open, validate_pin, verify_command};
use crate::hal::transport::pcsc::selected_pico_all_serial;
use aes::Aes256;
use cbc::cipher::{BlockModeDecrypt, KeyIvInit, block_padding::Pkcs7};
use md5::{Digest, Md5};
use std::{fs::File, io::Read, path::Path};
use zeroize::{Zeroize, Zeroizing};

const MAGIC: &[u8; 8] = b"Salted__";
const FILE_SIZE: usize = 64;
const ROUNDS: usize = 10_000_000;
const INVALID_FILE: &str = "Select a 64-byte OpenSC DKEK share file (.pbe).";
const DECRYPT_FAILED: &str = "Could not decrypt the DKEK share. Check the file and its password.";

pub(crate) fn send(pin: &[u8], share: &[u8], serial: &str) -> Result<Vec<u8>, PFError> {
    let session = open()?;
    // Discovery cannot change the selected reader while the session holds its lock.
    exchange(
        pin,
        share,
        serial,
        selected_pico_all_serial().as_deref(),
        |cmd| session.transceive_full(cmd),
    )
}

fn exchange(
    pin: &[u8],
    share: &[u8],
    serial: &str,
    selected: Option<&str>,
    mut transmit: impl FnMut(&Apdu) -> Result<Vec<u8>, PFError>,
) -> Result<Vec<u8>, PFError> {
    if selected != Some(serial) {
        return Err(error("Device changed. Refresh and try again."));
    }
    if !share.is_empty() {
        if share.len() != 32 {
            return Err(error("A DKEK share must contain exactly 32 bytes"));
        }
        transmit(&verify_command(pin, 0x81)?)?;
    }
    transmit(&Apdu::read(0x80, 0x52, 0, 0, share))
}

/// Empty input queries status. An encrypted file must never be truncated to a raw share.
pub(crate) fn raw_share(input: &str) -> Result<Zeroizing<Vec<u8>>, PFError> {
    let hex = Zeroizing::new(input.split_whitespace().collect::<String>());
    if hex.is_empty() {
        return Ok(Zeroizing::new(Vec::new()));
    }
    if hex.len() == FILE_SIZE * 2 {
        return Err(error("Use Import .pbe for encrypted OpenSC shares."));
    }
    if hex.len() != 64 {
        return Err(error("A DKEK share must contain exactly 32 bytes"));
    }
    let mut share = Zeroizing::new(vec![0; 32]);
    hex::decode_to_slice(hex.as_bytes(), &mut share).map_err(|_| error("Invalid hex input"))?;
    Ok(share)
}

pub(crate) struct EncryptedShare([u8; FILE_SIZE]);

impl EncryptedShare {
    fn parse(data: [u8; FILE_SIZE]) -> Result<Self, PFError> {
        if !data.starts_with(MAGIC) {
            return Err(error(INVALID_FILE));
        }
        Ok(Self(data))
    }

    /// Bound reads even when the selected file changes after the metadata check.
    pub(crate) fn read(path: &Path) -> Result<Self, PFError> {
        let mut file = File::open(path).map_err(|_| error("Could not open this file."))?;
        let meta = file
            .metadata()
            .map_err(|_| error("Could not read file information."))?;
        if !meta.is_file() || meta.len() != FILE_SIZE as u64 {
            return Err(error(INVALID_FILE));
        }
        let mut data = [0; FILE_SIZE];
        file.read_exact(&mut data)
            .map_err(|_| error("Could not read this file."))?;
        if file
            .read(&mut [0])
            .map_err(|_| error("Could not read this file."))?
            != 0
        {
            return Err(error(INVALID_FILE));
        }
        Self::parse(data)
    }

    pub(crate) fn from_hex(input: &str) -> Result<Self, PFError> {
        let mut data = [0; FILE_SIZE];
        hex::decode_to_slice(input.split_whitespace().collect::<String>(), &mut data)
            .map_err(|_| error(INVALID_FILE))?;
        Self::parse(data)
    }

    pub(crate) fn encrypted_hex(&self) -> String {
        hex::encode_upper(self.0)
    }

    pub(crate) fn import(
        &self,
        pin: &[u8],
        password: &[u8],
        serial: &str,
    ) -> Result<Vec<u8>, PFError> {
        validate_pin(pin)?;
        let share = self.decrypt(password, ROUNDS)?;
        send(pin, &share, serial)
    }

    // sc-hsm-tool uses OpenSSL EVP_BytesToKey with MD5 for this legacy format.
    // Each block hashes the previous block (if any), password and eight salt bytes,
    // then rehashes the digest alone. The first 32 bytes are the key, the rest the IV.
    fn decrypt(&self, password: &[u8], rounds: usize) -> Result<Zeroizing<Vec<u8>>, PFError> {
        if password.is_empty() {
            return Err(error("Enter the OpenSC file password."));
        }
        let mut material = Zeroizing::new([0u8; 48]);
        for offset in [0, 16, 32] {
            let mut hash = Md5::new();
            if offset != 0 {
                hash.update(&material[offset - 16..offset]);
            }
            hash.update(password);
            hash.update(&self.0[8..16]);
            let mut block = hash.finalize();
            for _ in 1..rounds {
                block = Md5::digest(block);
            }
            material[offset..offset + 16].copy_from_slice(&block);
            block[..].zeroize();
        }

        // This format has no MAC. Check both PKCS#7 padding and exact plaintext size.
        let (key, iv) = material.split_at(32);
        let mut share = Zeroizing::new(self.0[16..].to_vec());
        let plaintext = cbc::Decryptor::<Aes256>::new_from_slices(key, iv)
            .map_err(|_| error(DECRYPT_FAILED))?
            .decrypt_padded::<Pkcs7>(&mut share)
            .map_err(|_| error(DECRYPT_FAILED))?;
        if plaintext.len() != 32 {
            return Err(error(DECRYPT_FAILED));
        }
        share.truncate(32);
        Ok(share)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic fixtures generated independently with OpenSSL EVP_BytesToKey
    // and EVP_EncryptInit_ex, salt "PicoTest", plaintext bytes 0..32.
    const PASSWORD: &[u8] = b" Demo fixture! ";
    const OPENSC: &str = "53616c7465645f5f5069636f5465737477bbeba070bdc2b19e63d44c12a01215\
                          86ece5f64d0e8787f6ee27394559e54d84552323c52bd96974fe1a3c8124dcee";

    #[test]
    fn opensc_file_and_hex_match_at_full_iteration_count() {
        let path = std::env::temp_dir().join(format!("picoforge-{}.pbe", rand::random::<u64>()));
        let mut file = File::create_new(&path).unwrap();
        std::io::Write::write_all(&mut file, &hex::decode(OPENSC).unwrap()).unwrap();
        drop(file);
        let loaded = EncryptedShare::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        let hex = loaded.encrypted_hex();
        assert_eq!(hex, OPENSC.to_uppercase());
        let pasted =
            EncryptedShare::from_hex(&format!(" {}\n{} ", &hex[..32], &hex[32..])).unwrap();
        let share = pasted.decrypt(PASSWORD, ROUNDS).unwrap();
        assert_eq!(share.as_slice(), (0u8..32).collect::<Vec<_>>());
        let mut commands = Vec::new();
        let result = exchange(b"test01", &share, "A", Some("A"), |cmd| {
            commands.push(cmd.encode());
            Ok(vec![1, 0])
        })
        .unwrap();
        assert_eq!(result, [1, 0]);
        assert_eq!(commands.len(), 2);
        assert_eq!(commands[0], b"\x00\x20\x00\x81\x06test01");
        assert_eq!(&commands[1][..5], &[0x80, 0x52, 0, 0, 32]);
        assert_eq!(&commands[1][5..37], share.as_slice());
        assert_eq!(&commands[1][37..], &[0]);
    }

    #[test]
    fn status_skips_pin_and_import_stops_on_device_change_or_failed_pin() {
        let status = exchange(b"", &[], "A", Some("A"), |cmd| Ok(cmd.encode())).unwrap();
        assert_eq!(status, [0x80, 0x52, 0, 0, 0]);
        for selected in [None, Some("B")] {
            assert!(
                exchange(b"test01", &[0; 32], "A", selected, |_| panic!(
                    "wrong device"
                ))
                .is_err()
            );
        }
        assert!(
            exchange(b"test01", &[0; 64], "A", Some("A"), |_| panic!(
                "bad length"
            ))
            .is_err()
        );
        assert!(exchange(b"", &[0; 32], "A", Some("A"), |_| panic!("missing PIN")).is_err());
        let mut calls = 0;
        let result = exchange(b"test01", &[0; 32], "A", Some("A"), |cmd| {
            calls += 1;
            assert_eq!(cmd.ins, 0x20);
            Err(error("PIN rejected"))
        });
        assert!(result.is_err());
        assert_eq!(calls, 1);
    }

    #[test]
    fn reject_bad_password_padding_and_plaintext_length() {
        // Short iteration count for error cases only, including a properly padded
        // 33-byte plaintext that occupies the same number of ciphertext blocks.
        let mut data = EncryptedShare::from_hex(
            "53616c7465645f5f5069636f54657374a6b9e990dd6ee0380ff5ac9bc2a55a75\
             962be1aed0334073c16a8ebe9af4f27f42fed6ebff0f560c2ccb593cc7dc8a6b",
        )
        .unwrap();
        assert!(data.decrypt(PASSWORD, 2).is_ok());
        assert!(data.decrypt(b"", 2).is_err());
        assert!(data.decrypt(b"Demo fixture!", 2).is_err());
        data.0[47] ^= 1;
        assert!(data.decrypt(PASSWORD, 2).is_err());
        let oversized = EncryptedShare::from_hex(
            "53616c7465645f5f5069636f54657374a6b9e990dd6ee0380ff5ac9bc2a55a75\
             962be1aed0334073c16a8ebe9af4f27f4a6d99650adcef68a05d61a2a5e2e390",
        )
        .unwrap();
        assert!(oversized.decrypt(PASSWORD, 2).is_err());
    }

    #[test]
    fn reject_non_files_malformed_and_trailing_data() {
        assert!(EncryptedShare::read(&std::env::temp_dir()).is_err());
        let path = std::env::temp_dir().join(format!("picoforge-{}.pbe", rand::random::<u64>()));
        File::create_new(&path).unwrap();
        let mut data = hex::decode(OPENSC).unwrap();
        for size in [0, 32, 63, 65, 4096] {
            let mut invalid = data.clone();
            invalid.resize(size, 0);
            std::fs::write(&path, &invalid).unwrap();
            assert!(EncryptedShare::read(&path).is_err());
            assert!(EncryptedShare::from_hex(&hex::encode(invalid)).is_err());
        }
        data[0] ^= 1;
        std::fs::write(&path, data).unwrap();
        assert!(EncryptedShare::read(&path).is_err());
        std::fs::remove_file(path).unwrap();
        assert!(EncryptedShare::from_hex(&"zz".repeat(64)).is_err());
        assert!(EncryptedShare::from_hex(&"00".repeat(64)).is_err());
    }

    #[test]
    fn raw_and_status_inputs_remain_distinct_from_encrypted_files() {
        assert!(raw_share("  \n").unwrap().is_empty());
        assert_eq!(
            raw_share(&"A5 ".repeat(32)).unwrap().as_slice(),
            &[0xA5; 32]
        );
        for invalid in [OPENSC, &"ab".repeat(31), &"ab".repeat(33), &"gg".repeat(32)] {
            assert!(raw_share(invalid).is_err());
        }
    }
}
