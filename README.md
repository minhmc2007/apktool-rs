# apktool-rs

Experimental Rust port of [apktool](https://ibotpeaches.github.io/Apktool/).

## Status

Decode path (`apktool d`) is partially implemented; build (`apktool b`) is not yet available.
The goal is byte-identical decode output compared with the system `apktool` reference.

## Requirements

- Rust toolchain (edition 2021)
- System `apktool` (used as the reference implementation for parity checks)

## Build and test

```sh
cargo build
cargo test
```

## Usage

```sh
cargo run -- decode -f -o apk.out sample.apk
```
