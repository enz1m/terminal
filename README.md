# Terminal

Run local shells and SSH sessions in a native terminal. Built with [enzUI](https://github.com/enz1m/enzui).

[Terminal on enzim.dev](https://enzim.dev/apps/terminal)

<table>
  <tr>
    <td align="center"><a href="docs/screenshots/window-light.png"><img src="docs/screenshots/window-light.png" width="390" alt="Terminal with two split panes, light"></a><br><sub>Light</sub></td>
    <td align="center"><a href="docs/screenshots/window-dark.png"><img src="docs/screenshots/window-dark.png" width="390" alt="Terminal with two split panes, dark"></a><br><sub>Dark</sub></td>
  </tr>
  <tr>
    <td align="center"><a href="docs/screenshots/desktop-moss.webp"><img src="docs/screenshots/desktop-moss.webp" width="390" alt="Terminal beside Text, moss colours"></a><br><sub>Terminal beside Text, moss colours</sub></td>
    <td align="center"><a href="docs/screenshots/desktop-dusk.webp"><img src="docs/screenshots/desktop-dusk.webp" width="390" alt="Terminal beside Text, dusk colours"></a><br><sub>Terminal beside Text, dusk colours</sub></td>
  </tr>
</table>

Click a screenshot to enlarge. The screenshots show example data.

## Features

- Tabs, pinned sessions and restored workspace metadata.
- Native PTYs, scrollback, selection, clipboard and links.
- SSH profiles with strict host trust and private credentials.

## Install with Flatpak

Run these commands on an x86-64 Linux desktop with Flatpak.

```sh
flatpak remote-add --user --if-not-exists enzim https://flatpak.enzim.dev/enzim.flatpakrepo
flatpak install --user enzim dev.enzim.Terminal
```

If the launcher opens an older build, see [Flatpak troubleshooting](https://enzim.dev/docs/apps#install-with-flatpak).

## Build and run

Use Rust **1.99.1** (minimum **1.95**), a C/C++ toolchain and pkg-config.
Linux UI builds need Wayland/XKB, GLib/GIO, fontconfig and Vulkan/EGL development support.
Local sessions need a shell and PTY support; SSH sessions use OpenSSH.

```sh
git clone https://github.com/enz1m/terminal.git
cd terminal
cargo build --locked
cargo run --locked
```

Dependencies pin public [enzUI source](https://github.com/enz1m/enzui)
and its matching public foundation forks. No sibling framework checkout is needed.
Wayland is enabled by default; use `--features x11` when X11 support is needed.
Use `cargo build --release --locked` for an optimized binary.

## Files and desktop integration

Use `enzim-terminal --working-directory /absolute/path` to open a project directory. This accepts a directory as data, not a shell command. Terminal does not register as a document editor.

## Requirements and limits

SSH requires OpenSSH and explicit trust for new hosts. A restored session starts a new shell; it cannot restore an old process. Shell startup files and host utilities remain under user control.

Shared enzUI theme settings apply live. Translations are under `assets/locales`;
locale coverage varies.

The terminal engine and parser use pinned public
[Alacritty](https://github.com/enz1m/enzim-alacritty) and
[VTE](https://github.com/enz1m/enzim-vte) forks. Their source, upstream history,
licenses and patch notes live in those repositories.

## Development

```sh
cargo fmt --all -- --check
ICED_TEST_BACKEND=software cargo test --locked --all-targets -- --test-threads=1
cargo clippy --locked --all-targets -- -D warnings
```

Keep tests for durable workflows, data integrity, resource ownership and security
boundaries. See [contributing](CONTRIBUTING.md).

Licensed under [MIT](LICENSE); retained dependency notices and licenses apply to
third-party code and assets.

## Community

Questions, ideas or something to show? Join the [enzimOS forum](https://forum.enzim.dev).
