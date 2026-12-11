use anyhow::{Context, Result};
use windows::core::w;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
};

const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

/// Mengenkripsi string sensitif (seperti cookie browser) menggunakan Windows DPAPI
/// yang terikat ke akun pengguna Windows saat ini, lalu mengembalikannya sebagai hex.
pub fn protect_string(plain: &str) -> Result<String> {
    if plain.is_empty() {
        return Ok(String::new());
    }
    let bytes = plain.as_bytes();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptProtectData(
            &in_blob,
            w!("OnePlay-cookie"),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .context("DPAPI CryptProtectData gagal")?;

        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let encoded = hex::encode(slice);
        let _ = LocalFree(Some(HLOCAL(out_blob.pbData as *mut _)));
        Ok(encoded)
    }
}

/// Mendekripsi string hex hasil `protect_string` menggunakan Windows DPAPI.
pub fn unprotect_string(cipher_hex: &str) -> Result<String> {
    let trimmed = cipher_hex.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let encrypted = hex::decode(trimmed).context("Format hex cookie DPAPI tidak valid")?;
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: encrypted.len() as u32,
        pbData: encrypted.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .context("DPAPI CryptUnprotectData gagal")?;

        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let plain = String::from_utf8(slice.to_vec()).context("Cookie DPAPI bukan UTF-8 valid")?;
        let _ = LocalFree(Some(HLOCAL(out_blob.pbData as *mut _)));
        Ok(plain)
    }
}
