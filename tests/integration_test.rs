//! Integration tests for Speck CLI

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

#[test]
fn test_keygen_and_sign() {
    let temp = TempDir::new().unwrap();
    let key_file = temp.path().join("test.key");
    let firmware = temp.path().join("firmware.bin");
    let signed = temp.path().join("signed.spk");
    
    // Create dummy firmware
    fs::write(&firmware, vec![0x55, 0xAA, 0x00, 0x40]).unwrap();
    
    // Generate key
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args(["keygen", "--output", key_file.to_str().unwrap()]);
    cmd.assert().success();
    assert!(key_file.exists());
    
    // Sign firmware
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args([
        "sign",
        firmware.to_str().unwrap(),
        signed.to_str().unwrap(),
        "--key", key_file.to_str().unwrap(),
    ]);
    cmd.assert().success();
    assert!(signed.exists());
    
    // Verify
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args(["verify", signed.to_str().unwrap()]);
    cmd.assert().success()
        .stdout(predicate::str::contains("VALID"));
}

#[test]
fn test_delta_roundtrip() {
    let temp = TempDir::new().unwrap();
    let old = temp.path().join("old.bin");
    let new = temp.path().join("new.bin");
    let patch = temp.path().join("patch.delta");
    let result = temp.path().join("result.bin");
    
    // Create test files
    fs::write(&old, b"Hello World, this is firmware v1").unwrap();
    fs::write(&new, b"Hello World, this is firmware v2 with updates").unwrap();
    
    // Create delta
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args([
        "delta",
        old.to_str().unwrap(),
        new.to_str().unwrap(),
        patch.to_str().unwrap(),
    ]);
    cmd.assert().success();
    
    // Apply delta
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args([
        "apply",
        old.to_str().unwrap(),
        patch.to_str().unwrap(),
        result.to_str().unwrap(),
    ]);
    cmd.assert().success();
    
    // Verify result
    let result_data = fs::read(&result).unwrap();
    let new_data = fs::read(&new).unwrap();
    assert_eq!(result_data, new_data);
}

#[test]
fn test_info_command() {
    let temp = TempDir::new().unwrap();
    let key_file = temp.path().join("test.key");
    let firmware = temp.path().join("firmware.bin");
    let signed = temp.path().join("signed.spk");
    
    fs::write(&firmware, vec![0x00; 1024]).unwrap();
    
    // Generate key and sign
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args(["keygen", "--output", key_file.to_str().unwrap()]);
    cmd.assert().success();
    
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args([
        "sign", firmware.to_str().unwrap(), signed.to_str().unwrap(),
        "--key", key_file.to_str().unwrap(),
    ]);
    cmd.assert().success();
    
    // Get info
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args(["info", signed.to_str().unwrap()]);
    cmd.assert().success()
        .stdout(predicate::str::contains("Format version"))
        .stdout(predicate::str::contains("1024"));
}

#[test]
fn test_verify_fails_on_tampering() {
    let temp = TempDir::new().unwrap();
    let key_file = temp.path().join("test.key");
    let firmware = temp.path().join("firmware.bin");
    let signed = temp.path().join("signed.spk");
    
    fs::write(&firmware, vec![0x00; 100]).unwrap();
    
    // Sign
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args(["keygen", "--output", key_file.to_str().unwrap()]);
    cmd.assert().success();
    
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args([
        "sign", firmware.to_str().unwrap(), signed.to_str().unwrap(),
        "--key", key_file.to_str().unwrap(),
    ]);
    cmd.assert().success();
    
    // Tamper with file (after header, before code)
    let mut data = fs::read(&signed).unwrap();
    data[150] ^= 0xFF; // Flip some bits
    fs::write(&signed, data).unwrap();
    
    // Verify should fail
    let mut cmd = Command::cargo_bin("speck").unwrap();
    cmd.args(["verify", signed.to_str().unwrap()]);
    cmd.assert().failure();
}