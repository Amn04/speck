//! Command implementations

use anyhow::{Context, Result, bail};
use std::fs;
use std::path::PathBuf;
use tracing::{info, warn, error};

use speck_core::{
    Delta, DeltaBuilder, DeltaApplier,
    Flash, FlashConfig, PageId,
    KeyPair, Module, ModuleBuilder, ModuleManifest,
    StorageManager, StorageConfig,
};

use crate::FlashCommands;
use crate::StorageCommands;

pub fn cmd_keygen(output: Option<PathBuf>, public_key: Option<PathBuf>) -> Result<()> {
    let keypair = KeyPair::generate();
    let secret = keypair.to_seed();
    let public = keypair.public();
    
    let secret_hex = hex::encode(secret);
    let public_hex = hex::encode(public.to_bytes());
    
    if let Some(path) = output {
        fs::write(&path, &secret_hex)?;
        println!("Secret key saved to: {}", path.display());
    } else {
        println!("Secret Key: {}", secret_hex);
    }
    
    if let Some(path) = public_key {
        fs::write(&path, &public_hex)?;
        println!("Public key saved to: {}", path.display());
    } else {
        println!("Public Key: {}", public_hex);
        println!("Fingerprint: {}", public.fingerprint_hex());
    }
    
    Ok(())
}

pub fn cmd_sign(
    input: PathBuf,
    output: PathBuf,
    key_source: String,
    entry: u32,
    version: Option<u64>,
    hw_revision: Option<u32>,
    manifest_path: Option<PathBuf>,
) -> Result<()> {
    info!("Signing {:?} -> {:?}", input, output);
    
    // Load key
    let keypair = if PathBuf::from(&key_source).exists() {
        let contents = fs::read_to_string(&key_source)?;
        speck_core::crypto::parse_key(&contents)?
    } else {
        speck_core::crypto::parse_key(&key_source)?
    };
    
    // Load code
    let code = fs::read(&input)
        .with_context(|| format!("failed to read {}", input.display()))?;
    
    // Load manifest if provided
    let manifest = if let Some(path) = manifest_path {
        let contents = fs::read_to_string(path)?;
        Some(ModuleManifest::from_toml(&contents)?)
    } else {
        None
    };
    
    // Build module
    let mut builder = Module::builder()
        .code(code)
        .entry_offset(entry);
    
    if let Some(v) = version {
        builder = builder.version(v);
    }
    
    if let Some(hw) = hw_revision {
        builder = builder.hw_revision(hw);
    }
    
    if let Some(m) = manifest {
        builder = builder.manifest(m);
    }
    
    let module = builder.sign(&keypair).build()
        .context("failed to build module")?;
    
    // Save
    let bytes = module.to_bytes()?;
    fs::write(&output, bytes)?;
    
    println!("Signed module saved to: {}", output.display());
    println!("Size: {} bytes", module.serialized_size());
    println!("Fingerprint: {}", keypair.public().fingerprint_hex());
    
    Ok(())
}

pub fn cmd_verify(module_path: PathBuf, key: Option<String>) -> Result<()> {
    let data = fs::read(&module_path)?;
    let module = Module::from_bytes(&data)?;
    
    println!("Module: {}", module_path.display());
    println!("  Version: {}", module.header.version);
    println!("  Code size: {} bytes", module.code.len());
    println!("  Entry: 0x{:08x}", module.header.entry_offset);
    println!("  Monotonic version: {}", module.header.monotonic_version);
    
    if module.is_signed() {
        println!("  Signed: yes");
        println!("  Public key fingerprint: {}", 
            hex::encode(&module.public_key[..8]));
        
        // Verify with embedded key
        match module.verify() {
            Ok(()) => {
                println!("  Signature: VALID ✓");
            }
            Err(e) => {
                println!("  Signature: INVALID ✗ ({})", e);
                std::process::exit(1);
            }
        }
        
        // If specific key provided, also verify against that
        if let Some(key_str) = key {
            let key_data = if PathBuf::from(&key_str).exists() {
                fs::read_to_string(&key_str)?
            } else {
                key_str
            };
            let keypair = speck_core::crypto::parse_key(&key_data)?;
            let expected_fp = keypair.public().fingerprint_hex();
            let actual_fp = speck_core::PublicKey::from_bytes(&module.public_key)?.fingerprint_hex();
            
            if expected_fp != actual_fp {
                bail!("Key mismatch: expected fingerprint {}, got {}", expected_fp, actual_fp);
            }
            println!("  External key verification: MATCH ✓");
        }
    } else {
        println!("  Signed: no");
        warn!("Module is not signed!");
    }
    
    Ok(())
}

pub fn cmd_info(module_path: PathBuf, json: bool) -> Result<()> {
    let data = fs::read(&module_path)?;
    let module = Module::from_bytes(&data)?;
    
    if json {
        let info = serde_json::json!({
            "magic": "SPK",
            "version": module.header.version,
            "code_size": module.code.len(),
            "entry_offset": module.header.entry_offset,
            "flags": module.header.flags,
            "monotonic_version": module.header.monotonic_version,
            "hw_revision": module.header.hw_revision,
            "code_crc": module.header.code_crc,
            "signed": module.is_signed(),
            "compressed": module.is_compressed(),
        });
        println!("{}", serde_json::to_string_pretty(&info)?);
    } else {
        println!("Module: {}", module_path.display());
        println!("  Format version: {}", module.header.version);
        println!("  Total size: {} bytes", module.serialized_size());
        println!("  Code size: {} bytes", module.code.len());
        println!("  Entry offset: 0x{:08x}", module.header.entry_offset);
        println!("  Flags: 0x{:08x}", module.header.flags);
        println!("  Monotonic version: {}", module.header.monotonic_version);
        if module.header.hw_revision != 0 {
            println!("  HW revision required: {}", module.header.hw_revision);
        }
        println!("  Code CRC32: 0x{:08x}", module.header.code_crc);
        if module.is_signed() {
            println!("  Signature: present");
        }
    }
    
    Ok(())
}

pub fn cmd_delta(old: PathBuf, new: PathBuf, output: PathBuf, min_match: usize) -> Result<()> {
    info!("Creating delta: {:?} -> {:?}", old, new);
    
    let old_data = fs::read(&old)?;
    let new_data = fs::read(&new)?;
    
    let builder = DeltaBuilder::new().min_match_len(min_match);
    let delta = builder.build(&old_data, &new_data)?;
    
    let patch_data = delta.to_bytes()?;
    fs::write(&output, patch_data)?;
    
    let old_size = old_data.len();
    let new_size = new_data.len();
    let patch_size = delta.patch_size();
    
    println!("Delta created: {}", output.display());
    println!("  Old size: {} bytes", old_size);
    println!("  New size: {} bytes", new_size);
    println!("  Patch size: {} bytes", patch_size);
    println!("  Compression ratio: {:.1}%", 
        (1.0 - patch_size as f64 / new_size as f64) * 100.0);
    
    Ok(())
}

pub fn cmd_apply(base: PathBuf, patch: PathBuf, output: PathBuf) -> Result<()> {
    info!("Applying patch {:?} to {:?}", patch, base);
    
    let base_data = fs::read(&base)?;
    let patch_data = fs::read(&patch)?;
    let delta = Delta::from_bytes(&patch_data)?;
    
    let applier = DeltaApplier::new();
    let result = applier.apply(&base_data, &delta)?;
    
    fs::write(&output, result)?;
    println!("Applied patch: {} -> {}", base.display(), output.display());
    
    Ok(())
}

pub fn cmd_flash(cmd: FlashCommands) -> Result<()> {
    match cmd {
        FlashCommands::Install { module, offset, size_kb } => {
            let offset_val = parse_hex_or_dec(&offset)?;
            let config = FlashConfig {
                page_size: 4096,
                num_pages: size_kb * 1024 / 4096,
                ..Default::default()
            };
            
            let mut flash = Flash::with_config(config);
            let module_data = fs::read(module)?;
            let module_obj = Module::from_bytes(&module_data)?;
            
            // Erase required pages
            let pages_needed = (module_data.len() + 4095) / 4096;
            let start_page = offset_val / 4096;
            
            for i in 0..pages_needed {
                flash.erase_page(PageId(start_page + i))?;
            }
            
            // Write module
            flash.write(offset_val, &module_data)?;
            
            println!("Installed module at offset 0x{:08x}", offset_val);
            println!("  Pages used: {}-{}", start_page, start_page + pages_needed - 1);
            println!("  Erase counts: {:?}", 
                (0..pages_needed).map(|i| flash.get_erase_count(PageId(start_page + i)))
                    .collect::<Vec<_>>());
        }
        FlashCommands::Dump { image, start, len } => {
            let start_val = parse_hex_or_dec(&start)?;
            let flash = if let Some(img) = image {
                load_flash_image(&img)?
            } else {
                Flash::new()
            };
            
            let data = flash.read(start_val, len)?;
            print_hex_dump(start_val, data);
        }
        FlashCommands::Erase { page, size_kb } => {
            let config = FlashConfig {
                page_size: 4096,
                num_pages: size_kb * 1024 / 4096,
                ..Default::default()
            };
            let mut flash = Flash::with_config(config);
            flash.erase_page(PageId(page))?;
            println!("Erased page {}", page);
        }
        FlashCommands::Stats { image } => {
            let flash = if let Some(img) = image {
                load_flash_image(&img)?
            } else {
                Flash::new()
            };
            
            println!("Flash Statistics:");
            println!("  Capacity: {} bytes", flash.capacity());
            println!("  Page size: {} bytes", flash.page_size());
            println!("  Total erase cycles: {}", flash.total_erase_cycles());
            println!("  Average cycles/page: {:.2}", 
                flash.total_erase_cycles() as f64 / (flash.capacity() / flash.page_size()) as f64);
        }
    }
    Ok(())
}

pub fn cmd_storage(cmd: StorageCommands) -> Result<()> {
    match cmd {
        StorageCommands::Init { size_kb, slots } => {
            let config = StorageConfig {
                module_slots: slots,
                ..Default::default()
            };
            
            let flash_config = FlashConfig {
                page_size: 4096,
                num_pages: size_kb * 1024 / 4096,
                ..Default::default()
            };
            
            let mut flash = Flash::with_config(flash_config);
            let _manager = StorageManager::new(&mut flash, config)?;
            
            // Save initial flash image
            fs::write("flash.bin", &[])?;
            println!("Initialized storage: {} slots, {}KB flash", slots, size_kb);
        }
        StorageCommands::Install { module, slot, flash: flash_path } => {
            let mut flash = load_flash_image(&flash_path)?;
            let config = StorageConfig::default();
            let mut manager = StorageManager::new(&mut flash, config)?;
            
            let module_data = fs::read(module)?;
            let module_obj = Module::from_bytes(&module_data)?;
            
            let tx = manager.begin_install(slot, module_data.len())?;
            manager.commit_install(tx, &module_obj)?;
            
            // Save updated flash
            save_flash_image(&flash_path, &flash)?;
            println!("Installed module to slot {}", slot);
        }
        StorageCommands::List { flash: flash_path } => {
            let mut flash = load_flash_image(&flash_path)?;
            let config = StorageConfig::default();
            let manager = StorageManager::new(&mut flash, config)?;
            
            println!("Storage slots:");
            for i in 0..3 {
                match manager.status(i)? {
                    speck_core::InstallationStatus::Empty => {
                        println!("  [{}]: Empty", i);
                    }
                    speck_core::InstallationStatus::Valid => {
                        if let Ok(Some(mod_info)) = manager.read_module(i) {
                            println!("  [{}]: {} bytes, ver {}", 
                                i, mod_info.code.len(), mod_info.header.monotonic_version);
                        }
                    }
                    speck_core::InstallationStatus::Pending => {
                        println!("  [{}]: Pending verification", i);
                    }
                    speck_core::InstallationStatus::Corrupted => {
                        println!("  [{}]: CORRUPTED", i);
                    }
                }
            }
        }
    }
    Ok(())
}

fn parse_hex_or_dec(s: &str) -> Result<usize> {
    if s.starts_with("0x") || s.starts_with("0X") {
        Ok(usize::from_str_radix(&s[2..], 16)?)
    } else {
        Ok(s.parse()?)
    }
}

fn print_hex_dump(addr: usize, data: &[u8]) {
    for (i, chunk) in data.chunks(16).enumerate() {
        print!("{:08x}: ", addr + i * 16);
        for byte in chunk {
            print!("{:02x} ", byte);
        }
        for _ in 0..(16 - chunk.len()) {
            print!("   ");
        }
        print!(" |");
        for byte in chunk {
            if byte.is_ascii_graphic() || *byte == b' ' {
                print!("{}", *byte as char);
            } else {
                print!(".");
            }
        }
        println!("|");
    }
}

fn load_flash_image(path: &PathBuf) -> Result<Flash> {
    if path.exists() {
        let data = fs::read(path)?;
        // Would need serialization format for real flash state
        // For now, return fresh flash
        Ok(Flash::new())
    } else {
        Ok(Flash::new())
    }
}

fn save_flash_image(_path: &PathBuf, _flash: &Flash) -> Result<()> {
    // Placeholder - would serialize flash state
    Ok(())
}