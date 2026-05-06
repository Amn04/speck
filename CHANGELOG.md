# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2024-01-15

### Added
- Production-ready error handling with `thiserror`
- Structured logging with `tracing`
- Improved delta algorithm with COPY/INSERT operations
- Transaction journaling for atomic updates
- Wear leveling policies
- Anti-rollback protection via monotonic version counters
- Hardware revision locking
- CRC32 integrity checks independent of signatures
- Comprehensive CLI with subcommands
- Integration test suite
- CI/CD pipeline with GitHub Actions
- Benchmark suite for delta operations

### Changed
- Module format version 2 with extended header
- Separated into `speck-core` and `speck-cli` crates
- Improved flash simulation with erase tracking
- Better key parsing (hex strings or files)

### Security
- Constant-time signature verification
- Protected against downgrade attacks
- Validated flash write constraints

## [0.1.0] - 2024-01-01

### Added
- Initial proof-of-concept
- Basic Ed25519 signing/verification
- Simple byte-granular delta
- Flash simulation
- Basic CLI