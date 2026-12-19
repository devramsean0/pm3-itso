A template Rust project with fully functional and no-frills Nix support, as well as builtin VSCode configuration to get IDE experience without any manual setup (just [install direnv](https://nixos.asia/en/direnv), open in VSCode and accept the suggestions). It uses [crane](https://crane.dev/), via [rust-flake](https://github.com/juspay/rust-flake).

> [!NOTE]
> If you are looking for the original template based on [this blog post](https://srid.ca/rust-nix)'s use of `crate2nix`, browse from [this tag](https://github.com/srid/pm3-itso/tree/crate2nix). The evolution of this template can be gleaned from [releases](https://github.com/srid/pm3-itso/releases).

## Usage

You can use [omnix](https://omnix.page/om/init.html)[^omnix] to initialize this template:
```
nix run nixpkgs#omnix -- init github:srid/pm3-itso -o ~/my-rust-project
```

[^omnix]: If initializing manually, make sure to:
    - Change `name` in Cargo.toml.
    - Run `cargo generate-lockfile` in the nix shelld

## Adapting this template

- There are two CI workflows, and one of them uses Nix which is slower (unless you configure a cache) than the other one based on rustup. Pick one or the other depending on your trade-offs.

## This app

A basic multi-screen [Ratatui](https://ratatui.rs) TUI with three screens (Home, Tasks,
Settings), navigated with `Tab`/`Shift+Tab`, the arrow keys, or `1`/`2`/`3`; `q` quits.

```bash
# Dev: renders to your terminal via crossterm
cargo run

# Production: renders to a Linux framebuffer device via mousefood
cargo run --features fb -- --framebuffer /dev/fb0
```

The `fb` feature swaps the rendering backend for
[mousefood](https://github.com/ratatui/mousefood)'s `EmbeddedBackend`, writing pixels to
the framebuffer device (`src/fb.rs`); keyboard input still comes from the controlling tty
via crossterm in both modes, so it works from a bare Linux console with no X/Wayland
session running. Writing to `/dev/fb0` typically requires membership in the `video` group
or root.

### Cross-compiling for a 32-bit ARM board (e.g. Raspberry Pi)

```bash
just build-arm        # builds with nixpkgs' cross gcc, from inside `nix develop`
```

Both produce `target/armv7-unknown-linux-gnueabihf/release/pm3-itso` with the `fb` feature
enabled. `build-arm` links against nixpkgs' own (fairly recent) glibc build and patches the
binary's interpreter/rpath back to the standard FHS locations with `patchelf`, since nixpkgs
otherwise bakes in Nix store paths that won't exist on the target device; if that glibc turns
out to be newer than what's on your board, you'll see a `GLIBC_x.xx not found` error at
startup, at which point `cross-build-arm` is the safer bet, since its Docker images pin an
older glibc chosen for broad compatibility.

## Development (Flakes)

This repo uses [Flakes](https://nixos.asia/en/flakes) from the get-go.

```bash
# Dev shell
nix develop

# or run via cargo
nix develop -c cargo run

# build
nix build
```

We also provide a [`justfile`](https://just.systems/) for Makefile'esque commands to be run inside of the devShell.

## Tips

- Run `nix flake update` to update all flake inputs.
- Run `nix --accept-flake-config run github:juspay/omnix ci` to build _all_ outputs.
- [pre-commit] hooks will automatically be setup in Nix shell. You can also run `pre-commit run -a` manually to run the hooks (e.g.: to autoformat the project tree using `rustfmt`, `nixpkgs-fmt`, etc.).

## Discussion

- [Zulip](https://nixos.zulipchat.com/#narrow/stream/413950-nix)

## See Also

- [nixos.wiki: Packaging Rust projects with nix](https://nixos.wiki/wiki/Rust#Packaging_Rust_projects_with_nix)


# Adding Images
`magick in.bmp -type truecolor -define bmp:format=bmp3 out.bmp` and place it in images/