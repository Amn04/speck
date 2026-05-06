use std::io::{Read, Write, Result as IoResult};

const MAGIC: &[u8] = b"SPK\x01";
pub const HEADER_SIZE: usize = 116;

/// Speck module header containing metadata and signature
#[derive(Debug, Clone)]
pub struct Module {
    pub code_size: u32,
    pub entry_offset: u32,
    pub flags: u32,
    pub public_key: [u8; 32],
    pub signature: [u8; 64],
    pub code: Vec<u8>,
}

impl Module {
    /// Create new unsigned module
    pub fn new(code: Vec<u8>, entry_offset: u32, public_key: [u8; 32]) -> Self {
        Self {
            code_size: code.len() as u32,
            entry_offset,
            flags: 0,
            public_key,
            signature: [0u8; 64],
            code,
        }
    }
    
    /// Deserialize module from reader
    pub fn read<R: Read>(mut reader: R) -> IoResult<Self> {
        let mut header = [0u8; HEADER_SIZE];
        reader.read_exact(&mut header)?;
        
        if &header[0..4] != MAGIC {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Invalid module magic (expected SPK\\x01)"
            ));
        }
        
        let _total_size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        let code_size = u32::from_le_bytes([header[8], header[9], header[10], header[11]]);
        let entry_offset = u32::from_le_bytes([header[12], header[13], header[14], header[15]]);
        let flags = u32::from_le_bytes([header[16], header[17], header[18], header[19]]);
        
        if code_size > 1024 * 1024 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Code size exceeds maximum (1MB)"
            ));
        }
        
        let mut public_key = [0u8; 32];
        public_key.copy_from_slice(&header[20..52]);
        
        let mut signature = [0u8; 64];
        signature.copy_from_slice(&header[52..116]);
        
        let mut code = vec![0u8; code_size as usize];
        reader.read_exact(&mut code)?;
        
        Ok(Self {
            code_size,
            entry_offset,
            flags,
            public_key,
            signature,
            code,
        })
    }
    
    /// Serialize module to writer
    pub fn write<W: Write>(&self, mut writer: W) -> IoResult<()> {
        let mut header = [0u8; HEADER_SIZE];
        header[0..4].copy_from_slice(MAGIC);
        
        let total_size = (HEADER_SIZE + self.code.len()) as u32;
        header[4..8].copy_from_slice(&total_size.to_le_bytes());
        header[8..12].copy_from_slice(&self.code_size.to_le_bytes());
        header[12..16].copy_from_slice(&self.entry_offset.to_le_bytes());
        header[16..20].copy_from_slice(&self.flags.to_le_bytes());
        header[20..52].copy_from_slice(&self.public_key);
        header[52..116].copy_from_slice(&self.signature);
        
        writer.write_all(&header)?;
        writer.write_all(&self.code)?;
        Ok(())
    }
}