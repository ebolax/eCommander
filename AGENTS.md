# eCommander Development Rules

- This is a Rust workspace using Iced 0.14.
- Preserve existing architecture and conventions.
- Inspect relevant modules before editing.
- Prefer minimal changes over large refactors.
- Keep macOS ARM compatibility.
- Do not replace Iced.
- Reuse existing file operation infrastructure.
- Run cargo check after modifications.
- Run relevant cargo tests.
- Explain changes and remaining limitations.
- Never silently remove existing functionality.

## Build and Testing Rules

- Never run release builds during development.
- Use `cargo check -p ecommander` for validation.
- Run tests only for affected crates.
- Use `cargo run -p ecommander` for GUI testing.
- Never run `cargo clean` unless explicitly requested.
- Preserve incremental compilation artifacts.
- Do not rebuild or sign plugins unnecessarily.
- Do not package DMG files during development.
- Use native aarch64-apple-darwin compilation.