# eCommander

![eCommander](crates/rcommander/resources/brand/eCommander-logo.png)

A two-panel file manager in the tradition of Total Commander and Double Commander, written in
Rust. Based on rCommander, with the pane-internal viewer disabled.

- Two panels with tabs; each panel shows either the file list or a terminal. The lists offer a
  folder tree, thumbnails, git status, your own column sets, and refresh themselves when a
  folder changes.
- SSH servers and network drives in the drive bar, next to the local drives; each open server
  connection has a button there that leads back to it or disconnects it.
- A small SSH connection manager: servers, keys, credentials, login scripts and one-time codes
  for two-factor logins, stored encrypted behind an optional master password.
- Copying local to remote and remote to remote over SFTP and FTP/FTPS, with Total Commander's
  rename masks; multi-rename; files on a server open for editing through a local copy whose
  saves go back up. SSH connections can go through jump hosts, forward ports and log in with
  OpenSSH user certificates.
- Your own commands, a Start menu, button bars with icons (and Total Commander's .bar files) and internal
  associations; find files inside archives, duplicate files and a disk usage view; archives
  changed in place.
- Colour themes for the whole window and the terminal, built in or your own, switched from the
  command palette or a key, and a theme per connection so each server's panel and terminal stand out.
- Workspaces: both panels' tabs, servers and terminals saved under a name and brought back in
  one step.
- Every action is also available to AI agents through a built-in MCP server.
- In English, German, French and Spanish.

Website: <https://ecommander.app>

## Status

Early development: expect rough edges and changes between releases.

This fork is **macOS on Apple Silicon only**; Windows and Linux packaging code has been removed.

## Download

Every release is on [GitHub Releases](https://github.com/ebolax/eCommander/releases), and the
current one on [ecommander.app](https://ecommander.app):

- **macOS, Apple Silicon**: unzip it and move `eCommander.app` to *Applications*. The app is not
  notarised, so open it the first time with a right-click and *Open*.

## Building from source

```bash
git clone https://github.com/ebolax/eCommander.git
cd eCommander
cargo build --release --locked -p ecommander
```

The pinned Rust toolchain installs itself on the first build (`rust-toolchain.toml`). For a
packaged `.app`, run:

```bash
scripts/package-macos.sh
```

## Contributing

Bug reports and ideas are welcome as issues.

## Privacy

eCommander collects nothing about you and has no telemetry and no crash reports. Its settings,
connections, keys and credentials stay in its database on your computer, the secrets encrypted.

- **Update check**: by default eCommander asks github.com once a day whether a new version is out.
  GitHub sees your IP address and the version you run, as with any download; the request carries
  nothing else. Turn it off under Settings > Updates; *Check now* still works.
- **Connections**: eCommander reaches a server, a mirror or an inventory system only when you set
  it up or open it.
- **MCP**: the built-in MCP server listens on your own computer only (127.0.0.1) and needs its
  access token. An AI agent you connect passes what it reads through eCommander to the provider
  of its AI client, possibly in another country; the rights under Settings > MCP server decide
  what it may read. eCommander itself contains no AI.

## Trademarks

Total Commander, Double Commander and macOS are trademarks or names of their respective owners,
used here only to describe eCommander. eCommander is an independent project, not affiliated with,
endorsed or sponsored by any of them.

## Licence

Copyright © 2026 eCommander Contributors

eCommander is free software: you may pass it on and change it under the terms of the GNU General
Public License, version 3 or (at your option) any later version, see [LICENSE](LICENSE). It is
distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY, without even the implied
warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE, to the extent permitted by
applicable law.
