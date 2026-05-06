# Contributing to Speck

Thank you for your interest in contributing!

## Development Setup

```bash
git clone https://github.com/yourorg/speck
cd speck
cargo build
cargo test
```

## Code Style

- Follow `rustfmt` formatting
- Run `cargo clippy` and fix warnings
- Document public APIs with rustdoc
- Add tests for new functionality

## Testing

- Unit tests in `speck-core/src/`
- Integration tests in `tests/`
- Ensure `no_std` compatibility for core library

## Pull Request Process

1. Fork the repository
2. Create a feature branch
3. Add tests and documentation
4. Ensure CI passes
5. Submit PR with clear description

## Security

Report security issues privately to security@example.com.