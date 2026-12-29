# `rust-mc-bot`

A lightweight, safe (zero-`unsafe`), high-performance Minecraft Java Edition stress-testing bot written in Rust.

## Features

- Non-blocking multi-threaded I/O powered by `mio`
- Zero `unsafe` code (`Buf`, VarInt codec, framing, and compression use safe Rust)
- Proper zlib compression & packet framing with partial-read buffering
- Supports TCP (IPv4, IPv6 `[::1]:25565`) and Unix domain sockets (`unix:///path/to/socket`)
- Built-in `--status` ping mode to check server status and protocol response
- Runtime `--protocol <version>` override with centralized packet IDs in [`src/protocol.rs`](src/protocol.rs)

## Build

Requires Rust (`rustc` & `cargo`). See [rustup.rs](https://rustup.rs).

```bash
cargo build --release
```

The binary is written to `target/release/rust-mc-bot`.

## Usage

```bash
./target/release/rust-mc-bot <ip:port or unix:///path> <count> [threads] [--protocol <ver>] [--rate <bots/s>] [--status]
```

Examples:

```bash
# Spawn 500 offline-mode bots on local server (no rate limit by default)
./target/release/rust-mc-bot 127.0.0.1:25565 500

# Optional: limit join rate (e.g. 1 bot every 4 seconds)
./target/release/rust-mc-bot 127.0.0.1:25565 10 1 --rate 0.25

# Ping server status only with protocol override
./target/release/rust-mc-bot 127.0.0.1:25565 1 --status --protocol 772

# IPv6 example with 4 threads
./target/release/rust-mc-bot [::1]:25565 200 4
```

## Updating Protocol / Packet IDs

All protocol constants and packet IDs live in [`src/protocol.rs`](src/protocol.rs).
The default protocol version is `772` (Minecraft 1.21.8). To target a newer version (such as 26.4 / `778` or 26.4.1 / `779`), update the packet IDs in `src/protocol.rs` from Mojang's generated `packets.json` or `PrismarineJS/minecraft-data`.

## Disclaimer

Only use this tool to test servers you own or have explicit permission to test. Online-mode encryption is intentionally not implemented.
