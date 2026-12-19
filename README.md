# Project Velocity

A real-time, mouse-aimed terminal shooter built in Rust.

Project Velocity is designed around a custom truecolor terminal renderer, continuous world coordinates, fixed-step simulation, responsive mouse and keyboard input, and a modular combat engine. It is not a turn-based game or a menu-driven ASCII demo.

## Product goals

- Smooth, frame-rate-independent movement and real-time shooting.
- Mouse aiming and keyboard movement, with simultaneous input.
- A custom half-block renderer for colored sub-cell graphics.
- Adaptive rendering with measured FPS and frame-time diagnostics.
- Projectile, collision, damage, enemy AI, particles and effects systems.
- Single-player campaign and survival modes, followed by co-op and PvP networking.
- Graceful terminal restoration on normal exit and errors.

## Engineering principles

1. Simulation must not depend on render FPS.
2. Use a fixed simulation timestep and interpolate render state.
3. Keep terminal I/O buffered; avoid clearing and repainting the entire screen every frame.
4. Treat terminal cell geometry explicitly when converting mouse coordinates to world coordinates.
5. Keep the game engine independent from terminal presentation.
6. Benchmark real terminal emulators; do not promise a fixed FPS on every terminal.

## Initial milestone

The first milestone is a playable engine slice: terminal setup, half-block framebuffer, non-blocking keyboard/mouse input, continuous player movement, aiming, projectiles, basic collision, and an FPS/frame-time HUD.

## Development

Requires stable Rust.

```bash
cargo run
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

See [docs/architecture.md](docs/architecture.md) for the initial architecture and [ROADMAP.md](ROADMAP.md) for staged delivery.
