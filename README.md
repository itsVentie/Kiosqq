# Kiosqq

A personal desktop launcher and toolbox. Keep all your own apps in one place—categorized

## Features

- **Single-window hub** with search and category filters
- **One-click install & updates** with live download progress
- **SHA-256 verification** before replacing binaries
- **Safe Windows updates** (renames running executables to `.old` before swapping)
- **Lightweight & fast** — native Rust binary with minimal memory footprint

## Getting Started

```bash
git clone https://github.com/itsventie/kiosqq.git
cd kiosqq
cargo run --release
```

## Built With

* `eframe` / `egui` — native GUI
* `tokio` / `reqwest` — async downloads & streaming
* `sha2` / `hex` — integrity checks
* `serde` / `serde_json` — manifest & local state management
* `directories` — OS-appropriate storage paths