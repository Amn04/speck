pub mod delta;
pub mod flash;
pub mod module;
pub mod signer;

#[cfg(test)]
mod tests {
    use super::*;
    use signer::KeyPair;
    use module::Module;
    use delta::{create_delta, apply_delta};
    use flash::Flash;

    #[test]
    fn test_sign_verify() {
        let keypair = KeyPair::generate();
        let code = vec![0x55, 0xAA, 0x12, 0x34];
        let mut module = Module::new(code.clone(), 0, [0u8; 32]);
        
        keypair.sign_module(&mut module);
        assert!(signer::KeyPair::verify_module(&module).is_ok());
        
        // Tamper with code
        module.code[0] = 0xFF;
        assert!(signer::KeyPair::verify_module(&module).is_err());
    }

    #[test]
    fn test_delta_roundtrip() {
        let old = b"Hello World";
        let new = b"Hello Rust World";
        
        let patch = create_delta(old, new);
        let result = apply_delta(old, &patch).unwrap();
        
        assert_eq!(result, new);
    }

    #[test]
    fn test_flash_write_erase() {
        let mut flash = Flash::new();
        
        // Must erase before write
        flash.erase_page(1).unwrap();
        flash.write(0x1000, b"TEST").unwrap();
        
        let data = flash.read(0x1000, 4).unwrap();
        assert_eq!(data, b"TEST");
        
        // Check erase count incremented
        assert_eq!(flash.get_erase_count(1), Some(1));
    }
}