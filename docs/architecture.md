# Engine architecture

## Runtime modules

- \`input.rs\`: non-blocking terminal event translation and held-key state.
- \`game.rs\`: deterministic fixed-step gameplay state, player motion, projectiles, enemy spawning/chase behavior and hit resolution.
- \`renderer.rs\`: software virtual-pixel framebuffer, half-block encoding and changed-cell output cache.
- \`main.rs\`: terminal lifecycle, fixed-step accumulator, event pump, best-run persistence and render scheduling.
- \`save.rs\`: versioned best-run record encoding, validation and state-file replacement.

The simulation uses world coordinates where each terminal cell is two virtual pixels tall. Input stores terminal-cell coordinates; the game converts the pointer to the same virtual-pixel space before calculating aim.

## Timing

The loop targets a 120 Hz fixed simulation step and 60 FPS presentation. Frame deltas are capped to avoid an unbounded catch-up spiral. Rendering interpolates player position between the previous and current simulation snapshots. These rates are targets, not hard real-time guarantees. `cargo run --release --bin velocity-bench` runs 1,200 simulation ticks and 180 buffered render frames at 80×24, 120×40 and 200×60. It reports simulation ticks/second, render CPU time/frame and generated output bytes. This is a headless CPU/buffer benchmark only; it does not measure terminal emulator presentation, display latency or physical terminal throughput.

## Rendering

The framebuffer stores two independently colored virtual pixels per terminal cell. The renderer maps each pair to the Unicode upper-half block (\`▀\`), with the upper pixel as foreground and lower pixel as background. A previous-cell cache suppresses unchanged scene writes and is invalidated on terminal resize and after restarting, so transient game-over overlay text cannot survive into a new run. Four deterministic seed-generated arena obstacles block player movement, enemy movement and both projectile classes. `Game::new_seeded` accepts an explicit 64-bit seed; the default constructor derives a stable seed from terminal dimensions so layouts are reproducible. Defeated enemies contribute to a deterministic pickup cadence; health pickups restore at most 20 health without exceeding the cap, while ammunition pickups add 12 reserve rounds up to per-weapon limits. Defeat displays a compact run summary with wave reached, score, elapsed survival time and the arena seed. Defeating a boss pauses the run for a choice among three permanent run upgrades: +1 weapon damage (capped), faster fire cadence (capped), or +20 maximum health with a heal. The renderer draws short muzzle flashes and bounded transient particles for firing and enemy defeats; the particle list is capped to prevent runaway allocation.

The current renderer still performs a full software scene composition each frame. Further optimization should profile terminal output first, then consider color-run batching and dirty-region tracking. HUD output is currently a separate overlay.

## Gameplay slice

The current slice includes continuous normalized movement, mouse aiming, automatic fire while the left button is held, projectile lifetime and bounds cleanup, periodic enemy spawning, simple enemy pursuit, enemy health and score on defeat. Player health starts at 100; an enemy within the contact radius deals 20 damage, with a 0.75-second damage cooldown. At zero health the player enters a dead state, movement and new firing stop, and enemies/projectiles continue to update. Combat currently has three data-configured weapons: a 12-round sidearm, 30-round rifle and six-round five-pellet shotgun. Each has independent magazine/reserve ammunition, fire cadence and reload duration. Reloading is timed and transfers only available reserve rounds. Weapon selection wraps in either direction. A directional dash lasts 0.13 seconds, has a 1.15-second cooldown and prevents contact damage while active. Reload completion remains bound to the weapon that began reloading even if the player switches weapons. After defeat, Enter creates a fresh run using the current viewport dimensions. The first wave director advances every 24 seconds. It increases spawn pressure over time and cycles a deterministic archetype mix: grunts are balanced (20 contact damage), runners are fast and fragile (12 contact damage), and heavies are slow with high health and heavy contact damage (30). Archetype identity drives movement speed, contact damage and renderer presentation. Grunts, runners and heavies are joined by ranged shooters, elite units and a boss. Shooter/heavy attacks use a visible windup before a directed projectile; the boss fires a five-shot fan after a longer warning. A boss is scheduled once per fifth wave. Each wave has a finite spawn budget that grows with wave number and is capped. Heavy enemies acquire the player within 24 virtual pixels, show a 0.55-second warning windup, then launch a 12-damage projectile at 34 virtual pixels per second with a 2.6-second cooldown. The warning changes the heavy enemy's color, and hostile projectiles use a distinct red visual. Projectile hits share the player's 0.75-second damage cooldown and are consumed on contact, including during dash immunity. A short enemy hit-flash timer highlights successful player hits, while a separate player damage-flash timer makes incoming damage visible without changing combat timing. The active enemy population is capped at 48 to bound simulation and rendering work if a player survives while avoiding combat.

Collision is intentionally simple circle-distance testing in virtual-pixel coordinates. It is a prototype rule, not yet a general broad-phase/narrow-phase collision framework.

## Reliability boundaries

The terminal guard restores raw mode, mouse capture, cursor visibility and alternate-screen state on normal return and Rust unwinding. The main loop polls input without blocking and handles terminal resize events. A hard process kill or terminal crash can still prevent cleanup.

## Next engine work

1. Introduce a dedicated world/viewport transform and configurable terminal aspect correction.
2. Add dedicated enemy steering/pathfinding and inter-wave pacing.
3. Build a campaign mission mode and a dedicated survival session menu.
4. Add versioned settings and key rebinding.
5. Add terminal-emulator compatibility and physical frame-time measurements before claiming sustained frame rates.
6. Add panic-path and resize integration tests where the platform permits them.

## Campaign mode

Run `cargo run -- --campaign` to start a three-mission campaign. Bosses at waves 5, 10 and 15 advance the mission sequence. Each intermediate boss offers the same three permanent run upgrades as survival mode; defeating the third boss ends the campaign with a completion screen. Campaign mode is currently selected by a command-line flag and does not yet include unique mission objectives or checkpoint resume.

## Persistence

The versioned best-run record is stored under `$XDG_STATE_HOME/project-velocity/best-run.v1`, falling back to `$HOME/.local/state/project-velocity/best-run.v1`. The record includes score, wave, elapsed milliseconds and arena seed. The writer only replaces a lower-scoring record and writes through a temporary file before renaming. Invalid or unknown-version records are ignored at startup and can be replaced by a later valid run.
