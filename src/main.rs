use std::env;
use std::fs;
use std::io::{self, Write};
use std::process;

use speck::{
    delta::{apply_delta, create_delta},
    flash::{Flash, PAGE_SIZE},
    module::Module,
    signer::{read_key, KeyPair},
};

fn print_usage(program: &str) {
    eprintln!("Speck - Runtime package manager for MMU-less microcontrollers");
    eprintln!("Usage:");
    eprintln!("  {} keygen [--output <file>]          Generate signing key", program);
    eprintln!("  {} sign <input> <output> --key <key>  Sign a code module", program);
    eprintln!("  {} verify <module> --key <key>        Verify module signature", program);
    eprintln!("  {} delta <old> <new> <output>         Create delta patch", program);
    eprintln!("  {} apply <base> <patch> <output>      Apply delta patch", program);
    eprintln!("  {} flash-install <module> [--offset]  Simulate flash install", program);
    eprintln!("  {} info <module>                      Show module info", program);
    eprintln!("\nOptions:");
    eprintln!("  --key <hex|file>   Signing key (hex string or file path)");
    eprintln!("  --output <file>    Output file");
    eprintln!("  --offset <addr>    Flash offset (default: 0x1000)");
    eprintln!("  -h, --help         Show this help");
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    let program = args.get(0).map(|s| s.as_str()).unwrap_or("speck");
    
    if args.len() < 2 {
        print_usage(program);
        process::exit(1);
    }
    
    let cmd = &args[1];
    if cmd == "-h" || cmd == "--help" {
        print_usage(program);
        process::exit(0);
    }
    
    match cmd.as_str() {
        "keygen" => cmd_keygen(&args),
        "sign" => cmd_sign(&args),
        "verify" => cmd_verify(&args),
        "delta" => cmd_delta(&args),
        "apply" => cmd_apply(&args),
        "flash-install" => cmd_flash_install(&args),
        "info" => cmd_info(&args),
        _ => {
            eprintln!("Error: Unknown command '{}'", cmd);
            print_usage(program);
            process::exit(1);
        }
    }
}

fn cmd_keygen(args: &[String]) -> io::Result<()> {
    let keypair = KeyPair::generate();
    let key_hex = hex_encode(&keypair.to_bytes());
    
    if let Some(pos) = args.iter().position(|a| a == "--output") {
        let path = args.get(pos + 1).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Missing output path")
        })?;
        fs::write(path, format!("{}\n", key_hex))?;
        println!("Key written to {}", path);
    } else {
        println!("{}", key_hex);
    }
    Ok(())
}

fn cmd_sign(args: &[String]) -> io::Result<()> {
    if args.len() < 4 {
        eprintln!("Error: sign requires input and output paths");
        process::exit(1);
    }
    
    let input_path = &args[2];
    let output_path = &args[3];
    
    let key_str = get_arg_value(args, "--key")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Missing --key"))?;
    
    let key_bytes = load_key(key_str)?;
    let keypair = KeyPair::from_bytes(&key_bytes)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    
    let code = fs::read(input_path)?;
    if code.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Empty input file"));
    }
    
    let mut module = Module::new(code, 0, [0u8; 32]);
    keypair.sign_module(&mut module);
    
    let mut file = fs::File::create(output_path)?;
    module.write(&mut file)?;
    
    println!("Signed {} -> {}", input_path, output_path);
    Ok(())
}

fn cmd_verify(args: &[String]) -> io::Result<()> {
    if args.len() < 3 {
        eprintln!("Error: verify requires module path");
        process::exit(1);
    }
    
    let module_path = &args[2];
    let file = fs::File::open(module_path)?;
    let module = Module::read(file)?;
    
    if let Some(key_str) = get_arg_value(args, "--key") {
        let key_bytes = load_key(key_str)?;
        if module.public_key != key_bytes {
            eprintln!("Warning: Key mismatch with embedded public key");
        }
    }
    
    match KeyPair::verify_module(&module) {
        Ok(_) => {
            println!("✓ Signature valid");
            println!("  Public key: {}", hex_encode(&module.public_key));
            process::exit(0);
        }
        Err(e) => {
            eprintln!("✗ Verification failed: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_delta(args: &[String]) -> io::Result<()> {
    if args.len() < 6 {
        eprintln!("Error: delta requires old, new, and output paths");
        process::exit(1);
    }
    
    let old = fs::read(&args[2])?;
    let new = fs::read(&args[3])?;
    let output_path = &args[4];
    
    let patch = create_delta(&old, &new);
    fs::write(output_path, &patch)?;
    
    let ratio = if !new.is_empty() {
        (patch.len() as f64 / new.len() as f64) * 100.0
    } else {
        0.0
    };
    
    println!("Delta: {} bytes ({:.1}% of full size)", patch.len(), ratio);
    Ok(())
}

fn cmd_apply(args: &[String]) -> io::Result<()> {
    if args.len() < 6 {
        eprintln!("Error: apply requires base, patch, and output paths");
        process::exit(1);
    }
    
    let base = fs::read(&args[2])?;
    let patch = fs::read(&args[3])?;
    let output_path = &args[4];
    
    let result = apply_delta(&base, &patch)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    
    fs::write(output_path, &result)?;
    println!("Patched image written to {}", output_path);
    Ok(())
}

fn cmd_flash_install(args: &[String]) -> io::Result<()> {
    if args.len() < 3 {
        eprintln!("Error: flash-install requires module path");
        process::exit(1);
    }
    
    let module_path = &args[2];
    let offset = if let Some(val) = get_arg_value(args, "--offset") {
        parse_address(val)?
    } else {
        0x1000
    };
    
    let module_data = fs::read(module_path)?;
    let mut flash = Flash::new();
    
    println!("Simulating 64KB flash ({} x {}B pages)", 
             flash::NUM_PAGES, PAGE_SIZE);
    
    flash.install_module(&module_data, offset)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    
    // Verify
    let stored = flash.read(offset, module_data.len())
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    
    if stored == module_data.as_slice() {
        println!("✓ Installed successfully at 0x{:04X}", offset);
    } else {
        eprintln!("✗ Verification mismatch!");
        process::exit(1);
    }
    
    Ok(())
}

fn cmd_info(args: &[String]) -> io::Result<()> {
    if args.len() < 3 {
        eprintln!("Error: info requires module path");
        process::exit(1);
    }
    
    let file = fs::File::open(&args[2])?;
    let module = Module::read(file)?;
    
    println!("Module Information:");
    println!("  Code size:    {} bytes", module.code_size);
    println!("  Entry point:  0x{:04X}", module.entry_offset);
    println!("  Flags:        0x{:08X}", module.flags);
    println!("  Public key:   {}", hex_encode(&module.public_key));
    println!("  Signature:    {}{}", 
             hex_encode(&module.signature[..16]), 
             "...");
    Ok(())
}

// Helper functions
fn get_arg_value(args: &[String], flag: &str) -> Option<&str> {
    args.iter().position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .map(|s| s.as_str())
}

fn load_key(source: &str) -> io::Result<[u8; 32]> {
    let content = if fs::metadata(source).is_ok() {
        fs::read_to_string(source)?
    } else {
        source.to_string()
    };
    
    read_key(content.trim())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))
}

fn parse_address(s: &str) -> io::Result<usize> {
    if s.starts_with("0x") || s.starts_with("0X") {
        usize::from_str_radix(&s[2..], 16)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))
    } else {
        s.parse()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))
    }
}

fn hex_encode(data: &[u8]) -> String {
    data.iter().map(|b| format!("{:02x}", b)).collect()
}