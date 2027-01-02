# apktool-rs

Rust port of [apktool](https://ibotpeaches.github.io/Apktool/).

Decode (`apktool d`) is partially implemented; build (`apktool b`) is not yet available. Output is intended to match system `apktool` byte for byte.

## Build and test

Requires Rust (edition 2021). Parity checks also require system `apktool` and Python 3.

```sh
cargo build
cargo test
```

## Usage

```sh
cargo run -- decode -f -o apk.out sample.apk
```

Compare decoded output with system `apktool`:

```sh
scripts/parity.sh sample.apk
```

## Benchmark

Decoding `SecSettings.apk` (120.9 MB) with the Samsung OneUI framework, run on a phone CPU (Samsung Exynos 1480):

| Tool | Wall time |
|---|---:|
| Java Apktool 3.1.0 | 28.764s |
| Rust release | 5.983s |

Rust release was 4.81x faster in wall time on this run.
