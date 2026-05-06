# STM32F103 Basic Example

Simple signed firmware verification example for STM32F103 (Blue Pill).

## Hardware Required

- STM32F103C8T6 "Blue Pill" or compatible ($2-5)
- ST-Link V2 programmer ($3) or USB-TTL adapter for bootloader
- USB-to-serial adapter for debug output (optional)

## Wiring

```
ST-Link V2      Blue Pill
--------        ---------
3.3V    ------> 3.3V
GND     ------> GND
SWDIO   ------> SWIO (top pin)
SWCLK   ------> SWCLK (second pin)

USB-TTL         Blue Pill
-------         ---------
TX      ------> PA10 (RX)
RX      ------> PA9  (TX)
GND     ------> GND
```

## Setup

### 1. Install Dependencies

```bash
# Rust embedded toolchain
rustup target add thumbv7m-none-eabi

# Flashing tools
cargo install probe-run
# or
cargo install cargo-embed

# Optional: OpenOCD
sudo apt install openocd
```

### 2. Generate Signing Keys

```bash
# From the speck project root
cd ../../..
speck keygen --output examples/stm32f103_basic/test_key.pem \
             --public-key examples/stm32f103_basic/test_key.pub

# Copy public key into source
xxd -p -c 8 examples/stm32f103_basic/test_key.pub
```

Edit `src/main.rs` and replace `PUBLIC_KEY` with your actual key bytes.

### 3. Build

```bash
cargo build --release
```

### 4. Flash Bootloader (First Time Only)

```bash
# Using probe-run
cargo run --release -- --probe-runner probe-run --chip STM32F103C8

# Or using OpenOCD
openocd -f interface/stlink.cfg -f target/stm32f1x.cfg \
    -c "program target/thumbv7m-none-eabi/release/stm32f103_basic verify reset exit"
```

## Testing

### 1. Monitor Serial Output

```bash
# Connect USB-TTL to PA9/PA10
picocom -b 115200 /dev/ttyUSB0
```

Expected output on boot:
```
[INFO ] Speck STM32F103 Example Starting...
[INFO ] Clocks configured: 72 MHz
[INFO ] Loaded public key
[INFO ] Application signature VALID
[INFO ] Entering main loop
[INFO ] Heartbeat: count=5
[INFO ] Heartbeat: count=10
```

LED behavior:
- Off briefly: Booting
- Solid on: Signature valid, running
- Off: Signature invalid or error
- Rapid blink: Update applied, rebooting

### 2. Sign and Flash New Firmware

```bash
# Convert ELF to binary
cargo objcopy --release -- -O binary firmware.bin

# Sign with your key
speck sign firmware.bin signed.spk --key test_key.pem --version 2

# Flash signed firmware to application area (offset 0x2000)
openocd -f interface/stlink.cfg -f target/stm32f1x.cfg \
    -c "init" \
    -c "flash write_image erase signed.spk 0x08002000 bin" \
    -c "reset run" \
    -c "shutdown"
```

### 3. Test Invalid Signature

```bash
# Corrupt the signature
dd if=/dev/zero of=signed.spk bs=1 seek=80 count=64 conv=notrunc

# Flash corrupted version
# Device should reject and stay in error state
```

## Flash Layout

```
Address         Size    Content
0x0800_0000     8KB     Bootloader (this code)
0x0800_2000     48KB    Application (your signed firmware)
0x0800_E000     4KB     Speck Download Slot
0x0800_F000     4KB     Speck Metadata (versions, state)
```

## Troubleshooting

### "Device not found"
- Check BOOT0 jumper is set to 0 (ground) for flash execution
- Try pressing reset after connecting ST-Link

### "Flash protection error"
```bash
# Mass erase to clear protection
openocd -f interface/stlink.cfg -f target/stm32f1x.cfg \
    -c "init" -c "stm32f1x mass_erase 0" -c "shutdown"
```

### "Signature invalid"
- Verify PUBLIC_KEY matches the private key used for signing
- Check firmware is flashed to correct offset (0x08002000)

## Next Steps

- Add UART-based OTA reception
- Implement delta updates for smaller downloads
- Add hardware revision checking
- Integrate with RTIC or Embassy async framework
