- README.md ayarla
- github-actions ayarla
- release dmg, zip ve source code olacak şekilde ayarla
- FTP SSH falan olaylarını dene

cargo run --bin ecommander

./scripts/set-version.sh 1.0.0 && RC_REPACK=1 bash ./scripts/package-macos.sh --profile release-test
./scripts/set-version.sh 1.0.0 && RC_REPACK=1 bash ./scripts/package-macos.sh --profile release

./scripts/cargo.sh build -p ecommander --release

./scripts/target-diet.sh

cargo update --dry-run
cargo update

./scripts/cargo.sh add -p rc-vfs unrar-rs@0.16.11 --no-default-features --features crypto-rust

Read docs/AGENTS.md, docs/PROJECT_STATE.md and docs/ARCHITECTURE.md to understand the current project state.
Use the existing source code as the source of truth. Do not assume that the documentation is always up to date.
Only inspect files relevant to the current task. Avoid unnecessary repository-wide scans and large tool outputs.
We will continue developing this project incrementally.