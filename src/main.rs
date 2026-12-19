use std::{
    collections::HashSet,
    io::{self, Write},
    time::{Duration, Instant},
};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind,
        MouseButton, MouseEventKind,
    },
    execute, queue,
    style::{Color, Print, SetBackgroundColor, SetForegroundColor},
    terminal::{
        self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen,
    },
};
use glam::Vec2;

const TARGET_FPS: u32 = 60;
const FIXED_HZ: f32 = 120.0;
const PLAYER_SPEED: f32 = 30.0;
const BULLET_SPEED: f32 = 75.0;
const FIRE_INTERVAL: f32 = 0.12;

#[derive(Clone, Copy, Default)]
struct Pixel {
    color: Option<Color>,
}

struct Bullet {
    position: Vec2,
    velocity: Vec2,
    lifetime: f32,
}

struct Game {
    player: Vec2,
    aim: Vec2,
    bullets: Vec<Bullet>,
    keys: HashSet<KeyCode>,
    mouse_cell: (u16, u16),
    firing: bool,
    fire_cooldown: f32,
    elapsed: f32,
}

impl Game {
    fn new(width: u16, height: u16) -> Self {
        let world_height = f32::from(height.saturating_sub(1)) * 2.0;
        Self {
            player: Vec2::new(f32::from(width) * 0.5, world_height * 0.5),
            aim: Vec2::X,
            bullets: Vec::new(),
            keys: HashSet::new(),
            mouse_cell: (width / 2, height / 2),
            firing: false,
            fire_cooldown: 0.0,
            elapsed: 0.0,
        }
    }

    fn handle_event(&mut self, event: Event) -> bool {
        match event {
            Event::Key(key) => {
                if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release {
                    return false;
                }
                match key.kind {
                    KeyEventKind::Press | KeyEventKind::Repeat => {
                        self.keys.insert(key.code);
                    }
                    KeyEventKind::Release => {
                        self.keys.remove(&key.code);
                    }
                }
            }
            Event::Mouse(mouse) => {
                self.mouse_cell = (mouse.column, mouse.row);
                match mouse.kind {
                    MouseEventKind::Down(MouseButton::Left) => self.firing = true,
                    MouseEventKind::Up(MouseButton::Left) => self.firing = false,
                    _ => {}
                }
            }
            Event::Resize(_, _) => {}
            _ => {}
        }
        true
    }

    fn update(&mut self, dt: f32, width: u16, height: u16) {
        self.elapsed += dt;
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);

        let mut direction = Vec2::ZERO;
        if self.keys.contains(&KeyCode::Char('w')) || self.keys.contains(&KeyCode::Up) {
            direction.y -= 1.0;
        }
        if self.keys.contains(&KeyCode::Char('s')) || self.keys.contains(&KeyCode::Down) {
            direction.y += 1.0;
        }
        if self.keys.contains(&KeyCode::Char('a')) || self.keys.contains(&KeyCode::Left) {
            direction.x -= 1.0;
        }
        if self.keys.contains(&KeyCode::Char('d')) || self.keys.contains(&KeyCode::Right) {
            direction.x += 1.0;
        }
        if direction.length_squared() > 0.0 {
            self.player += direction.normalize() * PLAYER_SPEED * dt;
        }

        let max_x = f32::from(width.saturating_sub(1));
        let max_y = f32::from(height.saturating_sub(2)) * 2.0;
        self.player.x = self.player.x.clamp(1.0, max_x.max(1.0));
        self.player.y = self.player.y.clamp(1.0, max_y.max(1.0));

        let target = Vec2::new(
            f32::from(self.mouse_cell.0),
            f32::from(self.mouse_cell.1) * 2.0 + 1.0,
        );
        let delta = target - self.player;
        if delta.length_squared() > 0.001 {
            self.aim = delta.normalize();
        }

        if self.firing && self.fire_cooldown <= 0.0 {
            self.bullets.push(Bullet {
                position: self.player + self.aim * 1.5,
                velocity: self.aim * BULLET_SPEED,
                lifetime: 1.5,
            });
            self.fire_cooldown = FIRE_INTERVAL;
        }

        for bullet in &mut self.bullets {
            bullet.position += bullet.velocity * dt;
            bullet.lifetime -= dt;
        }
        self.bullets.retain(|b| {
            b.lifetime > 0.0
                && b.position.x >= 0.0
                && b.position.x < f32::from(width)
                && b.position.y >= 0.0
                && b.position.y < f32::from(height) * 2.0
        });
    }
}

struct Renderer {
    width: u16,
    height: u16,
    pixels: Vec<Pixel>,
}

impl Renderer {
    fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            pixels: vec![Pixel::default(); usize::from(width) * usize::from(height) * 2],
        }
    }

    fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        self.pixels = vec![Pixel::default(); usize::from(width) * usize::from(height) * 2];
    }

    fn clear(&mut self) {
        self.pixels.fill(Pixel::default());
    }

    fn set(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || x >= i32::from(self.width) || y >= i32::from(self.height) * 2 {
            return;
        }
        let index = y as usize * usize::from(self.width) + x as usize;
        self.pixels[index].color = Some(color);
    }

    fn draw(&mut self, game: &Game) {
        self.clear();

        // Subtle star field, deterministic so it does not flicker.
        for i in 0..48_i32 {
            let x = (i * 37 + 11) % i32::from(self.width.max(1));
            let y = (i * 19 + 7) % i32::from((self.height * 2).max(1));
            self.set(x, y, Color::Rgb { r: 30, g: 42, b: 60 });
        }

        for bullet in &game.bullets {
            self.set(
                bullet.position.x.round() as i32,
                bullet.position.y.round() as i32,
                Color::Rgb { r: 255, g: 210, b: 100 },
            );
        }

        let px = game.player.x.round() as i32;
        let py = game.player.y.round() as i32;
        self.set(px, py, Color::Rgb { r: 90, g: 220, b: 255 });
        self.set(px - 1, py, Color::Rgb { r: 40, g: 130, b: 220 });
        self.set(px + 1, py, Color::Rgb { r: 40, g: 130, b: 220 });
        self.set(px, py - 1, Color::Rgb { r: 160, g: 245, b: 255 });

        let ax = (game.player.x + game.aim.x * 4.0).round() as i32;
        let ay = (game.player.y + game.aim.y * 4.0).round() as i32;
        self.set(ax, ay, Color::Rgb { r: 255, g: 110, b: 120 });
    }

    fn present(&self, out: &mut impl Write, fps: f32, frame_ms: f32) -> io::Result<()> {
        for row in 0..self.height {
            queue!(out, MoveTo(0, row))?;
            for col in 0..self.width {
                let upper = self.pixels[(usize::from(row) * 2) * usize::from(self.width)
                    + usize::from(col)]
                    .color
                    .unwrap_or(Color::Black);
                let lower = self.pixels[(usize::from(row) * 2 + 1) * usize::from(self.width)
                    + usize::from(col)]
                    .color
                    .unwrap_or(Color::Black);
                queue!(
                    out,
                    SetForegroundColor(upper),
                    SetBackgroundColor(lower),
                    Print('▀')
                )?;
            }
        }

        if self.height > 0 {
            queue!(
                out,
                MoveTo(0, self.height - 1),
                SetForegroundColor(Color::White),
                SetBackgroundColor(Color::Black),
                Print(format!(
                    " VELOCITY  |  {:.0} FPS  |  {:.2} ms  |  WASD move  |  mouse aim  |  LMB fire  |  ESC quit ",
                    fps, frame_ms
                ))
            )?;
        }
        queue!(out, SetForegroundColor(Color::Reset), SetBackgroundColor(Color::Reset))?;
        out.flush()
    }
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let mut out = io::stdout();
        if let Err(error) = execute!(out, EnterAlternateScreen, EnableMouseCapture, Hide, Clear(ClearType::All)) {
            let _ = terminal::disable_raw_mode();
            return Err(error);
        }
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let mut out = io::stdout();
        let _ = execute!(out, Show, DisableMouseCapture, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

fn main() -> anyhow::Result<()> {
    let _terminal = TerminalGuard::enter()?;
    let (mut width, mut height) = terminal::size()?;
    let mut renderer = Renderer::new(width, height);
    let mut game = Game::new(width, height);
    let fixed_dt = 1.0 / FIXED_HZ;
    let target_frame = Duration::from_secs_f64(1.0 / f64::from(TARGET_FPS));
    let mut previous = Instant::now();
    let mut accumulator = 0.0_f32;
    let mut fps_timer = Instant::now();
    let mut rendered_frames = 0_u32;
    let mut fps = 0.0_f32;
    let mut frame_ms = 0.0_f32;
    let mut out = io::stdout();

    loop {
        let frame_start = Instant::now();
        let elapsed = frame_start.duration_since(previous).as_secs_f32();
        previous = frame_start;
        accumulator += elapsed.min(0.25);

        while event::poll(Duration::ZERO)? {
            match event::read()? {
                Event::Resize(new_width, new_height) => {
                    width = new_width;
                    height = new_height;
                    renderer.resize(width, height);
                    game.player.x = game.player.x.min(f32::from(width.saturating_sub(1)));
                    game.player.y = game.player.y.min(f32::from(height.saturating_sub(2)) * 2.0);
                }
                other => {
                    if !game.handle_event(other) {
                        return Ok(());
                    }
                }
            }
        }

        while accumulator >= fixed_dt {
            game.update(fixed_dt, width, height);
            accumulator -= fixed_dt;
        }

        renderer.draw(&game);
        renderer.present(&mut out, fps, frame_ms)?;
        rendered_frames += 1;

        if fps_timer.elapsed() >= Duration::from_secs(1) {
            fps = rendered_frames as f32 / fps_timer.elapsed().as_secs_f32();
            rendered_frames = 0;
            fps_timer = Instant::now();
        }
        frame_ms = frame_start.elapsed().as_secs_f32() * 1000.0;

        let spent = frame_start.elapsed();
        if spent < target_frame {
            std::thread::sleep(target_frame - spent);
        }
    }
}
