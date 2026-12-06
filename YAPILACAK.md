- Copy ve Move'da file mask ve hatırlama
- Sistemdeki rar'ı kullan
- rclone.sh çalıştırmaya bak
- external zip rar ve 7zip olaylarına bak
- overwrite older 2 saniye fark
- zip oluştururken parçalı oluşturma
- %D gibi file list falan parametlerini çıkart ve kontrol et

cargo run --bin ecommander

./scripts/set-version.sh 0.1.1 && RC_REPACK=1 bash ./scripts/package-macos.sh --profile release-test

./scripts/target-diet.sh

cargo update --dry-run
cargo update

./scripts/cargo.sh add -p rc-vfs unrar-rs@0.16.11 --no-default-features --features crypto-rust

I am going to start a new session to reduce context size and API costs.
Before ending this session, create or update the following project documentation files:
- `AGENTS.md`: Project architecture, development rules, coding conventions, build and testing commands, macOS ARM requirements, and important technical constraints.
- `docs/PROJECT_STATE.md`: Current implementation status, completed features, modifications made to the original rCommander codebase, known bugs, unresolved issues, important architectural decisions, and recommended next steps.
- `docs/ARCHITECTURE.md`: Workspace structure, responsibilities of important crates, key source files, event flow, and platform-specific integrations.
Inspect the current source code and git diff before writing these documents. Ensure that the documentation reflects the actual current implementation rather than outdated conversation history.
Keep the documentation concise, factual, and optimized for consumption by a coding agent in a fresh session.
Do not include full source code, verbose conversation history, obsolete approaches, or unnecessary build logs.
Do not modify application source code during this task.


Read AGENTS.md, docs/PROJECT_STATE.md and docs/ARCHITECTURE.md to understand the current project state.
Use the existing source code as the source of truth. Do not assume that the documentation is always up to date.
Only inspect files relevant to the current task. Avoid unnecessary repository-wide scans and large tool outputs.
We will continue developing this project incrementally.