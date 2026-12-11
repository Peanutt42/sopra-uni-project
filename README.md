<!-- markdownlint-disable html -->

# Sopra versenken - Ship happens (hennig-peter)

<br>

<div align="center">
 <img src="./assets/icon_full_res.png" alt="sopra logo" width="200px" height="200px">
</div>

<br>

This project is under the [MIT LICENSE](./LICENSE).

All third-party licenses are listed in [assets/LICENSES.md](./assets/LICENSES.md).

## SphynxEngine

My own custom game engine written in rust. (original game-engine only repo is <https://github.com/Peanutt42/SphynxEngine> / <https://codeberg.org/Peanutt42/SphynxEngine>)

Summary of the most important dependencies:

- `wgpu` for a low-level cross-platform graphics API (also runnable in browsers with WebGL/WebGPU support)
- `naga` WGSL/WESL shader validation and reflection
- `hecs` ECS (Entity-Component-System) Architecture
- `egui` for both development debug ui as well as game ui
- `cgmath-next` math library (source-compatible with `cgmath`, but that is unmaintained)
- `hot-lib-reloader` for hot-reloading game logic while the game stays running
- `serde`/`serde_json` for serialization/deserialization, used for snapshots while hot-reloading and for configuration and save files with JSON

## Project structure

<!-- tree --gitignore -n --dirsfirst with extra filtering + comments -->

```bash
assets                           # all assets are bundled into executable at comp-time
├── audio
├── fonts
├── help_page_screenshots
├── models
├── shaders
└── LICENSES.md                  # licenses for all third-party assets
crates                           # engine subsystems
├── audio                        # rodio/cpal audio
├── core                         # handles engine lifetime
├── derive_vertex_attrib         # proc-macro that generate vertex layout reflection
├── egui                         # egui wgpu render loop integration
├── hecs_component               # custom component reflection system on top of HECS
│   ├── src
│   └── tests
├── hecs_component_derive        # proc-macro for said component reflection
├── input                        # input handling of winit window
├── logging                      # engine+game logging
├── rendering                    # wgpu renderer: 3D + egui UI
│   ├── shaders                  # wesl shader glue of engine structs
│   └── src
├── web                          # entry point for web version
│   ├── src
│   │   └── lib.rs
│   ├── Cargo.toml
│   ├── index.html
│   └── Trunk.toml
├── wesl                         # wesl shader compilation to wgsl
└── wesl_include                 # proc-macro to compile wesl code to wgsl
game
├── examples                     # thunder event client+server (local testing)
│   ├── thunder_event_client.rs
│   └── thunder_event_server.rs
├── src
│   ├── ai                       # ai strategy: placement + attack
│   ├── platform                 # platform specific: config & game loading/saving
│   ├── rendering                # how game assets are rendered
│   ├── screens                  # screens: Start, Game, End, etc.
│   └── ui                       # ui widgets
└── tests
src
└── main.rs
Cargo.lock
Cargo.toml
flake.lock
flake.nix                        # nix flake for: devShell, packaging, installing, testing, formatting
justfile                         # common useful dev commands
LICENSE                          # MIT, see assets for third-party stuff
README.md
rust-toolchain.toml
```

## Sopra Ship Happens

### How to run without installation (simplest way)

Simply go to <https://sopra.peternhennig.de/> and run the latest preview build.

(Uses WASM and WebGL/WebGPU)

### How to compile and run / what dependencies and tools are needed

#### Using Nix (install nix the package manager at <https://nixos.org/download/>)

The easiest and fastest way on linux is using the provided `flake.nix`:

```bash
nix run github:Peanutt42/sopra-uni-project # this clones the repo automatically
# (using the github mirror as the gitlab repo is not public)

# for a local repo clone:
nix run .

# or if you just want to compile:
nix build .
```

For development, the `flake.nix` provides a devShell:

```bash
nix develop # or run direnv allow if you have direnv installed
```

#### Manual compiling

Platforms:

The project has been testet to compile and run on Linux and Windows. MacOS should work too but I have no way to test that.
If you have problems running the game, it runs in the browser too: <https://sopra.peternhennig.de/>

Dependencies for compiling:

- cargo and rustc: 1.97.1 or newer, latest stable or nightly works (nightly is required for faster dev builds using `./.cargo/fast_dev_config.toml`, i test on `rustc 1.102.0-nightly`)
- pkgconfig
- alsa (alsa, alsa-lib, alsa-dev, depending on your package manager)

Runtime dependencies:

- wayland
- libxkbcommon
- vulkan-loader
- libx11
- libxcursor
- libxrandr
- libxi

Optional dev dependencies (not at all needed if you dont intend on using them):

- just
- mold
- parallel
- wgsl-analyzer
- sccache
- cargo-hack
- codebook
- tombi
- trunk (for smaller .wasm files use up to date version 0.22+! \<0.22 does not have gzip compression yet)

Then you can compile and run:

```bash
cargo run --profile production
# or if you just want to compile:
cargo build --profile production
```

### Available commands for fast development (justfile)

```bash
$ just --list
Available recipes:
    build-web *extra_args                   # Build the web crate bundle into web/dist
    check                                   # Run all checks/tests
    check-dev *extra_cargo_args             # Runs clippy on the entire project using the fast dev cargo configuration (mold linker + cranelift codegen-backend)
    check-dev-all *extra_cargo_args         # Runs clippy on the entire project with every possible feature combination (requires cargo-hack)
    check-formatting                        # Checks formatting of entire rust code and errors on incorrect formatting
    check-typos                             # Check for typos using codebook (needs to be installed)
    check-web *extra_args                   # Run clippy on the entire project using the wasm target
    check-web-all *extra_args               # Run clippy on the entire project with every possible feature combination (except for hot-reload which is unsupported) using the wasm target. requires cargo-hack
    default                                 # List all commands available
    fmt                                     # Format entire project
    run-dev-hotreloadable *extra_cargo_args # Runs the game/engine with hot-reload enabled, will rebuild the game lib when change is detected
    serve-web *extra_args                   # Serve web on http://localhost:8080
    test-dev-all *extra_cargo_args          # Runs all tests of the entire project with every possible feature combination (requires cargo-hack)
```

> [!NOTE]
> When running the game manually without the justfile with the `hot-reload` feature enabled, make sure you have ran `cargo b -p game --features hot-reload` before
> (the `libgame.so` needed by the `hot-reload` feature is only build when explicitly requesting it. the justfile commands to automatically request it)

### Installation (on NixOS)

Include flake input:

```nix
{
    inputs = {
        sopra_ship_happens = {
            # using the github mirror as the gitlab repo is not public
            url = "github:Peanutt42/sopra-uni-project";
            inputs.nixpkgs.follows = "nixpkgs";
        };
    };
}
```

Include the package:

```nix
environment.systemPackages = [
    inputs.sopra_ship_happens.packages.${pkgs.stdenv.hostPlatform.system}.default
];
```

(or use the provided nixpkgs overlay `inputs.sopra_ship_happens.overlays.default` and just use package `sopra_ship_happens`)

## Contributing (what to check before committing)

How to format entire project:

```bash
just fmt # or "nix fmt"
```

To verify formatting of entire project:

```bash
just check-formatting # or "nix fmt -- --fail-on-change"
```

How to run checks/tests on entire project: (both clippy warnings and tests, both with every feature combination on every supported target)

```bash
nix flake check
```

To run just the tests:

```bash
cargo test --all
# or for every feature combination
just test-dev-all
```

How to run typo checking standalone (already runs in `nix flake check`):

```bash
codebook-lsp lint . # or run "just check-typos"
```
