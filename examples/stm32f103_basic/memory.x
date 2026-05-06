MEMORY
{
  /* Flash memory */
  FLASH (rx) : ORIGIN = 0x08000000, LENGTH = 64K

  /* SRAM */
  RAM (rwx) : ORIGIN = 0x20000000, LENGTH = 20K
}

/* Speck storage layout on STM32F103 */
/* Total: 64KB flash, 1KB pages */
/* Pages 0-7 (8KB): Bootloader */
/* Pages 8-61 (54KB): Main Application */
/* Page 62 (1KB): Speck Download Slot */
/* Page 63 (1KB): Speck Metadata */

_speck_slot_start = 0x0800F800;    /* Page 62 */
_speck_metadata_start = 0x0800FC00; /* Page 63 */

_stack_top = ORIGIN(RAM) + LENGTH(RAM);
