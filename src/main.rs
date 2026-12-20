mod game;
mod input;
mod renderer;
mod save;

use std::{
    io,
    time::{Duration, Instant},
};

use crossterm::{
    cursor::{Hide, Show},
    event::{self, DisableMouseCapture, EnableMouseCapture, Event},
    execute,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};

use game::Game;
use input::InputState;
use renderer::Renderer;
use save::{RunRecord, save_best_run};

const TARGET_FPS: u32 = 60;
const FIXED_HZ: f32 = 120.0;

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let mut out = io::stdout();
        if let Err(error) = execute!(
            out,
            EnterAlternateScreen,
            EnableMouseCapture,
            Hide,
            Clear(ClearType::All)
        ) {
            let _ = execute!(out, Show, DisableMouseCapture, LeaveAlternateScreen);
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
    let mut best_score = save::load_best_run()
        .ok()
        .flatten()
        .map_or(0, |record| record.score);
    let campaign_mode = std::env::args().any(|argument| argument == "--campaign");
    let mut game = if campaign_mode {
        Game::new_campaign(width, height)
    } else {
        Game::new(width, height)
    };
    game.best_score = best_score;
    let mut run_saved = false;
    let mut input = InputState::default();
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
                    game.player.x = game
                        .player
                        .x
                        .min(f32::from(width.saturating_sub(1)).max(1.0));
                    game.player.y = game
                        .player
                        .y
                        .min((f32::from(height.saturating_sub(2)) * 2.0).max(1.0));
                }
                event => {
                    if !input.handle(event) {
                        return Ok(());
                    }
                }
            }
        }

        while accumulator >= fixed_dt {
            game.update(fixed_dt, width, height, &input);
            if !game.alive && !run_saved {
                let record = RunRecord {
                    score: game.score,
                    wave: game.wave,
                    elapsed_millis: (game.elapsed * 1_000.0).round() as u64,
                    arena_seed: game.arena_seed,
                };
                if save_best_run(&record).is_ok() {
                    best_score = best_score.max(record.score);
                    game.best_score = best_score;
                }
                run_saved = true;
            }
            if !game.alive && input.restart_requested {
                game = if campaign_mode {
                    Game::new_campaign(width, height)
                } else {
                    Game::new(width, height)
                };
                game.best_score = best_score;
                run_saved = false;
                renderer.invalidate();
            }
            input.clear_commands();
            accumulator -= fixed_dt;
        }

        renderer.present(&mut out, &game, accumulator / fixed_dt, fps, frame_ms)?;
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
