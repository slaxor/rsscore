test:
    cargo test --workspace

build:
    cargo build --workspace --release

doc:
    cargo doc --workspace --no-deps --open

fmt:
    cargo fmt --all

lint:
    cargo clippy --workspace --all-targets -- -D warnings

fix:
    cargo clippy --workspace --all-targets --fix --allow-dirty
    cargo fmt --all

run *args:
    cargo run -p stich-gui -- {{args}}

# Engrave a LilyPond file as stich shows it, into a PPM image.
engrave in out="out.ppm" width="1000":
    cargo run --release -p stich --example engrave -- {{in}} {{out}} {{width}}

# Read LilyPond files and print them as stich writes them.
roundtrip +files:
    cargo run -p stich --example roundtrip -- {{files}}

# Remake the music font from Bravura (needs fontTools).
font bravura:
    python3 font/subset.py {{bravura}} lib/assets/stich-music.otf

# Write every example as stich does and engrave it with LilyPond.
check-ly:
    #!/usr/bin/env bash
    set -euo pipefail
    out="$(mktemp -d)"
    for f in examples/*.ly; do
      name="$(basename "${f}" .ly)"
      cargo run -q -p stich --example roundtrip -- "${f}" > "${out}/${name}.ly"
      lilypond --loglevel=WARNING -o "${out}/${name}" "${out}/${name}.ly"
    done
    echo "engraved into ${out}"
