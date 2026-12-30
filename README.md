# Fast Leaf Decay (WASM)

Fast Leaf Decay accelerates the normal decay of natural leaves after their support is removed. Install the `fast_leaf_decay` package where the world runs, in the integrated game or on the dedicated Horizon server. It takes effect when the package is enabled. It adds no items, blocks, or client assets.

The mod queues naturally decaying leaves after block changes and waits about eight advancing level ticks before processing them. It checks the current state, protects persistent leaves and any leaf with a face-connected path of up to six blocks to support, then asks Horizon for a vanilla random tick. The game still handles removal, fluid behavior, and loot. A zero `minecraft:random_tick_speed` disables the acceleration.

Acceleration applies to blocks in `#minecraft:leaves` with vanilla `distance` and `persistent` properties and a compatible random tick. Support comes from `#minecraft:prevents_nearby_leaf_decay`, which includes vanilla logs. The mod uses loaded chunks only. If a potential support path crosses into an unloaded chunk or the queue fills, affected leaves fall back to ordinary ticking. Existing unattended foliage is not scanned. The mod processes up to 16 checks per dimension per advancing tick and keeps up to 4,096 positions per dimension. Under load or at chunk borders, decay can take longer. The native reference's delay settings are not included.

## Build and install

Use Horizon SDK `32847fd831fbc510add5a2596e3350a8df2d0790` for game 26.4.1 and Mod API 0.2. Install the Horizon mod CLI and Rust 1.99.1 with the WebAssembly target and Rust source component. Run these commands from this folder.

```sh
export CARGO_BUILD_JOBS=1
export CARGO_PROFILE_HORIZON_WASM_OPT_LEVEL=2
export CARGO_PROFILE_HORIZON_WASM_CODEGEN_UNITS=16
cargo +1.99.1 horizon-mod build --wasm
cargo +1.99.1 horizon-mod check
cargo +1.99.1 test --locked
cargo +1.99.1 clippy --locked --all-targets -- -D warnings
```

The build hydrates the pinned SDK into `.horizon/sdk` and prints the package path. Install the resulting `.hmod` in the game's or server's `horizon-mods/` directory and enable `mod.fast_leaf_decay:true` in `horizon-mods.txt`. Restart the world host after changing the installed package.

## Showcase

Create a dedicated flat test server with the world name `fast_leaf_decay_showcase` on `127.0.0.1:25611`, install the package, and start it. Run the fixture against that server.

```sh
python3 tools/showcase.py /path/to/showcase-server --launcher /path/to/horizon-server
```

The fixture sets spawn to `(0, 66, 6)`. Take the axe from the chest and break the west log at `(4, 66, 8)`. The six natural leaves should decay. In the next row at `z=12`, the birch log at the far end continues supporting the leaves after the west log is removed. The persistent leaf between the rows stays.
