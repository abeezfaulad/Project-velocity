use crossterm::style::Color;
use glam::Vec2;

use crate::input::InputState;

const PLAYER_SPEED: f32 = 30.0;
const BULLET_SPEED: f32 = 75.0;
const FIRE_INTERVAL: f32 = 0.12;
const ENEMY_SPEED: f32 = 8.0;
const PLAYER_MAX_HEALTH: u8 = 100;
const ENEMY_CONTACT_DAMAGE: u8 = 20;
const PLAYER_DAMAGE_COOLDOWN: f32 = 0.75;
const ENEMY_CONTACT_RADIUS: f32 = 1.6;

#[derive(Clone, Copy)]
pub struct Projectile {
    pub position: Vec2,
    pub velocity: Vec2,
    pub lifetime: f32,
}

#[derive(Clone, Copy)]
pub struct Enemy {
    pub position: Vec2,
    pub health: u8,
}

pub struct Game {
    pub player: Vec2,
    previous_player: Vec2,
    pub aim: Vec2,
    pub projectiles: Vec<Projectile>,
    pub enemies: Vec<Enemy>,
    pub health: u8,
    pub alive: bool,
    damage_cooldown: f32,
    fire_cooldown: f32,
    spawn_timer: f32,
    pub elapsed: f32,
    pub score: u32,
}

impl Game {
    pub fn new(width: u16, height: u16) -> Self {
        let world_height = f32::from(height.saturating_sub(2)) * 2.0;
        let player = Vec2::new(f32::from(width) * 0.5, world_height * 0.5);
        Self {
            player,
            previous_player: player,
            aim: Vec2::X,
            projectiles: Vec::new(),
            enemies: Vec::new(),
            health: PLAYER_MAX_HEALTH,
            alive: true,
            damage_cooldown: 0.0,
            fire_cooldown: 0.0,
            spawn_timer: 1.0,
            elapsed: 0.0,
            score: 0,
        }
    }

    pub fn update(&mut self, dt: f32, width: u16, height: u16, input: &InputState) {
        self.previous_player = self.player;
        self.elapsed += dt;
        self.damage_cooldown = (self.damage_cooldown - dt).max(0.0);
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);
        self.spawn_timer -= dt;

        if self.alive {
            let mut direction = input.axis();
            if direction.length_squared() > 1.0 {
                direction = direction.normalize();
            }
            self.player += direction * PLAYER_SPEED * dt;

            let max_x = f32::from(width.saturating_sub(1)).max(1.0);
            let max_y = f32::from(height.saturating_sub(2)).mul_add(2.0, 0.0).max(1.0);
            self.player.x = self.player.x.clamp(1.0, max_x);
            self.player.y = self.player.y.clamp(1.0, max_y);

            let target = Vec2::new(
                f32::from(input.mouse_cell.0),
                f32::from(input.mouse_cell.1) * 2.0 + 1.0,
            );
            let delta = target - self.player;
            if delta.length_squared() > 0.001 {
                self.aim = delta.normalize();
            }

            if input.firing && self.fire_cooldown <= 0.0 {
                self.projectiles.push(Projectile {
                    position: self.player + self.aim * 1.5,
                    velocity: self.aim * BULLET_SPEED,
                    lifetime: 1.5,
                });
                self.fire_cooldown = FIRE_INTERVAL;
            }
        }

        for projectile in &mut self.projectiles {
            projectile.position += projectile.velocity * dt;
            projectile.lifetime -= dt;
        }
        self.projectiles.retain(|projectile| {
            projectile.lifetime > 0.0
                && projectile.position.x >= 0.0
                && projectile.position.x < f32::from(width)
                && projectile.position.y >= 0.0
                && projectile.position.y < f32::from(height) * 2.0
        });

        if self.spawn_timer <= 0.0 && width > 8 && height > 5 {
            let side = (self.elapsed as u32) % 4;
            let w = f32::from(width.saturating_sub(2));
            let h = f32::from(height.saturating_sub(3)) * 2.0;
            let position = match side {
                0 => Vec2::new(1.0, 1.0 + (self.elapsed * 7.0).rem_euclid(h.max(1.0))),
                1 => Vec2::new(w, 1.0 + (self.elapsed * 5.0).rem_euclid(h.max(1.0))),
                2 => Vec2::new(1.0 + (self.elapsed * 9.0).rem_euclid(w.max(1.0)), 1.0),
                _ => Vec2::new(1.0 + (self.elapsed * 6.0).rem_euclid(w.max(1.0)), h),
            };
            self.enemies.push(Enemy { position, health: 2 });
            self.spawn_timer = (2.8 - self.elapsed * 0.015).clamp(0.65, 2.8);
        }

        for enemy in &mut self.enemies {
            let to_player = self.player - enemy.position;
            if to_player.length_squared() > 0.01 {
                enemy.position += to_player.normalize() * ENEMY_SPEED * dt;
            }
        }

        self.projectiles.retain(|projectile| {
            for enemy in &mut self.enemies {
                if projectile.position.distance_squared(enemy.position) <= 1.8 * 1.8 {
                    enemy.health = enemy.health.saturating_sub(1);
                    return false;
                }
            }
            true
        });
        let before = self.enemies.len();
        self.enemies.retain(|enemy| enemy.health > 0);
        self.score += (before - self.enemies.len()) as u32 * 100;

        if self.alive && self.damage_cooldown <= 0.0 {
            let touching = self.enemies.iter().any(|enemy| {
                enemy.position.distance_squared(self.player)
                    <= ENEMY_CONTACT_RADIUS * ENEMY_CONTACT_RADIUS
            });
            if touching {
                self.health = self.health.saturating_sub(ENEMY_CONTACT_DAMAGE);
                self.damage_cooldown = PLAYER_DAMAGE_COOLDOWN;
                if self.health == 0 {
                    self.alive = false;
                }
            }
        }
    }

    pub fn interpolated_player(&self, alpha: f32) -> Vec2 {
        self.previous_player.lerp(self.player, alpha.clamp(0.0, 1.0))
    }
}

pub fn player_color() -> Color {
    Color::Rgb { r: 90, g: 220, b: 255 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_does_not_move_without_input() {
        let mut game = Game::new(80, 24);
        let input = InputState::default();
        let before = game.player;
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.player, before);
    }

    #[test]
    fn diagonal_motion_is_not_faster_than_cardinal_motion() {
        let mut diagonal = Game::new(80, 24);
        let mut cardinal = Game::new(80, 24);
        let mut d = InputState::default();
        let mut c = InputState::default();
        d.handle(crossterm::event::Event::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('w'), crossterm::event::KeyModifiers::NONE)));
        d.handle(crossterm::event::Event::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('d'), crossterm::event::KeyModifiers::NONE)));
        c.handle(crossterm::event::Event::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('w'), crossterm::event::KeyModifiers::NONE)));
        diagonal.update(0.1, 80, 24, &d);
        cardinal.update(0.1, 80, 24, &c);
        assert!((diagonal.player.distance(Vec2::new(40.0, 22.0))
            - cardinal.player.distance(Vec2::new(40.0, 22.0))).abs() < 0.001);
    }

    #[test]
    fn projectile_damages_enemy_and_awards_score_on_defeat() {
        let mut game = Game::new(80, 24);
        let input = InputState::default();
        let target = game.player + Vec2::X * 1.5;
        game.enemies.push(Enemy { position: target, health: 1 });
        game.projectiles.push(Projectile {
            position: target,
            velocity: Vec2::ZERO,
            lifetime: 1.0,
        });
        game.update(1.0 / 120.0, 80, 24, &input);
        assert!(game.enemies.is_empty());
        assert_eq!(game.score, 100);
    }

    #[test]
    fn enemy_contact_damage_obeys_invulnerability_window() {
        let mut game = Game::new(80, 24);
        let input = InputState::default();
        game.enemies.push(Enemy { position: game.player, health: 10 });
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.health, 80);
        for _ in 0..30 {
            game.update(1.0 / 120.0, 80, 24, &input);
        }
        assert_eq!(game.health, 80);
    }

    #[test]
    fn player_death_stops_movement_and_firing() {
        let mut game = Game::new(80, 24);
        let mut input = InputState::default();
        input.firing = true;
        input.handle(crossterm::event::Event::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('d'), crossterm::event::KeyModifiers::NONE)));
        game.health = 20;
        game.enemies.push(Enemy { position: game.player, health: 10 });
        game.update(1.0 / 120.0, 80, 24, &input);
        assert!(!game.alive);
        assert_eq!(game.health, 0);
        let dead_position = game.player;
        let projectiles_at_death = game.projectiles.len();
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.player, dead_position);
        assert_eq!(game.projectiles.len(), projectiles_at_death);
    }

    #[test]
    fn interpolation_stays_between_snapshots() {
        let mut game = Game::new(80, 24);
        let mut input = InputState::default();
        input.handle(crossterm::event::Event::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('d'), crossterm::event::KeyModifiers::NONE)));
        game.update(0.1, 80, 24, &input);
        let mid = game.interpolated_player(0.5);
        assert!(mid.x > game.previous_player.x && mid.x < game.player.x);
    }
}
