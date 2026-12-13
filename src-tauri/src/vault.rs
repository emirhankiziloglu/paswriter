//! Encrypted vault file.
//!
//! Layout (all integers little endian):
//! ```text
//! magic "PWV1" | version u16 | m_kib u32 | t u32 | p u32 | salt[16]
//! | wrap_nonce[24] | wrapped_dek[48]            (AAD = magic..salt)
//! | data_nonce[24] | ciphertext...              (AAD = magic..data_nonce)
//! ```
//! A random 256-bit data key (DEK) encrypts the payload with XChaCha20-Poly1305.
//! The DEK is wrapped by a key derived from the master password with Argon2id,
//! and can optionally also be wrapped with Windows DPAPI for quick unlock.

use crate::error::{AppError, AppResult};
use crate::model::VaultData;
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use zeroize::{Zeroize, Zeroizing};

const MAGIC: &[u8; 4] = b"PWV1";
const VERSION: u16 = 1;
const PREFIX_LEN: usize = 4 + 2 + 12 + 16; // magic..salt
const HEADER_LEN: usize = PREFIX_LEN + 24 + 48 + 24;

/// Default Argon2id cost: 64 MiB, 3 passes, 1 lane.
pub const DEFAULT_KDF: KdfParams = KdfParams { m_kib: 64 * 1024, t: 3, p: 1 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KdfParams {
    pub m_kib: u32,
    pub t: u32,
    pub p: u32,
}

impl KdfParams {
    fn validate(&self) -> AppResult<()> {
        // Bound untrusted header values before allocating memory.
        let ok = (8 * 1024..=1024 * 1024).contains(&self.m_kib)
            && (1..=20).contains(&self.t)
            && (1..=16).contains(&self.p);
        if ok {
            Ok(())
        } else {
            Err(AppError::Corrupt("geçersiz KDF parametreleri".into()))
        }
    }
}

pub type Key = Zeroizing<[u8; 32]>;

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("OS RNG unavailable");
    b
}

pub fn derive_key(password: &str, salt: &[u8; 16], kdf: KdfParams) -> AppResult<Key> {
    kdf.validate()?;
    let params = Params::new(kdf.m_kib, kdf.t, kdf.p, Some(32))
        .map_err(|e| AppError::Crypto(e.to_string()))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; 32]);
    argon
        .hash_password_into(password.as_bytes(), salt, out.as_mut())
        .map_err(|e| AppError::Crypto(e.to_string()))?;
    Ok(out)
}

fn seal(key: &[u8; 32], nonce: &[u8; 24], msg: &[u8], aad: &[u8]) -> AppResult<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|e| AppError::Crypto(e.to_string()))?;
    cipher
        .encrypt(XNonce::from_slice(nonce), Payload { msg, aad })
        .map_err(|_| AppError::Crypto("şifreleme başarısız".into()))
}

fn open(key: &[u8; 32], nonce: &[u8; 24], ct: &[u8], aad: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).ok()?;
    cipher
        .decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad })
        .ok()
        .map(Zeroizing::new)
}

/// Parsed, still-encrypted vault file.
#[derive(Clone)]
pub struct Envelope {
    pub kdf: KdfParams,
    pub salt: [u8; 16],
    pub wrap_nonce: [u8; 24],
    pub wrapped_dek: [u8; 48],
    pub data_nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

impl Envelope {
    fn prefix(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(PREFIX_LEN);
        v.extend_from_slice(MAGIC);
        v.extend_from_slice(&VERSION.to_le_bytes());
        v.extend_from_slice(&self.kdf.m_kib.to_le_bytes());
        v.extend_from_slice(&self.kdf.t.to_le_bytes());
        v.extend_from_slice(&self.kdf.p.to_le_bytes());
        v.extend_from_slice(&self.salt);
        v
    }

    fn header(&self) -> Vec<u8> {
        let mut v = self.prefix();
        v.extend_from_slice(&self.wrap_nonce);
        v.extend_from_slice(&self.wrapped_dek);
        v.extend_from_slice(&self.data_nonce);
        v
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v = self.header();
        v.extend_from_slice(&self.ciphertext);
        v
    }

    pub fn parse(bytes: &[u8]) -> AppResult<Self> {
        if bytes.len() < HEADER_LEN + 16 || &bytes[0..4] != MAGIC {
            return Err(AppError::Corrupt("kasa dosyası tanınmadı".into()));
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != VERSION {
            return Err(AppError::Corrupt(format!("desteklenmeyen kasa sürümü {version}")));
        }
        let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let kdf = KdfParams { m_kib: u32_at(6), t: u32_at(10), p: u32_at(14) };
        kdf.validate()?;
        let mut o = 18;
        let mut take = |n: usize| {
            let s = &bytes[o..o + n];
            o += n;
            s
        };
        let salt: [u8; 16] = take(16).try_into().unwrap();
        let wrap_nonce: [u8; 24] = take(24).try_into().unwrap();
        let wrapped_dek: [u8; 48] = take(48).try_into().unwrap();
        let data_nonce: [u8; 24] = take(24).try_into().unwrap();
        Ok(Self { kdf, salt, wrap_nonce, wrapped_dek, data_nonce, ciphertext: bytes[HEADER_LEN..].to_vec() })
    }

    /// Unwraps the data key with the master password. `None` = wrong password.
    pub fn unwrap_dek(&self, password: &str) -> AppResult<Option<Key>> {
        let kek = derive_key(password, &self.salt, self.kdf)?;
        Ok(open(&kek, &self.wrap_nonce, &self.wrapped_dek, &self.prefix()).map(|mut v| {
            let mut k = Zeroizing::new([0u8; 32]);
            k.copy_from_slice(&v[..32]);
            v.zeroize();
            k
        }))
    }

    pub fn decrypt(&self, dek: &[u8; 32]) -> AppResult<VaultData> {
        let plain = open(dek, &self.data_nonce, &self.ciphertext, &self.header())
            .ok_or_else(|| AppError::Corrupt("kasa verisi doğrulanamadı".into()))?;
        serde_json::from_slice(&plain).map_err(|e| AppError::Corrupt(e.to_string()))
    }

    /// Creates a brand new envelope: new salt, new DEK.
    pub fn create(password: &str, kdf: KdfParams) -> AppResult<(Self, Key)> {
        let dek = Zeroizing::new(random_bytes::<32>());
        let mut env = Self {
            kdf,
            salt: random_bytes(),
            wrap_nonce: [0; 24],
            wrapped_dek: [0; 48],
            data_nonce: [0; 24],
            ciphertext: Vec::new(),
        };
        env.rewrap(password, &dek)?;
        Ok((env, dek))
    }

    /// Re-wraps the DEK under a (new) password with a fresh salt.
    pub fn rewrap(&mut self, password: &str, dek: &[u8; 32]) -> AppResult<()> {
        self.salt = random_bytes();
        self.wrap_nonce = random_bytes();
        let kek = derive_key(password, &self.salt, self.kdf)?;
        let wrapped = seal(&kek, &self.wrap_nonce, dek, &self.prefix())?;
        self.wrapped_dek.copy_from_slice(&wrapped);
        Ok(())
    }

    pub fn encrypt(&mut self, dek: &[u8; 32], data: &VaultData) -> AppResult<()> {
        let plain = Zeroizing::new(serde_json::to_vec(data).map_err(|e| AppError::Other(e.to_string()))?);
        self.data_nonce = random_bytes();
        self.ciphertext = seal(dek, &self.data_nonce, &plain, &self.header())?;
        Ok(())
    }
}

/// Vault folder. Order: `PASSWRITER_DATA_DIR` env var, portable mode (a `portable`
/// file next to the exe keeps data in `<exe dir>\data`), then `%APPDATA%\PassWriter`.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("PASSWRITER_DATA_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        if exe_dir.join("portable").exists() {
            return exe_dir.join("data");
        }
    }
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("PassWriter")
}

pub fn vault_path() -> PathBuf {
    data_dir().join("vault.pwv")
}

pub fn quick_path() -> PathBuf {
    data_dir().join("quick.bin")
}

fn bak_path(p: &Path) -> PathBuf {
    p.with_extension("pwv.bak")
}

pub struct Opened {
    pub env: Envelope,
    pub dek: Key,
    pub data: VaultData,
    pub recovered: bool,
}

fn try_open(file: &Path, key: &dyn Fn(&Envelope) -> AppResult<Option<Key>>) -> AppResult<Opened> {
    let env = Envelope::parse(&fs::read(file)?)?;
    let dek = key(&env)?.ok_or(AppError::WrongPassword)?;
    let data = env.decrypt(&dek)?;
    Ok(Opened { env, dek, data, recovered: false })
}

/// Opens the vault. If the live file is unreadable or fails authentication, the `.bak`
/// copy is tried with the same key; a wrong password is never "recovered" from backup.
pub fn open_vault(path: &Path, key: &dyn Fn(&Envelope) -> AppResult<Option<Key>>) -> AppResult<Opened> {
    match try_open(path, key) {
        Ok(o) => Ok(o),
        Err(primary) => {
            // Also covers a damaged wrapped key (it looks like a wrong password). The backup
            // always carries the current password (see `sync_backup`), so opening it proves
            // the key is right and the live file is the broken one.
            let bak = bak_path(path);
            if !bak.exists() {
                return Err(primary);
            }
            let mut o = try_open(&bak, key).map_err(|_| primary)?;
            o.recovered = true;
            // Keep the damaged file for inspection, then restore the healthy copy without
            // overwriting the good backup with the bad file.
            if path.exists() {
                let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                let _ = fs::copy(path, path.with_extension(format!("pwv.corrupt-{stamp}")));
            }
            write_atomic_opts(path, &o.env.to_bytes(), false)?;
            Ok(o)
        }
    }
}

/// Makes the backup identical to the live file (after a master password change, so the
/// old password cannot open the previous copy).
pub fn sync_backup(path: &Path) -> AppResult<()> {
    fs::copy(path, bak_path(path))?;
    Ok(())
}

/// Atomic write: temp file + flush + rename, keeping the previous file as `.bak`.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> AppResult<()> {
    write_atomic_opts(path, bytes, true)
}

fn write_atomic_opts(path: &Path, bytes: &[u8], backup: bool) -> AppResult<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("pwv.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    // Validate what we wrote before replacing the live file.
    Envelope::parse(&fs::read(&tmp)?)?;
    if backup && path.exists() {
        let _ = fs::copy(path, bak_path(path));
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAST: KdfParams = KdfParams { m_kib: 8 * 1024, t: 1, p: 1 };

    #[test]
    fn roundtrip_and_wrong_password() {
        let (mut env, dek) = Envelope::create("doğru şifre", FAST).unwrap();
        let mut data = VaultData::default();
        data.entries.push(crate::model::Entry { title: "x".into(), ..Default::default() });
        env.encrypt(&dek, &data).unwrap();
        let parsed = Envelope::parse(&env.to_bytes()).unwrap();
        assert!(parsed.unwrap_dek("yanlış").unwrap().is_none());
        let k = parsed.unwrap_dek("doğru şifre").unwrap().unwrap();
        assert_eq!(parsed.decrypt(&k).unwrap().entries[0].title, "x");
    }

    #[test]
    fn tamper_detected() {
        let (mut env, dek) = Envelope::create("pw", FAST).unwrap();
        env.encrypt(&dek, &VaultData::default()).unwrap();
        let mut bytes = env.to_bytes();
        let n = bytes.len();
        bytes[n - 1] ^= 1;
        let parsed = Envelope::parse(&bytes).unwrap();
        assert!(parsed.decrypt(&dek).is_err());
        // Header tamper (KDF t) breaks the data AAD too.
        let mut bytes = env.to_bytes();
        bytes[10] = 2;
        let parsed = Envelope::parse(&bytes).unwrap();
        assert!(parsed.decrypt(&dek).is_err());
    }

    #[test]
    fn corrupt_payload_recovers_from_backup_without_clobbering_it() {
        let dir = std::env::temp_dir().join(format!("pw-test-{}", random_bytes::<4>().iter().map(|b| format!("{b:02x}")).collect::<String>()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("vault.pwv");
        let (mut env, dek) = Envelope::create("pw", FAST).unwrap();
        let mut data = VaultData::default();
        data.entries.push(crate::model::Entry { title: "eski".into(), ..Default::default() });
        env.encrypt(&dek, &data).unwrap();
        write_atomic(&path, &env.to_bytes()).unwrap();
        data.entries[0].title = "yeni".into();
        env.encrypt(&dek, &data).unwrap();
        write_atomic(&path, &env.to_bytes()).unwrap(); // previous copy is now .bak
        // Damage the ciphertext of the live file (header still parses).
        let mut bytes = fs::read(&path).unwrap();
        let n = bytes.len();
        bytes[n - 5] ^= 0xff;
        fs::write(&path, &bytes).unwrap();

        assert!(matches!(open_vault(&path, &|e| e.unwrap_dek("yanlış")), Err(AppError::WrongPassword)));
        assert!(path.exists(), "a wrong password must not touch the files");
        let o = open_vault(&path, &|e| e.unwrap_dek("pw")).unwrap();
        assert!(o.recovered);
        assert_eq!(o.data.entries[0].title, "eski");
        // Backup still intact and live file restored.
        assert!(!open_vault(&bak_path(&path), &|e| e.unwrap_dek("pw")).unwrap().recovered);
        assert!(!open_vault(&path, &|e| e.unwrap_dek("pw")).unwrap().recovered);
        let corrupt_copies = fs::read_dir(&dir).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains("corrupt")).count();
        assert_eq!(corrupt_copies, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn damaged_wrapped_key_recovers_from_backup() {
        let dir = std::env::temp_dir().join(format!("pw-test-{}", random_bytes::<4>().iter().map(|b| format!("{b:02x}")).collect::<String>()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("vault.pwv");
        let (mut env, dek) = Envelope::create("pw", FAST).unwrap();
        env.encrypt(&dek, &VaultData::default()).unwrap();
        write_atomic(&path, &env.to_bytes()).unwrap();
        write_atomic(&path, &env.to_bytes()).unwrap();
        let mut bytes = fs::read(&path).unwrap();
        bytes[PREFIX_LEN + 24 + 3] ^= 0xff; // inside wrapped_dek
        fs::write(&path, &bytes).unwrap();
        assert!(open_vault(&path, &|e| e.unwrap_dek("pw")).unwrap().recovered);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rewrap_keeps_data() {
        let (mut env, dek) = Envelope::create("eski", FAST).unwrap();
        env.encrypt(&dek, &VaultData::default()).unwrap();
        env.rewrap("yeni", &dek).unwrap();
        env.encrypt(&dek, &VaultData::default()).unwrap();
        let p = Envelope::parse(&env.to_bytes()).unwrap();
        assert!(p.unwrap_dek("eski").unwrap().is_none());
        let k = p.unwrap_dek("yeni").unwrap().unwrap();
        p.decrypt(&k).unwrap();
    }
}
