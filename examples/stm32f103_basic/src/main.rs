//! STM32F103 Basic Example - Signed Firmware Updates
//!
//! This example demonstrates:
//! - Flash trait implementation for STM32F103
//! - Verifying signed firmware on boot
//! - Receiving and applying OTA updates
//!
//! Hardware: STM32F103C8T6 (Blue Pill) or compatible
//! Flash Layout:
//!   0x0800_0000 - 0x0800_1FFF: Bootloader (8KB)
//!   0x0800_2000 - 0x0800_DFFF: Application (48KB)
//!   0x0800_E000 - 0x0800_EFFF: Speck Slot 0 (4KB)
//!   0x0800_F000 - 0x0800_FFFF: Metadata (4KB)

#![no_std]
#![no_main]

use core::mem::MaybeUninit;

use cortex_m::asm::delay;
use cortex_m_rt::entry;
use defmt::*;
use defmt_rtt as _;
use panic_halt as _;
use stm32f1xx_hal::{flash::FlashWriter, pac, prelude::*};

use speck_core::{Flash, FlashError, KeySlot, PageId, SpeckManager, StorageConfig};

/// Ed25519 public key for signature verification
/// Generate with: `speck keygen --output key.pem --public-key key.pub`
/// Then convert: `xxd -p key.pub`
const PUBLIC_KEY: [u8; 32] = [
    // Replace with your actual public key bytes
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
    0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
    0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
];

/// STM32F103 NOR Flash implementation
pub struct Stm32f103Flash {
    writer: FlashWriter<'static>,
}

impl Stm32f103Flash {
    pub fn new(writer: FlashWriter<'static>) -> Self {
        Self { writer }
    }
}

impl Flash for Stm32f103Flash {
    const PAGE_SIZE: usize = 1024;
    const NUM_PAGES: usize = 64;

    fn erase_page(&mut self, page: PageId) -> Result<(), FlashError> {
        let page_num = page.index() as u16;

        self.writer
            .erase_page(page_num)
            .map_err(|_| FlashError::EraseFailed)?;

        info!("Erased page {}", page.index());
        Ok(())
    }

    fn write(&mut self, offset: usize, data: &[u8]) -> Result<(), FlashError> {
        // STM32F1 requires half-word (16-bit) writes
        if offset % 2 != 0 || data.len() % 2 != 0 {
            return Err(FlashError::Unaligned);
        }

        let flash_addr = 0x0800_0000 + offset;

        self.writer
            .write(flash_addr as u32, data)
            .map_err(|_| FlashError::WriteFailed)?;

        Ok(())
    }

    fn read(&self, offset: usize, buf: &mut [u8]) -> Result<(), FlashError> {
        let flash_addr = (0x0800_0000 + offset) as *const u8;

        for (i, byte) in buf.iter_mut().enumerate() {
            *byte = unsafe { flash_addr.add(i).read_volatile() };
        }

        Ok(())
    }
}

#[entry]
fn main() -> ! {
    info!("Speck STM32F103 Example Starting...");

    // Get peripherals
    let dp = pac::Peripherals::take().unwrap();
    let cp = cortex_m::Peripherals::take().unwrap();

    // Clock setup
    let mut flash = dp.FLASH.constrain();
    let rcc = dp.RCC.constrain();
    let clocks = rcc
        .cfgr
        .use_hse(8.MHz())
        .sysclk(72.MHz())
        .freeze(&mut flash.acr);

    let mut delay = cp.SYST.delay(&clocks);

    // GPIO for status LED (PC13 on Blue Pill)
    let mut gpioa = dp.GPIOA.split();
    let mut gpioc = dp.GPIOC.split();
    let mut led = gpioc.pc13.into_push_pull_output(&mut gpioc.crh);
    led.set_high(); // LED off (inverted on Blue Pill)

    // UART for debug output (PA9=TX, PA10=RX)
    let tx = gpioa.pa9.into_alternate_push_pull(&mut gpioa.crh);
    let rx = gpioa.pa10.into_floating_input(&mut gpioa.crh);

    let serial = stm32f1xx_hal::serial::Serial::new(
        dp.USART1,
        (tx, rx),
        &mut afio.mapr,
        stm32f1xx_hal::serial::Config::default()
            .baudrate(115200.bps())
            .word_length(stm32f1xx_hal::serial::WordLength::DataBits8)
            .parity(stm32f1xx_hal::serial::Parity::ParityNone)
            .stop_bits(stm32f1xx_hal::serial::StopBits::STOP1),
        &clocks,
    );

    info!("Clocks configured: {} MHz", clocks.sysclk().raw() / 1_000_000);

    // Initialize flash writer
    let flash_writer = flash.parts.writer;
    let flash_impl = Stm32f103Flash::new(flash_writer);

    // Speck configuration
    // Using last 8KB of flash for Speck storage
    let config = StorageConfig {
        slot_count: 1,
        slot_size: 4096,
        metadata_offset: 0xF000, // Page 60-61
    };

    // Initialize Speck manager
    let mut speck = match SpeckManager::new(flash_impl, config) {
        Ok(sm) => sm,
        Err(e) => {
            error!("Failed to initialize Speck: {:?}", e);
            panic!("Speck init failed");
        }
    };

    // Load trusted public key
    speck.trust_key(KeySlot::Primary, &PUBLIC_KEY);
    info!("Loaded public key");

    // Check for pending updates
    if speck.has_update_pending() {
        info!("Update pending, attempting to apply...");

        match speck.apply_update() {
            Ok(_) => {
                info!("Update applied successfully!");

                // Blink LED rapidly to indicate success
                for _ in 0..10 {
                    led.toggle();
                    delay.delay_ms(100_u16);
                }

                // Reset to boot into new firmware
                info!("Rebooting...");
                cortex_m::peripheral::SCB::sys_reset();
            }
            Err(e) => {
                error!("Failed to apply update: {:?}", e);
                // Continue with current firmware
            }
        }
    }

    // Verify current application
    match speck.verify_current_app() {
        Ok(true) => {
            info!("Application signature VALID");
            led.set_low(); // LED on = good
        }
        Ok(false) => {
            error!("Application signature INVALID!");
            led.set_high(); // LED off = bad
            // Could enter recovery mode here
        }
        Err(e) => {
            error!("Verification error: {:?}", e);
        }
    }

    // Main application loop
    info!("Entering main loop");

    let mut counter = 0u32;
    loop {
        delay.delay_ms(1000_u16);
        counter += 1;

        // Blink LED to show we're alive
        if counter % 2 == 0 {
            led.toggle();
        }

        // Print heartbeat
        if counter % 5 == 0 {
            info!("Heartbeat: count={}", counter);
        }

        // TODO: Check for OTA trigger (button press, UART command, etc.)
    }
}

// Placeholder for OTA reception - would be called from interrupt
#[allow(dead_code)]
fn handle_ota_chunk(_offset: usize, _data: &[u8]) {
    // Write incoming OTA data to Speck slot
}
