use crossterm::style::Color;
use glam::Vec2;

use crate::input::InputState;

const PLAYER_SPEED: f32 = 30.0;
const DASH_SPEED: f32 = 92.0;
const DASH_DURATION: f32 = 0.13;
const DASH_COOLDOWN: f32 = 1.15;
const BULLET_SPEED: f32 = 78.0;
const ENEMY_SPEED: f32 = 8.0;
const MAX_ENEMIES: usize = 48;
const PLAYER_MAX_HEALTH: u8 = 100;
const PLAYER_DAMAGE_COOLDOWN: f32 = 0.75;
const ENEMY_CONTACT_RADIUS: f32 = 1.6;

#[derive(Clone, Copy)]
struct WeaponSpec {
    name: &'static str,
    magazine: u16,
    reload_seconds: f32,
    fire_interval: f32,
    damage: u8,
    pellets: u8,
    spread: f32,
}

const WEAPONS: [WeaponSpec; 3] = [
    WeaponSpec { name: "SIDEARM", magazine: 12, reload_seconds: 1.0, fire_interval: 0.24, damage: 1, pellets: 1, spread: 0.0 },
    WeaponSpec { name: "RIFLE", magazine: 30, reload_seconds: 1.35, fire_interval: 0.095, damage: 1, pellets: 1, spread: 0.0 },
    WeaponSpec { name: "SHOTGUN", magazine: 6, reload_seconds: 1.55, fire_interval: 0.62, damage: 1, pellets: 5, spread: 0.24 },
];

#[derive(Clone, Copy)]
pub struct Projectile {
    pub position: Vec2,
    pub velocity: Vec2,
    pub lifetime: f32,
    pub damage: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Grunt,
    Runner,
    Heavy,
}

impl EnemyKind {
    fn speed(self) -> f32 {
        match self {
            Self::Grunt => ENEMY_SPEED,
            Self::Runner => 15.0,
            Self::Heavy => 4.5,
        }
    }

    fn health(self) -> u8 {
        match self {
            Self::Grunt => 2,
            Self::Runner => 1,
            Self::Heavy => 6,
        }
    }

    fn contact_damage(self) -> u8 {
        match self {
            Self::Grunt => 20,
            Self::Runner => 12,
            Self::Heavy => 30,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Enemy {
    pub position: Vec2,
    pub health: u8,
    pub kind: EnemyKind,
    pub attack_windup: f32,
    pub hit_flash: f32,
    attack_cooldown: f32,
}

pub struct Game {
    pub player: Vec2,
    previous_player: Vec2,
    pub aim: Vec2,
    pub projectiles: Vec<Projectile>,
    pub enemy_projectiles: Vec<Projectile>,
    pub enemies: Vec<Enemy>,
    pub health: u8,
    pub damage_flash: f32,
    pub alive: bool,
    pub current_weapon: usize,
    pub ammo: [u16; 3],
    pub reserve: [u16; 3],
    pub reloading: bool,
    reload_timer: f32,
    reload_weapon: usize,
    dash_cooldown: f32,
    dash_timer: f32,
    dash_direction: Vec2,
    damage_cooldown: f32,
    fire_cooldown: f32,
    spawn_timer: f32,
    wave_timer: f32,
    spawn_count: u32,
    pub wave: u32,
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
            enemy_projectiles: Vec::new(),
            enemies: Vec::new(),
            health: PLAYER_MAX_HEALTH,
            damage_flash: 0.0,
            alive: true,
            current_weapon: 0,
            ammo: [12, 30, 6],
            reserve: [48, 120, 30],
            reloading: false,
            reload_timer: 0.0,
            reload_weapon: 0,
            dash_cooldown: 0.0,
            dash_timer: 0.0,
            dash_direction: Vec2::X,
            damage_cooldown: 0.0,
            fire_cooldown: 0.0,
            spawn_timer: 1.0,
            wave_timer: 24.0,
            spawn_count: 0,
            wave: 1,
            elapsed: 0.0,
            score: 0,
        }
    }

    pub fn weapon_name(&self) -> &'static str {
        WEAPONS[self.current_weapon].name
    }

    pub fn dash_ready(&self) -> bool {
        self.dash_cooldown <= 0.0
    }

    pub fn update(&mut self, dt: f32, width: u16, height: u16, input: &InputState) {
        self.previous_player = self.player;
        self.elapsed += dt;
        self.damage_cooldown = (self.damage_cooldown - dt).max(0.0);
        self.damage_flash = (self.damage_flash - dt).max(0.0);
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);
        self.dash_cooldown = (self.dash_cooldown - dt).max(0.0);
        self.spawn_timer -= dt;
        self.wave_timer -= dt;
        if self.wave_timer <= 0.0 {
            self.wave += 1;
            self.wave_timer = 24.0;
            self.spawn_timer = 0.0;
        }

        if input.weapon_delta != 0 {
            let count = WEAPONS.len() as i32;
            self.current_weapon = (self.current_weapon as i32 + i32::from(input.weapon_delta)).rem_euclid(count) as usize;
            self.fire_cooldown = 0.0;
        }

        if self.reloading {
            self.reload_timer -= dt;
            if self.reload_timer <= 0.0 {
                let index = self.reload_weapon;
                let spec = WEAPONS[index];
                let needed = spec.magazine.saturating_sub(self.ammo[index]);
                let loaded = needed.min(self.reserve[index]);
                self.ammo[index] += loaded;
                self.reserve[index] -= loaded;
                self.reloading = false;
                self.reload_timer = 0.0;
            }
        } else if input.reload_requested {
            self.begin_reload();
        }

        if self.alive {
            let mut direction = input.axis();
            if direction.length_squared() > 1.0 {
                direction = direction.normalize();
            }
            if input.dash_requested && self.dash_cooldown <= 0.0 {
                self.dash_direction = if direction.length_squared() > 0.001 { direction } else { self.aim };
                self.dash_timer = DASH_DURATION;
                self.dash_cooldown = DASH_COOLDOWN;
            }
            if self.dash_timer > 0.0 {
                self.dash_timer = (self.dash_timer - dt).max(0.0);
                self.player += self.dash_direction * DASH_SPEED * dt;
            } else {
                self.player += direction * PLAYER_SPEED * dt;
            }

            let max_x = f32::from(width.saturating_sub(1)).max(1.0);
            let max_y = f32::from(height.saturating_sub(2)).max(1.0) * 2.0;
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

            if input.firing && self.fire_cooldown <= 0.0 && !self.reloading {
                let spec = WEAPONS[self.current_weapon];
                if self.ammo[self.current_weapon] > 0 {
                    for pellet in 0..spec.pellets {
                        let offset = if spec.pellets == 1 {
                            0.0
                        } else {
                            (f32::from(pellet) / f32::from(spec.pellets - 1) - 0.5) * 2.0 * spec.spread
                        };
                        let direction = Vec2::from_angle(offset).rotate(self.aim);
                        self.projectiles.push(Projectile {
                            position: self.player + direction * 1.5,
                            velocity: direction * BULLET_SPEED,
                            lifetime: 1.35,
                            damage: spec.damage,
                        });
                    }
                    self.ammo[self.current_weapon] -= 1;
                    self.fire_cooldown = spec.fire_interval;
                    if self.ammo[self.current_weapon] == 0 && self.reserve[self.current_weapon] > 0 {
                        self.begin_reload();
                    }
                } else if self.reserve[self.current_weapon] > 0 {
                    self.begin_reload();
                }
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

        if self.spawn_timer <= 0.0
            && self.enemies.len() < MAX_ENEMIES
            && width > 8
            && height > 5
        {
            let side = (self.elapsed as u32) % 4;
            let w = f32::from(width.saturating_sub(2));
            let h = f32::from(height.saturating_sub(3)) * 2.0;
            let position = match side {
                0 => Vec2::new(1.0, 1.0 + (self.elapsed * 7.0).rem_euclid(h.max(1.0))),
                1 => Vec2::new(w, 1.0 + (self.elapsed * 5.0).rem_euclid(h.max(1.0))),
                2 => Vec2::new(1.0 + (self.elapsed * 9.0).rem_euclid(w.max(1.0)), 1.0),
                _ => Vec2::new(1.0 + (self.elapsed * 6.0).rem_euclid(w.max(1.0)), h),
            };
            let kind = match self.spawn_count % 7 {
                0..=3 => EnemyKind::Grunt,
                4 | 5 => EnemyKind::Runner,
                _ => EnemyKind::Heavy,
            };
            self.enemies.push(Enemy {
                position,
                health: kind.health(),
                kind,
                attack_windup: 0.0,
                hit_flash: 0.0,
                attack_cooldown: 1.5,
            });
            self.spawn_count += 1;
            self.spawn_timer = (2.8 - self.wave as f32 * 0.16).clamp(0.55, 2.8);
        }

        for enemy in &mut self.enemies {
            enemy.attack_cooldown = (enemy.attack_cooldown - dt).max(0.0);
            enemy.hit_flash = (enemy.hit_flash - dt).max(0.0);
            let to_player = self.player - enemy.position;
            let distance_squared = to_player.length_squared();

            if enemy.kind == EnemyKind::Heavy && self.alive {
                if enemy.attack_windup <= 0.0
                    && enemy.attack_cooldown <= 0.0
                    && distance_squared <= 24.0 * 24.0
                {
                    enemy.attack_windup = 0.55;
                }
                if enemy.attack_windup > 0.0 {
                    enemy.attack_windup = (enemy.attack_windup - dt).max(0.0);
                    if enemy.attack_windup <= 0.0 && distance_squared > 0.01 {
                        let direction = to_player.normalize();
                        self.enemy_projectiles.push(Projectile {
                            position: enemy.position + direction * 1.5,
                            velocity: direction * 34.0,
                            lifetime: 1.8,
                            damage: 12,
                        });
                        enemy.attack_cooldown = 2.6;
                    }
                }
            }

            if distance_squared > 0.01 {
                enemy.position += to_player.normalize() * enemy.kind.speed() * dt;
            }
        }

        let mut incoming_damage = 0_u8;
        let player_position = self.player;
        let player_alive = self.alive;
        self.enemy_projectiles.retain_mut(|projectile| {
            projectile.position += projectile.velocity * dt;
            projectile.lifetime -= dt;
            if projectile.lifetime <= 0.0
                || projectile.position.x < 0.0
                || projectile.position.x >= f32::from(width)
                || projectile.position.y < 0.0
                || projectile.position.y >= f32::from(height) * 2.0
            {
                return false;
            }
            if player_alive && projectile.position.distance_squared(player_position) <= 1.2 * 1.2 {
                incoming_damage = incoming_damage.max(projectile.damage);
                false
            } else {
                true
            }
        });
        if incoming_damage > 0 && self.damage_cooldown <= 0.0 && self.dash_timer <= 0.0 {
            self.health = self.health.saturating_sub(incoming_damage);
            self.damage_cooldown = PLAYER_DAMAGE_COOLDOWN;
            self.damage_flash = 0.18;
            if self.health == 0 {
                self.alive = false;
            }
        }

        self.projectiles.retain(|projectile| {
            for enemy in &mut self.enemies {
                if projectile.position.distance_squared(enemy.position) <= 1.8 * 1.8 {
                    enemy.health = enemy.health.saturating_sub(projectile.damage);
                    enemy.hit_flash = 0.14;
                    return false;
                }
            }
            true
        });
        let before = self.enemies.len();
        self.enemies.retain(|enemy| enemy.health > 0);
        self.score += (before - self.enemies.len()) as u32 * 100;

        if self.alive && self.dash_timer <= 0.0 && self.damage_cooldown <= 0.0 {
            let contact_damage = self
                .enemies
                .iter()
                .filter(|enemy| {
                    enemy.position.distance_squared(self.player)
                        <= ENEMY_CONTACT_RADIUS * ENEMY_CONTACT_RADIUS
                })
                .map(|enemy| enemy.kind.contact_damage())
                .max()
                .unwrap_or(0);
            if contact_damage > 0 {
                self.health = self.health.saturating_sub(contact_damage);
                self.damage_cooldown = PLAYER_DAMAGE_COOLDOWN;
                self.damage_flash = 0.18;
                if self.health == 0 {
                    self.alive = false;
                }
            }
        }
    }

    fn begin_reload(&mut self) {
        let spec = WEAPONS[self.current_weapon];
        if !self.reloading
            && self.ammo[self.current_weapon] < spec.magazine
            && self.reserve[self.current_weapon] > 0
        {
            self.reloading = true;
            self.reload_weapon = self.current_weapon;
            self.reload_timer = spec.reload_seconds;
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
        let target = game.player + Vec2::X * 3.0;
        game.enemies.push(Enemy { position: target, health: 1, kind: EnemyKind::Grunt, attack_windup: 0.0,
                hit_flash: 0.0, attack_cooldown: 0.0 });
        game.projectiles.push(Projectile {
            position: target,
            velocity: Vec2::ZERO,
            lifetime: 1.0,
            damage: 1,
        });
        game.update(1.0 / 120.0, 80, 24, &input);
        assert!(game.enemies.is_empty());
        assert_eq!(game.score, 100);
    }

    #[test]
    fn enemy_contact_damage_obeys_invulnerability_window() {
        let mut game = Game::new(80, 24);
        let input = InputState::default();
        game.enemies.push(Enemy { position: game.player, health: 10, kind: EnemyKind::Grunt, attack_windup: 0.0,
                hit_flash: 0.0, attack_cooldown: 0.0 });
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.health, 80);
        for _ in 0..30 { game.update(1.0 / 120.0, 80, 24, &input); }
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
        game.enemies.push(Enemy { position: game.player, health: 10, kind: EnemyKind::Grunt, attack_windup: 0.0,
                hit_flash: 0.0, attack_cooldown: 0.0 });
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
    fn weapon_switching_cycles_in_both_directions() {
        let mut game = Game::new(80, 24);
        let mut input = InputState::default();
        input.weapon_delta = -1;
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.current_weapon, 2);
        input.weapon_delta = 1;
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.current_weapon, 0);
    }

    #[test]
    fn firing_consumes_one_round_and_creates_weapon_projectiles() {
        let mut game = Game::new(80, 24);
        let mut input = InputState::default();
        input.firing = true;
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.ammo[0], 11);
        assert_eq!(game.projectiles.len(), 1);
        input.weapon_delta = 2;
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.ammo[2], 5);
        assert_eq!(game.projectiles.len(), 6);
    }

    #[test]
    fn reload_transfers_only_available_reserve_ammo() {
        let mut game = Game::new(80, 24);
        let mut input = InputState::default();
        game.ammo[0] = 2;
        game.reserve[0] = 5;
        input.reload_requested = true;
        game.update(1.0 / 120.0, 80, 24, &input);
        assert!(game.reloading);
        for _ in 0..121 { game.update(1.0 / 120.0, 80, 24, &InputState::default()); }
        assert_eq!(game.ammo[0], 7);
        assert_eq!(game.reserve[0], 0);
        assert!(!game.reloading);
    }

    #[test]
    fn dash_moves_in_requested_direction_and_has_cooldown() {
        let mut game = Game::new(80, 24);
        let mut input = InputState::default();
        input.dash_requested = true;
        input.handle(crossterm::event::Event::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('d'), crossterm::event::KeyModifiers::NONE)));
        let before = game.player;
        game.update(1.0 / 120.0, 80, 24, &input);
        assert!(game.player.x > before.x + 0.5);
        let after_dash_start = game.player;
        game.update(1.0 / 120.0, 80, 24, &input);
        assert!(game.player.x > after_dash_start.x);
        assert!(game.dash_cooldown > 1.0);
    }

    #[test]
    fn dash_prevents_contact_damage_during_dash_window() {
        let mut game = Game::new(80, 24);
        let mut input = InputState::default();
        input.dash_requested = true;
        game.enemies.push(Enemy { position: game.player, health: 10, kind: EnemyKind::Grunt, attack_windup: 0.0,
                hit_flash: 0.0, attack_cooldown: 0.0 });
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.health, 100);
    }

    #[test]
    fn switching_weapons_does_not_redirect_an_active_reload() {
        let mut game = Game::new(80, 24);
        game.ammo[0] = 1;
        let mut reload = InputState::default();
        reload.reload_requested = true;
        game.update(1.0 / 120.0, 80, 24, &reload);
        let mut switch = InputState::default();
        switch.weapon_delta = 1;
        game.update(1.0 / 120.0, 80, 24, &switch);
        for _ in 0..120 {
            game.update(1.0 / 120.0, 80, 24, &InputState::default());
        }
        assert_eq!(game.current_weapon, 1);
        assert_eq!(game.ammo[0], 12);
        assert_eq!(game.ammo[1], 30);
    }

    #[test]
    fn wave_director_advances_and_increases_spawn_pressure() {
        let mut game = Game::new(80, 24);
        assert_eq!(game.wave, 1);
        game.update(24.1, 80, 24, &InputState::default());
        assert_eq!(game.wave, 2);
        assert!(!game.enemies.is_empty());
    }

    #[test]
    fn enemy_archetypes_have_distinct_movement_profiles() {
        assert!(EnemyKind::Runner.speed() > EnemyKind::Grunt.speed());
        assert!(EnemyKind::Heavy.speed() < EnemyKind::Grunt.speed());
        assert!(EnemyKind::Heavy.health() > EnemyKind::Grunt.health());
        assert!(EnemyKind::Runner.health() < EnemyKind::Grunt.health());
    }

    #[test]
    fn enemy_population_is_bounded() {
        let mut game = Game::new(80, 24);
        game.spawn_timer = 0.0;
        game.enemies = vec![
            Enemy {
                position: Vec2::new(1.0, 1.0),
                health: 2,
                kind: EnemyKind::Grunt,
                attack_windup: 0.0,
                hit_flash: 0.0,
                attack_cooldown: 0.0,
            };
            MAX_ENEMIES
        ];
        game.update(1.0 / 120.0, 80, 24, &InputState::default());
        assert_eq!(game.enemies.len(), MAX_ENEMIES);
    }

    #[test]
    fn enemy_archetypes_have_distinct_contact_damage() {
        assert_eq!(EnemyKind::Runner.contact_damage(), 12);
        assert_eq!(EnemyKind::Grunt.contact_damage(), 20);
        assert_eq!(EnemyKind::Heavy.contact_damage(), 30);
    }

    #[test]
    fn surviving_enemy_flashes_after_a_player_projectile_hit() {
        let mut game = Game::new(80, 24);
        let target = game.player + Vec2::X * 3.0;
        game.enemies.push(Enemy {
            position: target,
            health: 2,
            kind: EnemyKind::Grunt,
            attack_windup: 0.0,
            hit_flash: 0.0,
            attack_cooldown: 0.0,
        });
        game.projectiles.push(Projectile {
            position: target,
            velocity: Vec2::ZERO,
            lifetime: 1.0,
            damage: 1,
        });

        game.update(1.0 / 120.0, 80, 24, &InputState::default());

        assert_eq!(game.enemies.len(), 1);
        assert!(game.enemies[0].hit_flash > 0.0);
    }

    #[test]
    fn heavy_enemy_telegraphs_before_launching_a_ranged_attack() {
        let mut game = Game::new(80, 24);
        let input = InputState::default();
        game.enemies.push(Enemy {
            position: game.player + Vec2::X * 12.0,
            health: EnemyKind::Heavy.health(),
            kind: EnemyKind::Heavy,
            attack_windup: 0.0,
                hit_flash: 0.0,
            attack_cooldown: 0.0,
        });

        game.update(0.1, 80, 24, &input);
        assert!(game.enemy_projectiles.is_empty());
        assert!(game.enemies[0].attack_windup > 0.0);

        for _ in 0..6 {
            game.update(0.1, 80, 24, &input);
        }
        assert!(!game.enemy_projectiles.is_empty());
        assert!(game.enemies[0].attack_cooldown > 2.0);
    }

    #[test]
    fn enemy_projectile_damages_player_and_is_consumed() {
        let mut game = Game::new(80, 24);
        game.enemy_projectiles.push(Projectile {
            position: game.player,
            velocity: Vec2::ZERO,
            lifetime: 1.0,
            damage: 12,
        });

        game.update(1.0 / 120.0, 80, 24, &InputState::default());

        assert_eq!(game.health, 88);
        assert!(game.damage_flash > 0.0);
        assert!(game.enemy_projectiles.is_empty());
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
