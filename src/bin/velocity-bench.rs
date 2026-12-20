#![allow(dead_code)]

#[path = "../game.rs"]
mod game;
#[path = "../input.rs"]
mod input;
#[path = "../renderer.rs"]
mod renderer;

use std::io::{self, Write};
use std::time::Instant;

use game::Game;
use input::InputState;
use renderer::Renderer;

struct CountingWriter {
    bytes: usize,
}

impl Write for CountingWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.bytes += buffer.len();
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn main() -> anyhow::Result<()> {
    const FIXED_DT: f32 = 1.0 / 120.0;
    const SIMULATION_TICKS: usize = 1_200;
    const RENDER_FRAMES: usize = 180;

    println!("Project Velocity headless performance smoke benchmark");
    println!("These figures measure simulation and buffered renderer work, not physical terminal throughput.");

    for (width, height) in [(80, 24), (120, 40), (200, 60)] {
        let input = InputState::default();
        let mut game = Game::new(width, height);
        let simulation_start = Instant::now();
        for _ in 0..SIMULATION_TICKS {
            game.update(FIXED_DT, width, height, &input);
        }
        let simulation_elapsed = simulation_start.elapsed();
        let ticks_per_second =
            SIMULATION_TICKS as f64 / simulation_elapsed.as_secs_f64().max(f64::MIN_POSITIVE);

        let mut renderer = Renderer::new(width, height);
        let mut writer = CountingWriter { bytes: 0 };
        let render_start = Instant::now();
        for frame in 0..RENDER_FRAMES {
            game.update(FIXED_DT, width, height, &input);
            renderer.present(&mut writer, &game, 0.5, 60.0, 8.33)?;
            if frame == 0 {
                renderer.invalidate();
            }
        }
        let render_elapsed = render_start.elapsed();
        let average_render_ms =
            render_elapsed.as_secs_f64() * 1_000.0 / RENDER_FRAMES as f64;
        let output_kib = writer.bytes as f64 / 1_024.0;

        println!(
            "{width}x{height}: simulation={ticks_per_second:.0} ticks/s ({:.2} ms/{} ticks), render={average_render_ms:.3} ms/frame, buffered_output={output_kib:.1} KiB/{} frames, score={}",
            simulation_elapsed.as_secs_f64() * 1_000.0,
            SIMULATION_TICKS,
            RENDER_FRAMES,
            game.score
        );
    }

    Ok(())
}
