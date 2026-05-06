/// Simulated NOR flash for testing installations
pub const PAGE_SIZE: usize = 4096;
pub const NUM_PAGES: usize = 16; // 64KB total

pub struct Flash {
    data: Vec<u8>,
    erase_counts: [u32; NUM_PAGES],
}

impl Flash {
    pub fn new() -> Self {
        Self {
            data: vec![0xFF; PAGE_SIZE * NUM_PAGES],
            erase_counts: [0; NUM_PAGES],
        }
    }
    
    /// Erase a page (sets all bytes to 0xFF)
    pub fn erase_page(&mut self, page: usize) -> Result<(), &'static str> {
        if page >= NUM_PAGES {
            return Err("Page index out of range");
        }
        let start = page * PAGE_SIZE;
        self.data[start..start + PAGE_SIZE].fill(0xFF);
        self.erase_counts[page] += 1;
        Ok(())
    }
    
    /// Write data to flash (can only clear bits, not set them)
    pub fn write(&mut self, offset: usize, data: &[u8]) -> Result<(), &'static str> {
        if offset + data.len() > self.data.len() {
            return Err("Write exceeds flash size");
        }
        
        // Validate we can write (no 0->1 transitions)
        for (i, &byte) in data.iter().enumerate() {
            let current = self.data[offset + i];
            if byte & !current != 0 {
                return Err("Flash write violation: attempted to set bit from 0 to 1 (page not erased?)");
            }
        }
        
        self.data[offset..offset + data.len()].copy_from_slice(data);
        Ok(())
    }
    
    /// Read data from flash
    pub fn read(&self, offset: usize, len: usize) -> Result<&[u8], &'static str> {
        if offset + len > self.data.len() {
            return Err("Read exceeds flash size");
        }
        Ok(&self.data[offset..offset + len])
    }
    
    pub fn get_erase_count(&self, page: usize) -> Option<u32> {
        self.erase_counts.get(page).copied()
    }
    
    /// Install module by erasing required pages and writing data
    pub fn install_module(&mut self, module: &[u8], offset: usize) -> Result<(), &'static str> {
        let start_page = offset / PAGE_SIZE;
        let end_page = (offset + module.len() - 1) / PAGE_SIZE;
        
        if end_page >= NUM_PAGES {
            return Err("Module extends past end of flash");
        }
        
        println!("Erasing pages {} to {}...", start_page, end_page);
        for p in start_page..=end_page {
            self.erase_page(p)?;
        }
        
        println!("Writing {} bytes at offset 0x{:04X}...", module.len(), offset);
        self.write(offset, module)?;
        
        Ok(())
    }
}