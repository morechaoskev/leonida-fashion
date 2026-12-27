#!/bin/sh
# Builds WardrobeFashion.asi: the mod in one file that runs without VIper. `src/standalone.rs` starts it.
# (`cargo build --release` builds the DLL for VIper instead.)
set -e
cd "$(dirname "$0")"
# These take the place of the flags in .cargo/config.toml: this file has an entry point, VIper's has none.
RUSTFLAGS="-C link-arg=/ENTRY:DllMain -C link-arg=/NODEFAULTLIB -C link-arg=/DYNAMICBASE" \
    cargo build --release --locked --features asi --target-dir target/asi
cp target/asi/x86_64-pc-windows-msvc/release/viper_wardrobe_fashion.dll target/WardrobeFashion.asi
echo "target/WardrobeFashion.asi"
