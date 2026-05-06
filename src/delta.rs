use std::io::{self, Read, Write};

const DELTA_MAGIC: &[u8] = b"DIF\x01";

/// Create binary delta between old and new content
/// Uses simple byte-granular diff suitable for small embedded payloads
pub fn create_delta(old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();
    result.extend_from_slice(DELTA_MAGIC);
    
    let mut hunks: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut i = 0;
    
    while i < new.len() {
        // Find next difference
        if i < old.len() && old[i] == new[i] {
            i += 1;
            continue;
        }
        
        let start = i;
        let mut end = start;
        
        // Gather consecutive differences
        while end < new.len() && (end >= old.len() || old[end] != new[end]) {
            end += 1;
            // Limit hunk size to prevent memory issues
            if end - start >= 4096 {
                break;
            }
        }
        
        hunks.push((start as u32, new[start..end].to_vec()));
        i = end;
    }
    
    // Write hunk count
    result.extend_from_slice(&(hunks.len() as u32).to_le_bytes());
    
    // Write hunks: offset(u32) + len(u32) + data
    for (offset, data) in hunks {
        result.extend_from_slice(&offset.to_le_bytes());
        result.extend_from_slice(&(data.len() as u32).to_le_bytes());
        result.extend_from_slice(&data);
    }
    
    result
}

/// Apply delta patch to base image
pub fn apply_delta(base: &[u8], patch: &[u8]) -> io::Result<Vec<u8>> {
    if patch.len() < 8 || &patch[0..4] != DELTA_MAGIC {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid delta magic"));
    }
    
    let count = u32::from_le_bytes([patch[4], patch[5], patch[6], patch[7]]) as usize;
    let mut result = base.to_vec();
    let mut pos = 8;
    
    for _ in 0..count {
        if pos + 8 > patch.len() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Truncated hunk header"));
        }
        
        let offset = u32::from_le_bytes([patch[pos], patch[pos+1], patch[pos+2], patch[pos+3]]);
        let len = u32::from_le_bytes([patch[pos+4], patch[pos+5], patch[pos+6], patch[pos+7]]) as usize;
        pos += 8;
        
        if pos + len > patch.len() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Truncated hunk data"));
        }
        
        let offset_usize = offset as usize;
        if offset_usize + len > result.len() {
            result.resize(offset_usize + len, 0);
        }
        
        result[offset_usize..offset_usize + len].copy_from_slice(&patch[pos..pos + len]);
        pos += len;
    }
    
    Ok(result)
}