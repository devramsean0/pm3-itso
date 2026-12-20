default:
    @just --list

# Run pre-commit hooks on all files, including autoformatting
pre-commit-all:
    pre-commit run --all-files

# Run 'cargo run' on the project
run *ARGS:
    cargo run {{ARGS}}

# Run 'bacon' to run the project (auto-recompiles)
watch *ARGS:
	bacon --job run -- -- {{ ARGS }}

# Cross-compile the fb build for a 32-bit ARM board (e.g. Raspberry Pi), using the Nix devShell's
# cross gcc. Defaults to the musl target: a fully static binary with no dependency on the
# device's libc (or libc version) at all - the safe choice for old or unknown target systems.
# Pass the gnueabihf triple instead if your device has a modern-enough glibc and you'd rather
# dynamically link against it (smaller binary); that target needs patchelf afterwards, since
# nixpkgs' cross gcc bakes in a Nix-store ld.so/rpath that won't exist on the target device.
build-arm target="armv7-unknown-linux-musleabihf":
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build --release --target {{target}} --no-default-features --features fb
    if [[ "{{target}}" == *gnueabihf ]]; then
        patchelf --set-interpreter /lib/ld-linux-armhf.so.3 --remove-rpath \
            target/{{target}}/release/pm3-itso
    fi

run-emu:
    cargo run --features emu