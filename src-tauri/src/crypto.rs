use aes::cipher::{generic_array::GenericArray, BlockDecrypt, KeyInit};
use aes::Aes128;
use base64::{engine::general_purpose, Engine as _};

/// Decrypt AES-ECB encrypted data from base64
pub fn decrypt_base64(ciphertext_b64: &str, key_bytes: &[u8]) -> Result<String, String> {
    if key_bytes.len() != 16 {
        return Err(format!(
            "Invalid key length: expected 16 bytes, got {}",
            key_bytes.len()
        ));
    }

    // Trim whitespace and check if it's valid base64
    let trimmed = ciphertext_b64.trim();

    // Try to decode base64
    let ciphertext = match general_purpose::STANDARD.decode(trimmed) {
        Ok(data) => data,
        Err(_) => {
            // Not base64, return error indicating it's likely plain text
            return Err("Not base64 encoded (possibly plain text)".to_string());
        }
    };

    decrypt_ecb(&ciphertext, key_bytes)
}

/// Decrypt AES-ECB encrypted data from hex
pub fn decrypt_hex(ciphertext_hex: &str, key_bytes: &[u8]) -> Result<String, String> {
    if key_bytes.len() != 16 {
        return Err(format!(
            "Invalid key length: expected 16 bytes, got {}",
            key_bytes.len()
        ));
    }

    // Trim whitespace and decode hex
    let trimmed = ciphertext_hex.trim();
    let ciphertext = hex::decode(trimmed).map_err(|e| format!("Hex decode error: {}", e))?;

    decrypt_ecb(&ciphertext, key_bytes)
}

/// Core AES-ECB decryption function
fn decrypt_ecb(ciphertext: &[u8], key: &[u8]) -> Result<String, String> {
    if ciphertext.len() % 16 != 0 {
        return Err("Ciphertext length must be multiple of 16 bytes".to_string());
    }

    let key = GenericArray::from_slice(key);
    let cipher = Aes128::new(key);

    let mut decrypted = ciphertext.to_vec();

    // Decrypt each block
    for chunk in decrypted.chunks_mut(16) {
        let block = GenericArray::from_mut_slice(chunk);
        cipher.decrypt_block(block);
    }

    // Try to unpad PKCS7
    let unpadded = match unpad_pkcs7(&decrypted) {
        Some(data) => data,
        None => &decrypted, // If unpadding fails, use raw data
    };

    // Convert to UTF-8, removing null bytes
    let result = String::from_utf8_lossy(unpadded)
        .trim_end_matches('\0')
        .to_string();

    Ok(result)
}

fn unpad_pkcs7(data: &[u8]) -> Option<&[u8]> {
    if data.is_empty() {
        return None;
    }

    let padding_len = data[data.len() - 1] as usize;

    if padding_len == 0 || padding_len > 16 || padding_len > data.len() {
        return None;
    }

    // Verify all padding bytes are the same
    for i in 0..padding_len {
        if data[data.len() - 1 - i] != padding_len as u8 {
            return None;
        }
    }

    Some(&data[..data.len() - padding_len])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unpad_pkcs7() {
        let data = b"Hello World\x05\x05\x05\x05\x05";
        assert_eq!(unpad_pkcs7(data), Some(b"Hello World".as_ref()));
    }
}
