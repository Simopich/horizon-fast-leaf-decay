# Port notes

The published native reference uses the registry ID `fastleafdecay`. The independent server-side package in this folder uses `fast_leaf_decay`. See [NOTICE](NOTICE) for upstream references and licensing.

The pinned SDK provides the complete leaf random-tick path. An authoritative `block_changed` notification schedules transitions to `persistent=false,distance=7` and also detects support removal next to already eligible leaves. The work queue runs at `level_tick_post` and discards tasks for unloaded dimensions. The support check uses the exact vanilla support tag and six-step face connectivity to guard against a distance value that has yet to react to a newly placed log. The final mutation is `LevelRef::block_random_tick`, which uses the game's leaf behavior, including the decay veto and loot handling.

The package uses a fixed delay, has no options screen, and depends on standard leaf state and tag conventions. An unavailable chunk, a full queue, or a leaf behavior that declines an engine random tick falls back to ordinary ticking. Existing leaves are picked up when they become eligible during subsequent block changes. The port provides no background world scan.

## Improvement for the porter

Add a leaf-decay recipe to the generated implementation briefs. Resolve the current leaf support tag and check for the block-change, post-level, and native random-tick APIs in the pinned SDK before proposing custom removal or drops. Include a runtime fixture that pairs a six-leaf unsupported row with an equally long row held by a second log, and check the random tick and block drop game rules. Also report the effective WASM compiler flags. The CLI currently forces one codegen unit, so different packages' heavy WASM compiles should run serially on a memory-constrained machine.

## Verification

- Rust 1.99.1 formatting, four unit tests, and Clippy with warnings denied passed.
- The standalone optimized WASM build, project check, and `.hmod` check passed against SDK `32847fd`. The package declares Mod API 0.2 and server side only. The first build was killed under concurrent memory pressure and the serial retry passed.
- An isolated Horizon 26.4.1 dedicated server (`a397cae`) loaded the package as its only mod. The unmodded comparison retained an unsupported natural leaf at distance seven. With the package, all six unsupported leaves in the test row decayed, the alternate-support row stayed intact at distances one through six, and the persistent leaf stayed.
- The server fixture held leaves at random tick speed zero. Two batches of 144 unsupported leaves decayed, with vanilla item drops appearing only when `minecraft:block_drops` was enabled. A frozen test retained a queued leaf until the game resumed. A leaf in the Nether decayed after its log was removed.
- The flat showcase was saved with dry spawn at `(0, 66, 6)`. Runtime verification used a serial Linux dedicated server. Integrated and mobile runtimes were outside this test run.
