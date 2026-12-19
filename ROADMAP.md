# Project Velocity roadmap

## Phase 0 — Foundation
- [x] Establish project direction and engineering constraints
- [x] Create minimal Rust package
- [ ] Establish terminal lifecycle and safe cleanup
- [ ] Add renderer framebuffer and half-block output
- [ ] Add input polling for keyboard and mouse
- [ ] Add frame-time and FPS instrumentation

## Phase 1 — Playable combat slice
- [ ] Continuous movement with acceleration and friction
- [ ] Mouse-to-world coordinate mapping
- [ ] Aim direction and fire cooldown
- [ ] Projectile lifecycle and collision
- [ ] Basic target/enemy behavior
- [ ] Health, damage and hit feedback

## Phase 2 — Game feel
- [ ] Particle effects and muzzle flashes
- [ ] Screen shake and impact feedback
- [ ] Multiple weapons and reload behavior
- [ ] Enemy archetypes and wave director
- [ ] Arena obstacles and collision response

## Phase 3 — Full single-player game
- [ ] Procedural arenas and campaign missions
- [ ] Boss encounters
- [ ] Progression, upgrades and save data
- [ ] Audio support where terminal/platform capabilities permit
- [ ] Settings, accessibility and key rebinding

## Phase 4 — Multiplayer
- [ ] Authoritative server simulation
- [ ] Session and lobby lifecycle
- [ ] Co-op mode
- [ ] PvP mode
- [ ] Prediction, interpolation and lag compensation

## Phase 5 — Qualification and release
- [ ] Unit, integration and property tests
- [ ] Performance benchmarks across terminal emulators
- [ ] Input and terminal cleanup testing
- [ ] Documentation, packaging and release automation
