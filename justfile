# SPDX-License-Identifier: GPL-3.0-only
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

# Sets the version in Cargo.toml and Cargo.lock and refreshes outputHashes.json.
bump version:
    bash "$(just wimp-dir)/scripts/version.sh" bump {{version}}

# Bumps, commits, tags v<version>, pushes branch and tag; CI builds the packages.
release version: lint test
    bash "$(just wimp-dir)/scripts/version.sh" release {{version}}

# Refreshes outputHashes.json, the Nix hashes of the git dependencies in Cargo.lock.
hashes:
    bash "$(just wimp-dir)/scripts/version.sh" hashes

# Moves wimp to its newest commit.
wimp:
    cargo update --package wimp
    bash "$(just wimp-dir)/scripts/version.sh" hashes

# Builds the browser version into target/web.
web:
    bash "$(just wimp-dir)/scripts/web.sh" stich-gui stich

# wimp's checkout, where the scripts are that wimp's applications share.
[private]
wimp-dir:
    @cargo metadata --format-version 1 --locked | jq -r '.packages[] | select(.name == "wimp") | .manifest_path | rtrimstr("/Cargo.toml")'
