//! Speck CLI - Runtime package manager for microcontrollers

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};
use std::fs;
use tracing::{info, warn, error, debug};

use speck_core::{
    Delta, DeltaBuilder, DeltaApplier, 
    Flash, FlashConfig, PageId,
    KeyPair, Module, ModuleBuilder, ModuleManifest,
    StorageManager, StorageConfig,
};

mod commands;
use commands::*;

/// Speck - Runtime package manager for MMU-less microcontrollers
#[derive(Parser)]
#[command(name = "speck")]
#[command(about = "Secure runtime package manager for microcontrollers")]
#[command(version)]
struct Cli {
    /// Enable verbose logging
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    verbose: u8,
    
    /// Suppress all output except errors
    #[arg(short, long, global = true)]
    quiet: bool,
    
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate a new signing key
    Keygen {
        /// Output file for the secret key
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,
        
        /// Also output public key to separate file
        #[arg(long)]
        public_key: Option<PathBuf>,
    },
    
    /// Sign a firmware binary
    Sign {
        /// Input firmware binary
        input: PathBuf,
        
        /// Output signed module
        output: PathBuf,
        
        /// Signing key (hex string or file)
        #[arg(short, long, value_name = "KEY")]
        key: String,
        
        /// Entry point offset (default: 0)
        #[arg(short, long, default_value = "0")]
        entry: u32,
        
        /// Monotonic version (anti-rollback)
        #[arg(long)]
        version: Option<u64>,
        
        /// Hardware revision requirement
        #[arg(long)]
        hw_revision: Option<u32>,
        
        /// Manifest file (TOML or JSON)
        #[arg(long)]
        manifest: Option<PathBuf>,
    },
    
    /// Verify module signature
    Verify {
        /// Module file to verify
        module: PathBuf,
        
        /// Optional: specific public key to verify against
        #[arg(short, long)]
        key: Option<String>,
    },
    
    /// Show module information
    Info {
        /// Module file
        module: PathBuf,
        
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    
    /// Create binary delta patch
    Delta {
        /// Original/base file
        old: PathBuf,
        
        /// New/target file
        new: PathBuf,
        
        /// Output patch file
        output: PathBuf,
        
        /// Minimum match length (smaller = better compression)
        #[arg(long, default_value = "8")]
        min_match: usize,
    },
    
    /// Apply delta patch
    Apply {
        /// Base file
        base: PathBuf,
        
        /// Patch file
        patch: PathBuf,
        
        /// Output file
        output: PathBuf,
    },
    
    /// Simulate flash operations
    Flash {
        #[command(subcommand)]
        command: FlashCommands,
    },
    
    /// Run storage management operations
    Storage {
        #[command(subcommand)]
        command: StorageCommands,
    },
}

#[derive(Subcommand)]
enum FlashCommands {
    /// Install module to simulated flash
    Install {
        /// Module to install
        module: PathBuf,
        
        /// Flash offset
        #[arg(short, long, default_value = "0x1000")]
        offset: String,
        
        /// Flash size in KB
        #[arg(long, default_value = "64")]
        size_kb: usize,
    },
    
    /// Read and display flash contents
    Dump {
        /// Saved flash image
        image: Option<PathBuf>,
        
        /// Start address
        #[arg(short, long, default_value = "0x0")]
        start: String,
        
        /// Length to dump
        #[arg(short, long, default_value = "256")]
        len: usize,
    },
    
    /// Erase flash page
    Erase {
        /// Page number
        page: usize,
        
        /// Flash size in KB
        #[arg(long, default_value = "64")]
        size_kb: usize,
    },
    
    /// Show flash statistics
    Stats {
        /// Saved flash image
        image: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum StorageCommands {
    /// Initialize storage layout
    Init {
        /// Flash size in KB
        #[arg(long, default_value = "64")]
        size_kb: usize,
        
        /// Number of module slots
        #[arg(long, default_value = "3")]
        slots: usize,
    },
    
    /// Install module to slot
    Install {
        /// Module file
        module: PathBuf,
        
        /// Target slot
        #[arg(short, long, default_value = "1")]
        slot: usize,
        
        /// Flash image file
        #[arg(short, long, default_value = "flash.bin")]
        flash: PathBuf,
    },
    
    /// List installed modules
    List {
        /// Flash image file
        #[arg(short, long, default_value = "flash.bin")]
        flash: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    
    // Initialize logging
    let filter = if cli.quiet {
        "error"
    } else {
        match cli.verbose {
            0 => "info",
            1 => "debug",
            _ => "trace",
        }
    };
    
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .init();
    
    match cli.command {
        Commands::Keygen { output, public_key } => {
            cmd_keygen(output, public_key)?;
        }
        Commands::Sign { 
            input, output, key, entry, version, hw_revision, manifest 
        } => {
            cmd_sign(input, output, key, entry, version, hw_revision, manifest)?;
        }
        Commands::Verify { module, key } => {
            cmd_verify(module, key)?;
        }
        Commands::Info { module, json } => {
            cmd_info(module, json)?;
        }
        Commands::Delta { old, new, output, min_match } => {
            cmd_delta(old, new, output, min_match)?;
        }
        Commands::Apply { base, patch, output } => {
            cmd_apply(base, patch, output)?;
        }
        Commands::Flash { command } => {
            cmd_flash(command)?;
        }
        Commands::Storage { command } => {
            cmd_storage(command)?;
        }
    }
    
    Ok(())
}