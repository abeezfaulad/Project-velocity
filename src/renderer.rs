use std::io::{self, Write};

use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Color, Print, SetBackgroundColor, SetForegroundColor},
};

use crate::game::{EnemyKind, Game, ParticleKind, PickupKind, player_color};

#[derive(Clone, Copy, Default)]
struct Pixel(Option<Color>);

pub struct Renderer {
    width: u16,
    height: u16,
    pixels: Vec<Pixel>,
    previous_cells: Vec<(Color, Color)>,
}

impl Renderer {
    pub fn new(width: u16, height: u16) -> Self {
        let count = usize::from(width) * usize::from(height) * 2;
        Self {
            width,
            height,
            pixels: vec![Pixel::default(); count],
            previous_cells: vec![(Color::Reset, Color::Reset); usize::from(width) * usize::from(height)],
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        self.pixels = vec![Pixel::default(); usize::from(width) * usize::from(height) * 2];
        self.previous_cells = vec![(Color::Reset, Color::Reset); usize::from(width) * usize::from(height)];
    }

    /// Force a complete redraw after an overlay or other direct terminal write.
    pub fn invalidate(&mut self) {
        self.previous_cells.fill((Color::Reset, Color::Reset));
    }

    fn set(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || x >= i32::from(self.width) || y >= i32::from(self.height) * 2 {
            return;
        }
        let index = y as usize * usize::from(self.width) + x as usize;
        self.pixels[index] = Pixel(Some(color));
    }

    fn draw_scene(&mut self, game: &Game, alpha: f32) {
        self.pixels.fill(Pixel::default());
        if self.width == 0 || self.height == 0 {
            return;
        }
        for i in 0..48_i32 {
            let x = (i * 37 + 11) % i32::from(self.width);
            let y = (i * 19 + 7) % (i32::from(self.height) * 2);
            self.set(x, y, Color::Rgb { r: 30, g: 42, b: 60 });
        }
        for obstacle in &game.obstacles {
            let left = (obstacle.center.x - obstacle.half_extents.x).round() as i32;
            let right = (obstacle.center.x + obstacle.half_extents.x).round() as i32;
            let top = (obstacle.center.y - obstacle.half_extents.y).round() as i32;
            let bottom = (obstacle.center.y + obstacle.half_extents.y).round() as i32;
            for y in top..=bottom {
                for x in left..=right {
                    self.set(x, y, Color::Rgb { r: 72, g: 82, b: 100 });
                }
            }
        }
        for pickup in &game.pickups {
            let color = match pickup.kind {
                PickupKind::Health => Color::Rgb { r: 80, g: 255, b: 130 },
                PickupKind::Ammo => Color::Rgb { r: 255, g: 210, b: 80 },
            };
            self.set(pickup.position.x.round() as i32, pickup.position.y.round() as i32, color);
        }
        for bullet in &game.projectiles {
            self.set(
                bullet.position.x.round() as i32,
                bullet.position.y.round() as i32,
                Color::Rgb { r: 255, g: 210, b: 100 },
            );
        }
        for particle in &game.particles {
            let color = match particle.kind {
                ParticleKind::Muzzle => Color::Rgb { r: 255, g: 245, b: 160 },
                ParticleKind::Death => Color::Rgb { r: 255, g: 100, b: 120 },
                ParticleKind::ProjectileTrail => Color::Rgb { r: 255, g: 190, b: 95 },
                ParticleKind::EnemyTrail => Color::Rgb { r: 255, g: 75, b: 90 },
                ParticleKind::Impact => Color::Rgb { r: 255, g: 245, b: 210 },
            };
            self.set(
                particle.position.x.round() as i32,
                particle.position.y.round() as i32,
                color,
            );
        }
        for bullet in &game.enemy_projectiles {
            self.set(
                bullet.position.x.round() as i32,
                bullet.position.y.round() as i32,
                Color::Rgb { r: 255, g: 65, b: 75 },
            );
        }
        for enemy in &game.enemies {
            let x = enemy.position.x.round() as i32;
            let y = enemy.position.y.round() as i32;
            let color = if enemy.hit_flash > 0.0 {
                Color::White
            } else if enemy.attack_windup > 0.0 {
                Color::Rgb { r: 255, g: 245, b: 120 }
            } else {
                match enemy.kind {
                    EnemyKind::Grunt => Color::Rgb { r: 255, g: 75, b: 95 },
                    EnemyKind::Runner => Color::Rgb { r: 255, g: 190, b: 65 },
                    EnemyKind::Heavy => Color::Rgb { r: 185, g: 100, b: 255 },
                    EnemyKind::Shooter => Color::Rgb { r: 80, g: 190, b: 255 },
                    EnemyKind::Elite => Color::Rgb { r: 255, g: 90, b: 210 },
                    EnemyKind::Boss => Color::Rgb { r: 255, g: 40, b: 40 },
                }
            };
            self.set(x, y, color);
            self.set(x - 1, y, color);
            self.set(x + 1, y, color);
            if matches!(enemy.kind, EnemyKind::Heavy | EnemyKind::Shooter | EnemyKind::Elite) {
                self.set(x, y - 1, color);
                self.set(x, y + 1, color);
            }
            if enemy.kind == EnemyKind::Boss {
                for dx in -2..=2 {
                    self.set(x + dx, y - 1, color);
                    self.set(x + dx, y + 1, color);
                }
                self.set(x - 2, y, color);
                self.set(x + 2, y, color);
            }
        }
        let player = game.interpolated_player(alpha);
        let px = player.x.round() as i32;
        let py = player.y.round() as i32;
        self.set(
            px,
            py,
            if game.damage_flash > 0.0 {
                Color::Rgb { r: 255, g: 70, b: 90 }
            } else {
                player_color()
            },
        );
        self.set(px - 1, py, Color::Rgb { r: 40, g: 130, b: 220 });
        self.set(px + 1, py, Color::Rgb { r: 40, g: 130, b: 220 });
        self.set(px, py - 1, Color::Rgb { r: 160, g: 245, b: 255 });
        self.set(
            (player.x + game.aim.x * 4.0).round() as i32,
            (player.y + game.aim.y * 4.0).round() as i32,
            Color::Rgb { r: 255, g: 110, b: 120 },
        );
        if game.muzzle_flash_timer > 0.0 {
            self.set(
                (player.x + game.aim.x * 2.0).round() as i32,
                (player.y + game.aim.y * 2.0).round() as i32,
                Color::Rgb { r: 255, g: 250, b: 190 },
            );
        }
        if game.dash_ready() {
            self.set(px, py + 2, Color::Rgb { r: 80, g: 220, b: 255 });
        }
    }

    pub fn present(
        &mut self,
        out: &mut impl Write,
        game: &Game,
        alpha: f32,
        fps: f32,
        frame_ms: f32,
    ) -> io::Result<()> {
        self.draw_scene(game, alpha);
        for row in 0..self.height {
            for col in 0..self.width {
                let upper = self.pixels[(usize::from(row) * 2) * usize::from(self.width)
                    + usize::from(col)]
                    .0
                    .unwrap_or(Color::Black);
                let lower = self.pixels[(usize::from(row) * 2 + 1) * usize::from(self.width)
                    + usize::from(col)]
                    .0
                    .unwrap_or(Color::Black);
                let index = usize::from(row) * usize::from(self.width) + usize::from(col);
                if self.previous_cells[index] != (upper, lower) {
                    queue!(
                        out,
                        MoveTo(col, row),
                        SetForegroundColor(upper),
                        SetBackgroundColor(lower),
                        Print('▀')
                    )?;
                    self.previous_cells[index] = (upper, lower);
                }
            }
        }
        if self.height > 0 {
            let hud = format!(
                " {} | WAVE {} | HP {}/{} | {} | {} {}/{} +{} | {} | {:.0} FPS | {:.2} ms | SCORE {} BEST {} | WASD move | mouse aim/fire | R reload | Q/E/wheel switch | SPACE dash | ESC quit ",
                if game.campaign_mode { "CAMPAIGN" } else { "SURVIVAL" },
                game.wave,
                game.health,
                game.max_health,
                if game.alive { "ALIVE" } else { "DOWN" },
                game.weapon_name(),
                game.ammo[game.current_weapon],
                [12, 30, 6][game.current_weapon],
                game.reserve[game.current_weapon],
                if game.reloading {
                    "RELOADING"
                } else if game.dash_ready() {
                    "DASH READY"
                } else {
                    "DASH COOLDOWN"
                },
                fps,
                frame_ms,
                game.score,
                game.best_score
            );
            let hud: String = hud.chars().take(usize::from(self.width)).collect();
            queue!(
                out,
                MoveTo(0, self.height - 1),
                SetForegroundColor(Color::White),
                SetBackgroundColor(Color::Black),
                Print(hud)
            )?;
        }
        if game.campaign_complete && self.width > 0 && self.height > 2 {
            let message = format!(
                "CAMPAIGN COMPLETE | WAVE {} | SCORE {} | ENTER TO RESTART",
                game.wave, game.score
            );
            let message: String = message.chars().take(usize::from(self.width)).collect();
            let x = self.width.saturating_sub(message.chars().count() as u16) / 2;
            queue!(
                out,
                MoveTo(x, self.height / 2),
                SetForegroundColor(Color::White),
                SetBackgroundColor(Color::DarkGreen),
                Print(message)
            )?;
        }
        if game.upgrade_pending && self.width > 0 && self.height > 2 {
            let message = format!(
                "BOSS DEFEATED | MISSION {} | UPGRADE: 1 DAMAGE  2 FIRE RATE  3 VITALITY",
                game.campaign_mission
            );
            let message: String = message.chars().take(usize::from(self.width)).collect();
            let x = self.width.saturating_sub(message.chars().count() as u16) / 2;
            queue!(
                out,
                MoveTo(x, self.height / 2),
                SetForegroundColor(Color::White),
                SetBackgroundColor(Color::DarkBlue),
                Print(message)
            )?;
        }
        if !game.alive && !game.campaign_complete && self.width > 0 && self.height > 2 {
            let message = format!(
                "RUN OVER | WAVE {} | SCORE {} | TIME {:.0}s | SEED {:X} | ENTER TO RESTART",
                game.wave, game.score, game.elapsed, game.arena_seed
            );
            let message: String = message.chars().take(usize::from(self.width)).collect();
            let x = self.width.saturating_sub(message.chars().count() as u16) / 2;
            queue!(
                out,
                MoveTo(x, self.height / 2),
                SetForegroundColor(Color::White),
                SetBackgroundColor(Color::DarkRed),
                Print(message)
            )?;
        }
        queue!(out, SetForegroundColor(Color::Reset), SetBackgroundColor(Color::Reset))?;
        out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_reallocates_frame_and_cell_buffers() {
        let mut renderer = Renderer::new(80, 24);
        renderer.resize(100, 30);
        assert_eq!(renderer.pixels.len(), 100 * 30 * 2);
        assert_eq!(renderer.previous_cells.len(), 100 * 30);
    }

    #[test]
    fn pixel_write_ignores_out_of_bounds_coordinates() {
        let mut renderer = Renderer::new(10, 5);
        renderer.set(-1, 0, Color::White);
        renderer.set(0, 10, Color::White);
        assert!(renderer.pixels.iter().all(|p| p.0.is_none()));
    }

    #[test]
    fn invalidation_marks_every_cell_for_redraw() {
        let mut renderer = Renderer::new(4, 3);
        renderer.previous_cells.fill((Color::Black, Color::Black));
        renderer.invalidate();
        assert!(renderer
            .previous_cells
            .iter()
            .all(|cell| *cell == (Color::Reset, Color::Reset)));
    }
}
