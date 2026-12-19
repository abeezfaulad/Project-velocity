# Project Velocity

A real-time, mouse-aimed terminal shooter built in Rust. Project Velocity uses continuous world coordinates, fixed-step simulation, simultaneous keyboard/mouse input and a custom truecolor half-block renderer. It is not a turn-based or menu-driven ASCII game.

## Current playable slice

- WASD/arrow movement with normalized diagonal speed.
- Mouse aiming and automatic fire while holding the left mouse button.
- Projectile motion, lifetime and viewport cleanup.
- Periodic pursuing enemies with health and score.
- Player health, enemy contact damage, temporary damage immunity and death state.
- Three weapons: sidearm, rapid-fire rifle and spread shotgun, each with its own magazine and reserve pool.
- Timed reloads, automatic empty-magazine reload, weapon switching and directional dash with cooldown.
- Six enemy archetypes: grunt, runner, heavy, ranged shooter, elite and a boss on every fifth wave. Attacks have visible windups; bosses fire a five-projectile fan.
- Deterministic wave spawn budgets, seeded procedural arena layouts with obstacle collision, and health/ammo pickups dropped during combat.
- A headless performance smoke benchmark for simulation throughput and buffered rendering work.
- A survival run summary on defeat showing wave reached, score, elapsed time and arena seed.
- Versioned persistent best-run records, with the best score shown in the HUD.
- Three permanent boss-reward upgrades: weapon damage, fire rate and maximum health.
- A three-mission boss-gated campaign mode, started with `cargo run -- --campaign`.
- Short muzzle flashes and bounded particle bursts on firing and enemy defeat.
- 120 Hz fixed-step simulation target and 60 FPS presentation target.
- Interpolated player rendering and a changed-cell terminal output cache.
- FPS/frame-time HUD and terminal resize handling.
- Brief player/enemy hit flashes for readable damage feedback.
- Terminal state restoration on normal exit and unwinding.

This remains an early engine prototype. Advanced survival pacing, campaign progression, presentation effects and networking remain open. Terminal emulator behavior and sustained frame-time performance still require qualification.

## Build and run

Requires stable Rust.

```bash
cargo run
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo run --release --bin velocity-bench
cargo run -- --campaign
```

Controls: WASD/arrows move; mouse aims; hold left mouse to fire; R reloads; Q/E or mouse wheel switches weapons; Space dashes; Escape quits. After defeating a boss, choose upgrade 1 (damage), 2 (fire rate) or 3 (vitality). Press Enter after defeat to restart.

## Engineering principles

1. Simulation must not depend on render FPS.
2. Keep terminal input non-blocking and terminal output buffered.
3. Treat terminal cells and virtual pixels as distinct coordinate spaces.
4. Keep gameplay simulation independent from terminal presentation.
5. Benchmark terminal emulators; 60 FPS is a target, not a universal guarantee.

See [docs/architecture.md](docs/architecture.md) and [ROADMAP.md](ROADMAP.md).
