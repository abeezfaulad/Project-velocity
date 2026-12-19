# Engine architecture

## Runtime modules

- \`input.rs\`: non-blocking terminal event translation and held-key state.
- \`game.rs\`: deterministic fixed-step gameplay state, player motion, projectiles, enemy spawning/chase behavior and hit resolution.
- \`renderer.rs\`: software virtual-pixel framebuffer, half-block encoding and changed-cell output cache.
- \`main.rs\`: terminal lifecycle, fixed-step accumulator, event pump and render scheduling.

The simulation uses world coordinates where each terminal cell is two virtual pixels tall. Input stores terminal-cell coordinates; the game converts the pointer to the same virtual-pixel space before calculating aim.

## Timing

The loop targets a 120 Hz fixed simulation step and 60 FPS presentation. Frame deltas are capped to avoid an unbounded catch-up spiral. Rendering interpolates player position between the previous and current simulation snapshots. These rates are targets, not hard real-time guarantees.

## Rendering

The framebuffer stores two independently colored virtual pixels per terminal cell. The renderer maps each pair to the Unicode upper-half block (\`▀\`), with the upper pixel as foreground and lower pixel as background. A previous-cell cache suppresses unchanged scene writes and is invalidated on terminal resize.

The current renderer still performs a full software scene composition each frame. Further optimization should profile terminal output first, then consider color-run batching and dirty-region tracking. HUD output is currently a separate overlay.

## Gameplay slice

The current slice includes continuous normalized movement, mouse aiming, automatic fire while the left button is held, projectile lifetime and bounds cleanup, periodic enemy spawning, simple enemy pursuit, enemy health and score on defeat. Player health starts at 100; an enemy within the contact radius deals 20 damage, with a 0.75-second damage cooldown. At zero health the player enters a dead state, movement and new firing stop, and enemies/projectiles continue to update.

Collision is intentionally simple circle-distance testing in virtual-pixel coordinates. It is a prototype rule, not yet a general broad-phase/narrow-phase collision framework.

## Reliability boundaries

The terminal guard restores raw mode, mouse capture, cursor visibility and alternate-screen state on normal return and Rust unwinding. The main loop polls input without blocking and handles terminal resize events. A hard process kill or terminal crash can still prevent cleanup.

## Next engine work

1. Add deterministic simulation tests for projectile/enemy collisions, spawn behavior and bounds.
2. Introduce a dedicated world/viewport transform and configurable terminal aspect correction.
3. Add player health, enemy contact damage, weapons and effects as separate systems.
4. Add terminal-emulator benchmarks before claiming a sustained frame rate.
5. Add panic-path and resize integration tests where the platform permits them.
