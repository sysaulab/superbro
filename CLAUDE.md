# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

Rust terminal platformer ("superbro"): single binary crate, edition 2021. Runs a 60 FPS ASCII platformer in the terminal using ratatui + crossterm, with optional gilrs gamepad input. Stages are data-driven TOML files containing metadata, physics constants, and an ASCII tilemap.

## Build / run / check

- Build: `cargo build`
- Run (default stage): `cargo run`
- Run a specific stage: `cargo run -- stages/stage_01.toml` (first CLI arg is the stage path)
- Type-check without building: `cargo check`
- Format: `cargo fmt`
- Lint: `cargo clippy`
- Tests: there are no automated tests in this crate (`cargo test` only type-checks the binary). `cargo run` is the practical smoke test; it requires a real terminal (raw mode + alternate screen) and cannot run headlessly.

## Architecture

Module split (all under `src/`):

- `main.rs` — entry point: parses the stage arg, enables raw mode + alternate screen, constructs `InputManager` and `World`, runs the 60 Hz tick loop. On `restart_pressed` it reloads the stage file and recreates `World`. Ctrl-Q/Esc quits.
- `input.rs` — `InputManager::poll()` merges gilrs gamepad state with a keyboard fallback. Because most terminals don't emit reliable key-up events, keyboard keys are kept alive for a 140 ms "hold window" from the last press/repeat. Exposes an `InputState` (directions, run, jump held/pressed edges, restart/quit).
- `level.rs` — `Level::load_from_file` parses a `StageFile` (serde + toml) and builds a `Tile` grid plus `SpawnPoint`s from the ASCII `map.layout`. Legend is documented in the stage file's comments. `Tile` solidity/slope helpers (`is_solid`, `is_slope`). `get_tile` treats out-of-bounds X as solid walls and Y below the map as empty (bottomless pit). `bump_offsets` drives block-hit animations.
- `physics.rs` — `World` owns `Level`, `Player`, entities, particles, score, coins, timer, camera. `World::tick` handles timers, particles, death/win freeze, then `update_player` (coyote time, jump buffering, P-meter, acceleration/skidding, slopes, collision), `update_entities` (enemy AI, AABB interactions, stomps, shells, pickups), and goal/pit checks. Player collision has separate X/Y resolution with slope surfaces, semisolid one-way platforms, and ceiling block-bump behavior.
- `render.rs` — `draw` splits the frame into a HUD and a `StageViewport`, updates the camera, and renders tiles/entities/player sprite/particles/banner via ratatui buffer writes.

Stage data (`stages/stage_01.toml`): `[meta]` (name, author, time_limit, colors), `[physics]` (all movement constants), `[map].layout` (ASCII grid). Adding a level means adding a TOML file; the legend maps characters to tiles/spawns. Physics tuning lives entirely in the stage file—no hardcoded movement constants.

Coordinate model: 1 tile = 1 world unit; origin top-left, Y grows downward. Player dimensions differ by power (`Small` 1.6×1.8, `Super` 1.6×2.7). Camera `camera_x/y` are top-left of the viewport in world space, updated with horizontal look-ahead.