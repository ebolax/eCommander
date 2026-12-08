# Changelog

Notable changes to eCommander are documented here.

## 1.0.0 - 2026-12-08

### Initial release

eCommander's first major release, developed and maintained by
[ebolax](https://github.com/ebolax). Based on
[rCommander](https://github.com/degoya/rCommander), originally developed by
Alexander Herling / DEGOYA.digital, and distributed under GPL-3.0-or-later.

### Features

- Two-panel file management for macOS on Apple Silicon, with an English interface.
- Tabs, folder trees, thumbnails, Git status, custom column sets and workspaces.
- Local and remote file operations over SFTP, FTP and FTPS, with queues, transfer masks,
  conflict handling and copy verification.
- SSH connection management, encrypted credential storage, and embedded local and SSH terminals.
- Archive browsing, packing and extraction, including optional encryption and numbered volumes
  for supported formats. RAR creation uses a separately configured executable.
- File search, duplicate detection, directory synchronization, built-in content comparison,
  checksums and multi-rename.
- Configurable shortcuts, internal commands, User Commands, Start menu entries and button bars.
- External viewer and editor integration, with watched local copies for remote editing.
- Native macOS context menus with Open With, Finder reveal, Get Info, Quick Look, Share
  and Services for eligible local items.
- macOS file icons, file clipboard integration, native drag and drop, application pickers
  and a native theme color panel.
- Copy and Move protection when both panels show the same folder on the same backend.
- Command-line/file-list focus switching that preserves the command draft.

### Documentation

- English README covering installation and build instructions, macOS integrations,
  working behavior and current limitations.
- Complete internal-command catalogue and Start menu Program parameter reference.
- Gatekeeper first-launch instructions and an app-specific quarantine-removal command.
