# Initial architecture

## Runtime layers

```text
Terminal backend
  ├── terminal lifecycle (raw mode, alternate screen, mouse capture)
  ├── non-blocking event polling
  └── buffered output
          |
Input snapshot
  ├── held movement keys
  ├── mouse position/buttons
  └── edge-triggered actions
          |
Game simulation (fixed timestep)
  ├── world and entity state
  ├── player movement
  ├── weapons and projectiles
  ├── collision and damage
  └── enemy behavior
          |
Render snapshot (interpolated)
          |
Software framebuffer
  ├── world-to-pixel mapping
  ├── sprites and effects
  └── HUD composition
          |
Half-block terminal encoder
          |
Terminal output
```

## Timing model

Use a fixed simulation step (initial target: 120 Hz) with an accumulator. Rendering is independently scheduled and adaptive. Interpolate between the previous and current simulation states using the accumulator remainder. Clamp large frame deltas after stalls to avoid a spiral of death.

A 120 Hz simulation is a target, not a hard real-time guarantee. If the machine cannot keep up, expose simulation overruns in diagnostics rather than silently dropping correctness.

## Coordinate model

- World coordinates use floating-point values and a consistent world-unit scale.
- The framebuffer uses integer virtual pixels.
- A terminal cell represents two vertically stacked virtual pixels with the upper-half block character.
- Mouse cell coordinates must be converted through the renderer's viewport transform and terminal-cell aspect ratio before deriving world-space aim direction.
- Keep terminal dimensions, framebuffer dimensions and world dimensions separate.

## Renderer

The initial renderer is a software framebuffer encoded into truecolor half-block cells. It should:
- Maintain a previous frame or cell cache to minimize terminal writes.
- Group adjacent cells with identical foreground/background colors.
- Handle resize events and invalidate the cached frame.
- Avoid emitting escape sequences for unchanged cells.
- Keep the gameplay canvas separate from HUD/menu composition.

## Input

Input polling must never block the simulation loop. Track held keys/buttons separately from one-shot press/release events. Mouse capture should be enabled only while the game owns the terminal and disabled during cleanup.

## Reliability

Terminal state restoration must run on all normal error paths. A panic hook or equivalent guard should restore raw mode, mouse capture and alternate screen when possible. Never assume the terminal has a fixed size or pixel aspect ratio.
