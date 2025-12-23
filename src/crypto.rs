use sha1::{Digest, Sha1};

pub struct Crypto;

impl Crypto {
    /// PFS Version 8 使用 SHA1(Index_Data) 作为 XOR Key
    pub fn generate_key(index_data: &[u8]) -> [u8; 20] {
        let mut hasher = Sha1::new();
        hasher.update(index_data);
        let result = hasher.finalize();
        let mut key = [0u8; 20];
        key.copy_from_slice(&result);
        key
    }

    pub fn xor_crypt(data: &mut [u8], key: &[u8]) {
        if key.is_empty() {
            return;
        }
        let key_len = key.len();
        for (i, byte) in data.iter_mut().enumerate() {
            *byte ^= key[i % key_len];
        }
    }
}
