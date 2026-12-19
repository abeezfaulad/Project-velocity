# Project Velocity

A real-time, mouse-aimed terminal shooter built in Rust. Project Velocity uses continuous world coordinates, fixed-step simulation, simultaneous keyboard/mouse input and a custom truecolor half-block renderer. It is not a turn-based or menu-driven ASCII game.

## Current playable slice

- WASD/arrow movement with normalized diagonal speed.
- Mouse aiming and automatic fire while holding the left mouse button.
- Projectile motion, lifetime and viewport cleanup.
- Periodic pursuing enemies with health and score.
- Player health, enemy contact damage, temporary damage immunity and death state.
- 120 Hz fixed-step simulation target and 60 FPS presentation target.
- Interpolated player rendering and a changed-cell terminal output cache.
- FPS/frame-time HUD and terminal resize handling.
- Terminal state restoration on normal exit and unwinding.

This is an early engine prototype. Weapon variety, reloads, dash, advanced enemy behaviors, effects, campaign/survival progression and networking are not implemented yet.

## Build and run

Requires stable Rust.

\`\`\`bash
cargo run
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
\`\`\`

Controls: WASD or arrow keys to move, mouse to aim, hold left mouse button to fire, Escape to quit.

## Engineering principles

1. Simulation must not depend on render FPS.
2. Keep terminal input non-blocking and terminal output buffered.
3. Treat terminal cells and virtual pixels as distinct coordinate spaces.
4. Keep gameplay simulation independent from terminal presentation.
5. Benchmark terminal emulators; 60 FPS is a target, not a universal guarantee.

See [docs/architecture.md](docs/architecture.md) and [ROADMAP.md](ROADMAP.md).
