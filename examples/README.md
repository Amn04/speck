# Speck Device Examples

Complete working examples for various microcontroller platforms.

| Example | Platform | Features | Complexity |
|---------|----------|----------|------------|
| [`stm32f103_basic`](stm32f103_basic/) | STM32F103 (Blue Pill) | Basic signing, verification, flash write | Beginner |
| [`stm32f405_advanced`](stm32f405_advanced/) | STM32F405 | Dual-bank updates, delta patches | Advanced |
| [`nrf52840_ble_ota`](nrf52840_ble_ota/) | nRF52840 DK | BLE OTA with Nordic UART service | Intermediate |
| [`rp2040_qspi`](rp2040_qspi/) | Raspberry Pi Pico | QSPI flash, USB mass storage | Intermediate |
| [`esp32c3_wifi_ota`](esp32c3_wifi_ota/) | ESP32-C3-DevKit | WiFi HTTP OTA with rollback | Intermediate |

## Quick Start

Each example contains:
- `Cargo.toml` - Dependencies for the target platform
- `memory.x` - Linker script defining flash/RAM layout
- `src/main.rs` - Complete working implementation
- `.cargo/config.toml` - Build configuration
- `README.md` - Platform-specific setup instructions

### Building Any Example

```bash
cd examples/stm32f103_basic
cargo build --release

# Or flash directly
cargo embed --release
```

### Required Hardware

| Example | Debugger | Cost |
|---------|----------|------|
| stm32f103_basic | ST-Link V2 (~$3) | $5 total |
| nrf52840_ble_ota | Built-in J-Link | $10 (nRF52840 DK) |
| rp2040_qspi | Picoprobe or SWD | $4 (Pico) |
| esp32c3_wifi_ota | USB-UART bridge | $5 (ESP32-C3-DevKit) |

### Generating Keys

All examples use the same key format:

```bash
# From project root
speck keygen --output examples/shared/test_key.pem \
             --public-key examples/shared/test_key.pub

# Copy public key into example source
xxd -p examples/shared/test_key.pub > examples/stm32f103_basic/src/key.hex
```
