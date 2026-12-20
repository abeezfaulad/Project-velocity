# PROJECT VELOCITY — Master Roadmap

## Product direction

Project Velocity is a real-time terminal-native shooter. The target experience is continuous movement, mouse aiming, responsive combat, readable high-colour visuals and eventually online co-op/PvP. It must feel like an action game rather than a turn-based or menu-driven ASCII demo.

## Engineering rules

- Keep simulation independent from render cadence with a fixed-step update and render interpolation.
- Keep input polling non-blocking and terminal output buffered.
- Define and test the terminal-cell ↔ virtual-pixel coordinate transform.
- Keep game rules independent from terminal rendering and I/O.
- Use deterministic tests for simulation rules; inject seeds/time where randomness is introduced.
- Do not weaken tests or lint rules to obtain a green CI result.
- Treat 120 Hz simulation and 60 FPS rendering as targets until measured on real terminals.
- Do not merge a milestone until CI and its stated acceptance criteria pass.
- Keep multiplayer behind a stable single-player simulation and protocol boundary.

## Phase 0 — Engine qualification (current)

- [x] Establish Rust package and project direction.
- [x] Split input, simulation and renderer modules.
- [x] Add fixed-step loop and interpolated player rendering.
- [x] Add framebuffer and changed-cell output cache.
- [x] Add basic enemy pursuit, projectile damage and score.
- [x] Repair CI source retrieval: use a source archive because the repository's SHA-256 Git object format is incompatible with the default SHA-1 checkout initialization.
- [x] Run rustfmt, all tests, Clippy with warnings denied and the optimized release build in GitHub Actions.
- [x] Fix compile and lint failures at their root causes; CI run #39 passes.
- [x] Add deterministic tests for current combat, enemy archetypes, wave progression and the 48-enemy population cap.
- [x] Invalidate the renderer's changed-cell cache after restart so the game-over overlay cannot remain stale.
- [ ] Restore a strict committed-source rustfmt check; CI currently formats its downloaded source tree before compiling.
- [x] Restore terminal state on partial initialization failure, normal exit and unwinding; document hard-kill limitations.
- [ ] Add automated terminal failure/resize integration tests and qualify multiple terminal emulators.
- [x] Add a repeatable headless benchmark for simulation throughput and buffered renderer work at 80×24, 120×40 and 200×60.
- [ ] Measure physical terminal frame time and output throughput under small, typical and large terminal sizes.

**Exit gate:** all CI jobs pass; gameplay tests cover current mechanics; no known panic/cleanup defect in ordinary exit paths; benchmark results are recorded without overstating performance.

## Phase 1 — Combat foundation

- [x] Introduce explicit player state: health, alive/dead state and damage cooldown.
- [x] Add enemy contact damage with invulnerability windows and deterministic tests.
- [x] Define weapon data and weapon state for sidearm, rifle and shotgun.
- [x] Implement magazines, reserve ammo, reload timing, fire cadence and weapon switching.
- [x] Add directional dash with cooldown and contact-damage immunity while dashing.
- [x] Add player and enemy hit-flash feedback for incoming and outgoing damage.
- [x] Add a clear game-over/restart flow.
- [x] Add focused combat integration coverage for weapon firing, reload, dash and death.

**Exit gate:** the player can take damage, defeat enemies, reload, switch weapons, dash, die and restart; all state transitions are tested.

## Phase 2 — Enemy AI and wave director

- [x] Add grunt, runner and heavy archetypes with distinct data-driven movement, health and contact damage.
- [x] Add telegraphed ranged attacks for heavy and shooter archetypes, plus a five-projectile boss fan.
- [x] Add elite units and a boss encounter once every fifth wave.
- [x] Add finite per-wave spawn budgets with bounded escalation.
- [x] Add obstacle-aware enemy steering with lookahead probes and deterministic detour-side selection.
- [x] Add clear-based wave progression with a 2.5-second inter-wave pause and bounded spawn escalation.
- [ ] Measure and tune the long-run difficulty curve.
- [ ] Separate elite/boss behavior tuning from the current archetype data table.
- [x] Add deterministic tests for enemy profiles, wave progression and the 48-enemy simulation cap.

**Exit gate:** a repeatable survival session can progress through multiple waves with bounded entity counts and predictable difficulty.

## Phase 3 — World systems and single-player modes

- [x] Add arena obstacles with player, enemy and projectile collision response.
- [x] Add health and ammunition pickups with bounded restoration and deterministic drop cadence.
- [x] Add three permanent boss-reward upgrade choices: damage, fire rate and maximum health.
- [x] Add deterministic seeded arena generation with reproducible layouts.
- [ ] Expand the initial arena generator with more layouts and safe-spawn validation.
- [x] Add a defeat summary with wave reached, score and elapsed survival time.
- [x] Add versioned persistent best-run records and a best-score HUD indicator.
- [ ] Add a dedicated survival session menu.
- [x] Add a three-mission boss-gated campaign mode with upgrade rewards and a completion state.
- [ ] Add mission-specific objectives, checkpoints and campaign save/resume.
- [ ] Add versioned settings, key rebinding and campaign save/resume.

**Exit gate:** complete playable survival loop and a small campaign slice, with persistence and reproducible world generation.

## Phase 4 — Game feel and presentation

- [x] Add muzzle flashes and bounded muzzle/death particle bursts.
- [ ] Add projectile trails, impact particles and richer death effects.
- [ ] Add screen shake and hit-stop only where they preserve input responsiveness.
- [ ] Improve sprite-like terminal rendering, palette and contrast.
- [ ] Add optional terminal audio where supported, with a silent fallback.
- [ ] Add key rebinding, accessibility options and terminal capability detection.
- [ ] Profile renderer batching, dirty regions and frame pacing before optimizing.

**Exit gate:** effects remain readable at multiple terminal sizes and do not cause unacceptable input or frame-time regressions.

## Phase 5 — Multiplayer architecture and modes

- [ ] Specify versioned network messages and session lifecycle.
- [ ] Build an authoritative server simulation and validation boundary.
- [ ] Add client prediction and snapshot interpolation.
- [ ] Add reconnect, timeout, disconnect and abuse handling.
- [ ] Implement co-op first, then PvP after combat balance and server authority are qualified.
- [ ] Add latency/loss simulation tests and protocol compatibility tests.

**Exit gate:** multiplayer sessions remain authoritative and recover predictably under realistic latency and disconnect conditions.

## Phase 6 — Release qualification

- [ ] Test Linux, macOS and Windows terminal behavior where CI runners permit.
- [ ] Test multiple terminal emulators, Unicode widths, truecolor fallback and resize behavior.
- [ ] Add reproducible benchmarks and performance regression thresholds based on measured baselines.
- [ ] Add end-to-end smoke tests, dependency review and release artifact checks.
- [ ] Complete user guide, controls reference, troubleshooting and architecture docs.
- [ ] Publish versioned release artifacts and changelog.

**Exit gate:** documented compatibility matrix, passing CI, reproducible release build and no unresolved release-blocking defects.

## Current execution order

1. Finish Phase 0 terminal cleanup, strict source-format policy and real-terminal performance qualification.
2. Add combat hit feedback without changing tested damage or weapon semantics.
3. Expand Phase 2 with enemy attack patterns, elite variants and boss encounter tuning.
4. Build complete survival and campaign loops before networking.
5. Profile and qualify before release claims.
