use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use crate::module::Module;

/// Ed25519 key pair for signing modules
pub struct KeyPair {
    signing: SigningKey,
}

impl KeyPair {
    /// Generate new random key pair
    pub fn generate() -> Self {
        let mut csprng = OsRng;
        let signing = SigningKey::generate(&mut csprng);
        Self { signing }
    }
    
    /// Load from secret key bytes (32 bytes seed)
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, &'static str> {
        let signing = SigningKey::from_bytes(bytes);
        Ok(Self { signing })
    }
    
    /// Export secret key bytes
    pub fn to_bytes(&self) -> [u8; 32] {
        self.signing.to_bytes()
    }
    
    /// Sign module code and update module headers
    pub fn sign_module(&self, module: &mut Module) {
        let signature = self.signing.sign(&module.code);
        module.signature = signature.to_bytes();
        module.public_key = self.signing.verifying_key().to_bytes();
    }
    
    /// Verify module signature against embedded public key
    pub fn verify_module(module: &Module) -> Result<(), String> {
        let verifying_key = VerifyingKey::from_bytes(&module.public_key)
            .map_err(|_| "Invalid public key format in module")?;
        
        let signature = Signature::from_bytes(&module.signature);
        
        verifying_key.verify(&module.code, &signature)
            .map_err(|_| "Signature verification failed - content may be tampered".to_string())
    }
}

/// Parse hex string to 32-byte key
pub fn read_key(s: &str) -> Result<[u8; 32], String> {
    let cleaned: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    
    if cleaned.len() != 64 {
        return Err(format!("Key must be 64 hex characters, got {}", cleaned.len()));
    }
    
    let mut result = [0u8; 32];
    for (i, chunk) in cleaned.as_bytes().chunks(2).enumerate() {
        let hex_str = std::str::from_utf8(chunk).map_err(|_| "Invalid UTF-8 in hex")?;
        result[i] = u8::from_str_radix(hex_str, 16)
            .map_err(|_| format!("Invalid hex character in key at position {}", i * 2))?;
    }
    Ok(result)
}