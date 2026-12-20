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
const PICKUP_RADIUS: f32 = 2.0;
const MAX_PICKUPS: usize = 16;
const PLAYER_MAX_RESERVE: [u16; 3] = [96, 240, 60];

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
pub enum ParticleKind {
    Muzzle,
    Death,
    ProjectileTrail,
    EnemyTrail,
    Impact,
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub position: Vec2,
    pub velocity: Vec2,
    pub lifetime: f32,
    pub kind: ParticleKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Grunt,
    Runner,
    Heavy,
    Shooter,
    Elite,
    Boss,
}

impl EnemyKind {
    fn speed(self) -> f32 {
        match self {
            Self::Grunt => ENEMY_SPEED,
            Self::Runner => 15.0,
            Self::Heavy => 4.5,
            Self::Shooter => 6.0,
            Self::Elite => 6.5,
            Self::Boss => 2.8,
        }
    }

    fn health(self) -> u8 {
        match self {
            Self::Grunt => 2,
            Self::Runner => 1,
            Self::Heavy => 6,
            Self::Shooter => 3,
            Self::Elite => 10,
            Self::Boss => 42,
        }
    }

    fn contact_damage(self) -> u8 {
        match self {
            Self::Grunt => 20,
            Self::Runner => 12,
            Self::Heavy => 30,
            Self::Shooter => 8,
            Self::Elite => 24,
            Self::Boss => 36,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickupKind {
    Health,
    Ammo,
}

#[derive(Clone, Copy)]
pub struct Pickup {
    pub position: Vec2,
    pub kind: PickupKind,
    pub lifetime: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Obstacle {
    pub center: Vec2,
    pub half_extents: Vec2,
}

fn overlaps_obstacle(position: Vec2, radius: f32, obstacle: &Obstacle) -> bool {
    let closest = position.clamp(obstacle.center - obstacle.half_extents, obstacle.center + obstacle.half_extents);
    position.distance_squared(closest) < radius * radius
}

fn blocked(position: Vec2, radius: f32, obstacles: &[Obstacle]) -> bool {
    obstacles.iter().any(|obstacle| overlaps_obstacle(position, radius, obstacle))
}

fn steer_towards(position: Vec2, target: Vec2, speed: f32, dt: f32, obstacles: &[Obstacle]) -> Vec2 {
    let delta = target - position;
    if delta.length_squared() <= 0.01 {
        return Vec2::ZERO;
    }

    let desired = delta.normalize();
    let side = Vec2::new(-desired.y, desired.x);
    let preferred_side = obstacles
        .iter()
        .filter(|obstacle| (obstacle.center - position).dot(desired) > 0.0)
        .min_by(|left, right| {
            position.distance_squared(left.center).total_cmp(&position.distance_squared(right.center))
        })
        .map_or(side, |obstacle| {
            if (position - obstacle.center).dot(side) >= 0.0 { side } else { -side }
        });
    let diagonal = (desired + preferred_side * 0.75).normalize();
    let opposite_diagonal = (desired - preferred_side * 0.75).normalize();
    let candidates = [
        desired,
        diagonal,
        opposite_diagonal,
        preferred_side,
        -preferred_side,
        Vec2::X,
        -Vec2::X,
        Vec2::Y,
        -Vec2::Y,
    ];
    let step = speed * dt;
    let lookahead = obstacles
        .iter()
        .map(|obstacle| obstacle.half_extents.max_element() * 2.0 + 2.0)
        .fold(4.0_f32, f32::max);
    let mut best = Vec2::ZERO;
    let mut best_distance = f32::INFINITY;

    for direction in candidates {
        if direction.dot(preferred_side) < -0.15 {
            continue;
        }
        let destination = position + direction * step;
        let probe = position + direction * lookahead;
        if blocked(destination, 1.0, obstacles) || blocked(probe, 1.0, obstacles) {
            continue;
        }
        let distance = probe.distance_squared(target);
        if distance < best_distance {
            best = direction * step;
            best_distance = distance;
        }
    }
    best
}

fn generate_obstacles(width: u16, height: u16, seed: u64) -> Vec<Obstacle> {
    if width <= 36 || height <= 14 {
        return Vec::new();
    }
    let world_width = f32::from(width);
    let world_height = f32::from(height.saturating_sub(2)) * 2.0;
    let mut state = seed.max(1);
    let mut obstacles = Vec::with_capacity(4);
    for (base_x, base_y) in [(0.23, 0.28), (0.77, 0.28), (0.23, 0.72), (0.77, 0.72)] {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let jitter_x = (state % 9) as f32 - 4.0;
        state = state.rotate_left(17).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let jitter_y = (state % 7) as f32 - 3.0;
        obstacles.push(Obstacle {
            center: Vec2::new(world_width * base_x + jitter_x, world_height * base_y + jitter_y),
            half_extents: Vec2::new(1.5, 2.5),
        });
    }
    obstacles
}

pub struct Game {
    pub player: Vec2,
    previous_player: Vec2,
    pub aim: Vec2,
    pub projectiles: Vec<Projectile>,
    pub enemy_projectiles: Vec<Projectile>,
    pub particles: Vec<Particle>,
    pub muzzle_flash_timer: f32,
    pub enemies: Vec<Enemy>,
    pub obstacles: Vec<Obstacle>,
    pub arena_seed: u64,
    pub pickups: Vec<Pickup>,
    pub health: u8,
    pub max_health: u8,
    pub damage_bonus: u8,
    pub fire_rate_scale: f32,
    pub upgrade_pending: bool,
    pub campaign_mode: bool,
    pub campaign_mission: u8,
    pub campaign_complete: bool,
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
    wave_clear_timer: f32,
    spawn_count: u32,
    wave_spawn_remaining: u32,
    boss_spawned_wave: u32,
    kills: u32,
    pub wave: u32,
    pub elapsed: f32,
    pub score: u32,
    pub best_score: u32,
}

impl Game {
    pub fn new(width: u16, height: u16) -> Self {
        let seed = (u64::from(width) << 32) ^ u64::from(height) ^ 0x5645_4C4F_4349_5459;
        Self::new_seeded(width, height, seed)
    }

    pub fn new_seeded(width: u16, height: u16, seed: u64) -> Self {
        let world_height = f32::from(height.saturating_sub(2)) * 2.0;
        let player = Vec2::new(f32::from(width) * 0.5, world_height * 0.5);
        Self {
            player,
            previous_player: player,
            aim: Vec2::X,
            projectiles: Vec::new(),
            enemy_projectiles: Vec::new(),
            particles: Vec::new(),
            muzzle_flash_timer: 0.0,
            enemies: Vec::new(),
            obstacles: generate_obstacles(width, height, seed),
            arena_seed: seed,
            pickups: Vec::new(),
            health: PLAYER_MAX_HEALTH,
            max_health: PLAYER_MAX_HEALTH,
            damage_bonus: 0,
            fire_rate_scale: 1.0,
            upgrade_pending: false,
            campaign_mode: false,
            campaign_mission: 1,
            campaign_complete: false,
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
            wave_clear_timer: 0.0,
            spawn_count: 0,
            wave_spawn_remaining: 6,
            boss_spawned_wave: 0,
            kills: 0,
            wave: 1,
            elapsed: 0.0,
            score: 0,
            best_score: 0,
        }
    }

    pub fn new_campaign(width: u16, height: u16) -> Self {
        let mut game = Self::new(width, height);
        game.campaign_mode = true;
        game
    }

    pub fn weapon_name(&self) -> &'static str {
        WEAPONS[self.current_weapon].name
    }

    pub fn dash_ready(&self) -> bool {
        self.dash_cooldown <= 0.0
    }

    pub fn update(&mut self, dt: f32, width: u16, height: u16, input: &InputState) {
        if self.upgrade_pending {
            if let Some(choice) = input.upgrade_choice {
                self.apply_upgrade(choice);
            }
            return;
        }
        self.previous_player = self.player;
        self.elapsed += dt;
        self.damage_cooldown = (self.damage_cooldown - dt).max(0.0);
        self.damage_flash = (self.damage_flash - dt).max(0.0);
        self.muzzle_flash_timer = (self.muzzle_flash_timer - dt).max(0.0);
        self.particles.retain_mut(|particle| {
            particle.position += particle.velocity * dt;
            particle.lifetime -= dt;
            particle.lifetime > 0.0
        });
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);
        self.dash_cooldown = (self.dash_cooldown - dt).max(0.0);
        self.spawn_timer -= dt;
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
            if blocked(self.player, 1.0, &self.obstacles) {
                self.player = self.previous_player;
            }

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
                            damage: spec.damage.saturating_add(self.damage_bonus),
                        });
                    }
                    self.ammo[self.current_weapon] -= 1;
                    self.muzzle_flash_timer = 0.06;
                    if self.particles.len() < 128 {
                        self.particles.push(Particle {
                            position: self.player + self.aim * 2.0,
                            velocity: self.aim * 7.0,
                            lifetime: 0.09,
                            kind: ParticleKind::Muzzle,
                        });
                    }
                    self.fire_cooldown = (spec.fire_interval * self.fire_rate_scale).max(0.04);
                    if self.ammo[self.current_weapon] == 0 && self.reserve[self.current_weapon] > 0 {
                        self.begin_reload();
                    }
                } else if self.reserve[self.current_weapon] > 0 {
                    self.begin_reload();
                }
            }
        }

        let mut trail_particles = Vec::new();
        for projectile in &mut self.projectiles {
            let previous = projectile.position;
            projectile.position += projectile.velocity * dt;
            projectile.lifetime -= dt;
            if projectile.lifetime > 0.0 {
                trail_particles.push((previous, -projectile.velocity * 0.025, ParticleKind::ProjectileTrail));
            }
        }
        let obstacles = &self.obstacles;
        let mut obstacle_impacts = Vec::new();
        self.projectiles.retain(|projectile| {
            let in_bounds = projectile.lifetime > 0.0
                && projectile.position.x >= 0.0
                && projectile.position.x < f32::from(width)
                && projectile.position.y >= 0.0
                && projectile.position.y < f32::from(height) * 2.0;
            if in_bounds && blocked(projectile.position, 0.35, obstacles) {
                obstacle_impacts.push(projectile.position);
                return false;
            }
            in_bounds
        });

        let boss_due = self.wave.is_multiple_of(5) && self.boss_spawned_wave != self.wave;
        if self.spawn_timer <= 0.0
            && self.enemies.len() < MAX_ENEMIES
            && width > 8
            && height > 5
            && (boss_due || self.wave_spawn_remaining > 0)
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
            let kind = if boss_due {
                self.boss_spawned_wave = self.wave;
                EnemyKind::Boss
            } else {
                match self.spawn_count % 10 {
                    0..=3 => EnemyKind::Grunt,
                    4 | 5 => EnemyKind::Runner,
                    6 | 7 => EnemyKind::Heavy,
                    8 => EnemyKind::Shooter,
                    _ => EnemyKind::Elite,
                }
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
            if !boss_due {
                self.wave_spawn_remaining = self.wave_spawn_remaining.saturating_sub(1);
            }
            self.spawn_timer = if boss_due { 2.0 } else { (2.8 - self.wave as f32 * 0.16).clamp(0.55, 2.8) };
        }

        for enemy in &mut self.enemies {
            enemy.attack_cooldown = (enemy.attack_cooldown - dt).max(0.0);
            enemy.hit_flash = (enemy.hit_flash - dt).max(0.0);
            let to_player = self.player - enemy.position;
            let distance_squared = to_player.length_squared();

            if matches!(enemy.kind, EnemyKind::Heavy | EnemyKind::Shooter | EnemyKind::Boss) && self.alive {
                let range = if enemy.kind == EnemyKind::Boss { 36.0 } else { 24.0 };
                let windup = if enemy.kind == EnemyKind::Boss { 0.85 } else if enemy.kind == EnemyKind::Shooter { 0.7 } else { 0.55 };
                if enemy.attack_windup <= 0.0
                    && enemy.attack_cooldown <= 0.0
                    && distance_squared <= range * range
                {
                    enemy.attack_windup = windup;
                }
                if enemy.attack_windup > 0.0 {
                    enemy.attack_windup = (enemy.attack_windup - dt).max(0.0);
                    if enemy.attack_windup <= 0.0 && distance_squared > 0.01 {
                        let direction = to_player.normalize();
                        let (count, speed, damage, cooldown) = match enemy.kind {
                            EnemyKind::Boss => (5_u8, 29.0, 10_u8, 2.8),
                            EnemyKind::Shooter => (1, 27.0, 8, 2.2),
                            _ => (1, 34.0, 12, 2.6),
                        };
                        for shot in 0..count {
                            let offset = if count == 1 { 0.0 } else {
                                (f32::from(shot) / f32::from(count - 1) - 0.5) * 0.72
                            };
                            let shot_direction = Vec2::from_angle(offset).rotate(direction);
                            self.enemy_projectiles.push(Projectile {
                                position: enemy.position + shot_direction * 1.5,
                                velocity: shot_direction * speed,
                                lifetime: 1.8,
                                damage,
                            });
                        }
                        enemy.attack_cooldown = cooldown;
                    }
                }
            }

            if distance_squared > 0.01 {
                enemy.position += steer_towards(
                    enemy.position,
                    self.player,
                    enemy.kind.speed(),
                    dt,
                    &self.obstacles,
                );
            }
        }

        let mut incoming_damage = 0_u8;
        let player_position = self.player;
        let player_alive = self.alive;
        let obstacles = &self.obstacles;
        self.enemy_projectiles.retain_mut(|projectile| {
            let previous = projectile.position;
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
            if blocked(projectile.position, 0.35, obstacles) {
                obstacle_impacts.push(projectile.position);
                return false;
            }
            trail_particles.push((previous, -projectile.velocity * 0.025, ParticleKind::EnemyTrail));
            if player_alive && projectile.position.distance_squared(player_position) <= 1.2 * 1.2 {
                incoming_damage = incoming_damage.max(projectile.damage);
                false
            } else {
                true
            }
        });
        for (position, velocity, kind) in trail_particles {
            if self.particles.len() >= 128 { break; }
            self.particles.push(Particle { position, velocity, lifetime: 0.10, kind });
        }
        for position in obstacle_impacts {
            if self.particles.len() >= 128 { break; }
            self.particles.push(Particle {
                position,
                velocity: Vec2::ZERO,
                lifetime: 0.08,
                kind: ParticleKind::Impact,
            });
        }
        if incoming_damage > 0 && self.damage_cooldown <= 0.0 && self.dash_timer <= 0.0 {
            self.health = self.health.saturating_sub(incoming_damage);
            self.damage_cooldown = PLAYER_DAMAGE_COOLDOWN;
            self.damage_flash = 0.18;
            if self.health == 0 {
                self.alive = false;
            }
        }

        let mut enemy_impacts = Vec::new();
        self.projectiles.retain(|projectile| {
            for enemy in &mut self.enemies {
                if projectile.position.distance_squared(enemy.position) <= 1.8 * 1.8 {
                    enemy.health = enemy.health.saturating_sub(projectile.damage);
                    enemy.hit_flash = 0.14;
                    enemy_impacts.push(projectile.position);
                    return false;
                }
            }
            true
        });
        for position in enemy_impacts {
            for shard in 0_u8..3 {
                if self.particles.len() >= 128 { break; }
                let angle = f32::from(shard) * std::f32::consts::TAU / 3.0;
                let velocity = Vec2::from_angle(angle) * 3.5;
                self.particles.push(Particle {
                    position,
                    velocity,
                    lifetime: 0.11,
                    kind: ParticleKind::Impact,
                });
            }
        }
        let mut defeated_positions = Vec::new();
        let mut defeated_positions_boss = false;
        self.enemies.retain(|enemy| {
            if enemy.health == 0 {
                if enemy.kind == EnemyKind::Boss {
                    defeated_positions_boss = true;
                }
                defeated_positions.push(enemy.position);
                false
            } else {
                true
            }
        });
        let defeated = defeated_positions.len() as u32;
        self.score += defeated * 100;
        self.kills += defeated;
        if defeated_positions_boss {
            if self.campaign_mode && self.campaign_mission >= 3 {
                self.campaign_complete = true;
                self.alive = false;
                self.health = 0;
                self.upgrade_pending = false;
            } else {
                if self.campaign_mode {
                    self.campaign_mission += 1;
                    self.wave = (u32::from(self.campaign_mission) - 1) * 5 + 1;
                    self.wave_clear_timer = 0.0;
                    self.wave_spawn_remaining = (4 + self.wave * 2).min(30);
                    self.spawn_timer = 0.0;
                }
                self.upgrade_pending = true;
            }
        }
        for position in defeated_positions {
            if self.particles.len() < 128 {
                for shard in 0_u8..5 {
                    if self.particles.len() >= 128 {
                        break;
                    }
                    let angle = f32::from(shard) * std::f32::consts::TAU / 5.0;
                    let direction = Vec2::from_angle(angle);
                    self.particles.push(Particle {
                        position,
                        velocity: direction * 5.0,
                        lifetime: 0.16,
                        kind: ParticleKind::Death,
                    });
                }
            }
            if self.kills.is_multiple_of(3) && self.pickups.len() < MAX_PICKUPS {
                let kind = if self.health < PLAYER_MAX_HEALTH && self.kills.is_multiple_of(2) {
                    PickupKind::Health
                } else {
                    PickupKind::Ammo
                };
                self.pickups.push(Pickup { position, kind, lifetime: 18.0 });
            }
        }

        let mut remaining_pickups = Vec::with_capacity(self.pickups.len());
        for mut pickup in std::mem::take(&mut self.pickups) {
            pickup.lifetime -= dt;
            if pickup.lifetime <= 0.0 {
                continue;
            }
            if pickup.position.distance_squared(self.player) <= PICKUP_RADIUS * PICKUP_RADIUS {
                match pickup.kind {
                    PickupKind::Health => self.health = self.health.saturating_add(20).min(self.max_health),
                    PickupKind::Ammo => {
                        let index = self.current_weapon;
                        self.reserve[index] = self.reserve[index].saturating_add(12).min(PLAYER_MAX_RESERVE[index]);
                    }
                }
            } else {
                remaining_pickups.push(pickup);
            }
        }
        self.pickups = remaining_pickups;

        let boss_waiting = self.wave.is_multiple_of(5) && self.boss_spawned_wave != self.wave;
        if !self.upgrade_pending && !boss_waiting && self.wave_spawn_remaining == 0 && self.enemies.is_empty() {
            self.wave_clear_timer += dt;
            if self.wave_clear_timer >= 2.5 {
                self.wave += 1;
                self.wave_clear_timer = 0.0;
                self.wave_spawn_remaining = (4 + self.wave * 2).min(30);
                self.spawn_timer = 0.0;
            }
        } else {
            self.wave_clear_timer = 0.0;
        }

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

    fn apply_upgrade(&mut self, choice: u8) {
        match choice {
            1 => self.damage_bonus = self.damage_bonus.saturating_add(1).min(3),
            2 => self.fire_rate_scale = (self.fire_rate_scale - 0.10).max(0.65),
            3 => {
                self.max_health = self.max_health.saturating_add(20).min(160);
                self.health = self.health.saturating_add(20).min(self.max_health);
            }
            _ => return,
        }
        self.upgrade_pending = false;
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
    fn wave_waits_until_all_budgeted_enemies_are_defeated() {
        let mut game = Game::new(80, 24);
        let input = InputState::default();
        game.wave_spawn_remaining = 0;
        game.enemies.push(Enemy {
            position: game.player + Vec2::X * 10.0,
            health: 10,
            kind: EnemyKind::Grunt,
            attack_windup: 0.0,
            hit_flash: 0.0,
            attack_cooldown: 0.0,
        });

        for _ in 0..600 {
            game.update(1.0 / 120.0, 80, 24, &input);
        }
        assert_eq!(game.wave, 1);

        game.enemies.clear();
        for _ in 0..299 {
            game.update(1.0 / 120.0, 80, 24, &input);
        }
        assert_eq!(game.wave, 1);
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.wave, 2);
    }

    #[test]
    fn scheduled_boss_prevents_wave_clear_transition() {
        let mut game = Game::new(80, 24);
        let input = InputState::default();
        game.wave = 5;
        game.wave_spawn_remaining = 0;
        game.spawn_timer = 0.0;

        for _ in 0..600 {
            game.update(1.0 / 120.0, 80, 24, &input);
        }
        assert_eq!(game.wave, 5);
        assert_eq!(game.boss_spawned_wave, 5);
        assert!(game.enemies.iter().any(|enemy| enemy.kind == EnemyKind::Boss));
    }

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
    fn wave_director_advances_after_clear_and_increases_spawn_pressure() {
        let mut game = Game::new(80, 24);
        let input = InputState::default();
        assert_eq!(game.wave, 1);
        game.wave_spawn_remaining = 0;
        game.enemies.push(Enemy {
            position: game.player + Vec2::X * 20.0,
            health: 10,
            kind: EnemyKind::Grunt,
            attack_windup: 0.0,
            hit_flash: 0.0,
            attack_cooldown: 0.0,
        });

        game.update(24.1, 80, 24, &input);
        assert_eq!(game.wave, 1);
        assert_eq!(game.wave_spawn_remaining, 0);

        game.enemies.clear();
        game.update(2.5, 80, 24, &input);
        assert_eq!(game.wave, 2);
        assert_eq!(game.wave_spawn_remaining, 8);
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
    fn player_and_projectiles_are_blocked_by_arena_obstacles() {
        let mut game = Game::new(80, 24);
        let obstacle_center = game.player + Vec2::X * 2.0;
        game.obstacles = vec![Obstacle {
            center: obstacle_center,
            half_extents: Vec2::new(1.5, 2.5),
        }];
        let mut input = InputState::default();
        input.handle(crossterm::event::Event::Key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('d'),
            crossterm::event::KeyModifiers::NONE,
        )));
        let before = game.player;
        game.update(0.1, 80, 24, &input);
        assert_eq!(game.player, before);

        game.projectiles.push(Projectile {
            position: obstacle_center,
            velocity: Vec2::ZERO,
            lifetime: 1.0,
            damage: 1,
        });
        game.update(1.0 / 120.0, 80, 24, &InputState::default());
        assert!(game.projectiles.is_empty());
    }

    #[test]
    fn seeded_arena_generation_is_reproducible_and_varies_by_seed() {
        let first = Game::new_seeded(100, 35, 12345);
        let repeat = Game::new_seeded(100, 35, 12345);
        let alternate = Game::new_seeded(100, 35, 12346);
        assert_eq!(first.obstacles.len(), 4);
        assert_eq!(first.obstacles[0].center, repeat.obstacles[0].center);
        assert_ne!(first.obstacles[0].center, alternate.obstacles[0].center);
        assert_eq!(first.arena_seed, 12345);
    }

    #[test]
    fn enemy_steering_routes_around_an_obstacle_instead_of_stalling() {
        let mut game = Game::new(80, 24);
        game.player = Vec2::new(42.0, 20.0);
        game.obstacles = vec![Obstacle {
            center: Vec2::new(31.0, 20.0),
            half_extents: Vec2::new(2.5, 4.0),
        }];
        let start = Vec2::new(20.0, 20.0);
        game.enemies.push(Enemy {
            position: start,
            health: 10,
            kind: EnemyKind::Grunt,
            attack_windup: 0.0,
            hit_flash: 0.0,
            attack_cooldown: 100.0,
        });

        for _ in 0..900 {
            game.update(1.0 / 120.0, 80, 24, &InputState::default());
        }

        let enemy = game.enemies.first().expect("enemy should remain alive");
        assert!(enemy.position.distance(game.player) < start.distance(game.player));
        assert!(!blocked(enemy.position, 1.0, &game.obstacles));
        assert!(enemy.position.x > 34.0, "enemy should pass the obstacle: {:?}", enemy.position);
    }

    #[test]
    fn arena_obstacle_collision_uses_circle_to_rectangle_distance() {
        let obstacle = Obstacle {
            center: Vec2::new(10.0, 10.0),
            half_extents: Vec2::new(2.0, 2.0),
        };
        assert!(overlaps_obstacle(Vec2::new(10.0, 10.0), 1.0, &obstacle));
        assert!(!overlaps_obstacle(Vec2::new(20.0, 10.0), 1.0, &obstacle));
    }

    #[test]
    fn health_pickup_restores_health_without_exceeding_maximum() {
        let mut game = Game::new(80, 24);
        game.health = 90;
        game.max_health = 120;
        game.pickups.push(Pickup {
            position: game.player,
            kind: PickupKind::Health,
            lifetime: 5.0,
        });
        game.update(1.0 / 120.0, 80, 24, &InputState::default());
        assert_eq!(game.health, 110);
        assert!(game.pickups.is_empty());
    }

    #[test]
    fn ammo_pickup_refills_current_weapon_reserve_with_a_cap() {
        let mut game = Game::new(80, 24);
        game.reserve[0] = PLAYER_MAX_RESERVE[0] - 4;
        game.pickups.push(Pickup {
            position: game.player,
            kind: PickupKind::Ammo,
            lifetime: 5.0,
        });
        game.update(1.0 / 120.0, 80, 24, &InputState::default());
        assert_eq!(game.reserve[0], PLAYER_MAX_RESERVE[0]);
    }

    #[test]
    fn wave_spawn_budget_is_bounded_and_boss_spawns_every_fifth_wave() {
        let mut game = Game::new(80, 24);
        game.wave = 5;
        game.wave_spawn_remaining = 0;
        game.spawn_timer = 0.0;
        game.update(1.0 / 120.0, 80, 24, &InputState::default());
        assert_eq!(game.boss_spawned_wave, 5);
        assert!(game.enemies.iter().any(|enemy| enemy.kind == EnemyKind::Boss));
        assert!(game.wave_spawn_remaining <= 30);
    }

    #[test]
    fn shooter_and_boss_have_distinct_ranged_attack_profiles() {
        assert!(EnemyKind::Boss.health() > EnemyKind::Elite.health());
        assert!(EnemyKind::Boss.contact_damage() > EnemyKind::Shooter.contact_damage());
        let mut game = Game::new(80, 24);
        game.enemies.push(Enemy {
            position: game.player + Vec2::X * 12.0,
            health: EnemyKind::Shooter.health(),
            kind: EnemyKind::Shooter,
            attack_windup: 0.0,
            hit_flash: 0.0,
            attack_cooldown: 0.0,
        });
        game.update(0.1, 80, 24, &InputState::default());
        assert!(game.enemies[0].attack_windup > 0.0);
    }

    #[test]
    fn boss_fires_a_telegraphed_fan_of_projectiles() {
        let mut game = Game::new(80, 24);
        game.enemies.push(Enemy {
            position: game.player + Vec2::X * 12.0,
            health: EnemyKind::Boss.health(),
            kind: EnemyKind::Boss,
            attack_windup: 0.0,
            hit_flash: 0.0,
            attack_cooldown: 0.0,
        });
        for _ in 0..10 {
            game.update(0.1, 80, 24, &InputState::default());
        }
        assert_eq!(game.enemy_projectiles.len(), 5);
    }

    #[test]
    fn firing_creates_a_short_lived_muzzle_particle() {
        let mut game = Game::new(80, 24);
        let mut input = InputState::default();
        input.firing = true;
        game.update(1.0 / 120.0, 80, 24, &input);
        assert_eq!(game.particles.iter().filter(|particle| particle.kind == ParticleKind::Muzzle).count(), 1);
        assert_eq!(game.particles.iter().filter(|particle| particle.kind == ParticleKind::ProjectileTrail).count(), 1);
        assert!(game.muzzle_flash_timer > 0.0);
        for _ in 0..12 {
            game.update(1.0 / 120.0, 80, 24, &InputState::default());
        }
        assert!(game.particles.iter().all(|particle| particle.kind != ParticleKind::Muzzle));
        assert!(game.particles.iter().any(|particle| particle.kind == ParticleKind::ProjectileTrail));
    }

    #[test]
    fn enemy_projectiles_emit_distinct_trails() {
        let mut game = Game::new(80, 24);
        game.enemy_projectiles.push(Projectile {
            position: game.player + Vec2::X * 20.0,
            velocity: Vec2::X * -10.0,
            lifetime: 1.0,
            damage: 1,
        });
        game.update(1.0 / 120.0, 80, 24, &InputState::default());
        assert!(game.particles.iter().any(|particle| particle.kind == ParticleKind::EnemyTrail));
    }

    #[test]
    fn enemy_death_emits_bounded_impact_particles() {
        let mut game = Game::new(80, 24);
        let target = game.player + Vec2::X * 3.0;
        game.enemies.push(Enemy {
            position: target,
            health: 1,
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
        assert_eq!(game.particles.iter().filter(|particle| particle.kind == ParticleKind::Death).count(), 5);
        assert_eq!(game.particles.iter().filter(|particle| particle.kind == ParticleKind::Impact).count(), 3);
    }

    #[test]
    fn campaign_advances_after_each_boss_and_completes_after_mission_three() {
        let mut game = Game::new_campaign(80, 24);
        for (mission, boss_wave) in [(2, 5), (3, 10)] {
            game.wave = boss_wave;
            game.boss_spawned_wave = boss_wave;
            game.wave_spawn_remaining = 0;
            game.enemies.push(Enemy {
                position: game.player + Vec2::X * 3.0,
                health: 0,
                kind: EnemyKind::Boss,
                attack_windup: 0.0,
                hit_flash: 0.0,
                attack_cooldown: 0.0,
            });
            game.update(1.0 / 120.0, 80, 24, &InputState::default());
            assert_eq!(game.campaign_mission, mission);
            assert!(game.upgrade_pending);
            let mut choice = InputState::default();
            choice.upgrade_choice = Some(1);
            game.update(1.0 / 120.0, 80, 24, &choice);
        }
        game.wave = 15;
        game.boss_spawned_wave = 15;
        game.wave_spawn_remaining = 0;
        game.enemies.push(Enemy {
            position: game.player + Vec2::X * 3.0,
            health: 0,
            kind: EnemyKind::Boss,
            attack_windup: 0.0,
            hit_flash: 0.0,
            attack_cooldown: 0.0,
        });
        game.update(1.0 / 120.0, 80, 24, &InputState::default());
        assert!(game.campaign_complete);
        assert!(!game.alive);
        assert!(!game.upgrade_pending);
    }

    #[test]
    fn boss_defeat_unlocks_a_choice_of_permanent_run_upgrades() {
        let mut game = Game::new(80, 24);
        game.enemies.push(Enemy {
            position: game.player + Vec2::X * 3.0,
            health: 0,
            kind: EnemyKind::Boss,
            attack_windup: 0.0,
            hit_flash: 0.0,
            attack_cooldown: 0.0,
        });
        game.update(1.0 / 120.0, 80, 24, &InputState::default());
        assert!(game.upgrade_pending);

        let mut choice = InputState::default();
        choice.upgrade_choice = Some(1);
        game.update(1.0 / 120.0, 80, 24, &choice);
        assert_eq!(game.damage_bonus, 1);
        assert!(!game.upgrade_pending);
    }

    #[test]
    fn fire_rate_upgrade_is_permanent_and_has_a_lower_bound() {
        let mut game = Game::new(80, 24);
        game.upgrade_pending = true;
        let mut choice = InputState::default();
        choice.upgrade_choice = Some(2);
        for _ in 0..8 {
            game.upgrade_pending = true;
            game.update(1.0 / 120.0, 80, 24, &choice);
        }
        assert_eq!(game.fire_rate_scale, 0.65);
        assert!(!game.upgrade_pending);
    }

    #[test]
    fn vitality_upgrade_increases_the_health_cap_and_restores_health() {
        let mut game = Game::new(80, 24);
        game.health = 80;
        game.upgrade_pending = true;
        let mut choice = InputState::default();
        choice.upgrade_choice = Some(3);
        game.update(1.0 / 120.0, 80, 24, &choice);
        assert_eq!(game.max_health, 120);
        assert_eq!(game.health, 100);
    }

    #[test]
    fn elite_and_boss_profiles_are_distinct_from_regular_enemies() {
        assert!(EnemyKind::Elite.health() > EnemyKind::Heavy.health());
        assert!(EnemyKind::Boss.health() > EnemyKind::Elite.health());
        assert!(EnemyKind::Shooter.speed() < EnemyKind::Runner.speed());
    }

    #[test]
    fn three_defeats_create_bounded_pickups() {
        let mut game = Game::new(80, 24);
        for offset in [3.0, 6.0, 9.0] {
            let target = game.player + Vec2::X * offset;
            game.enemies.push(Enemy {
                position: target,
                health: 1,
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
        }
        game.update(1.0 / 120.0, 80, 24, &InputState::default());
        assert_eq!(game.kills, 3);
        assert_eq!(game.pickups.len(), 3);
        assert!(game.pickups.len() <= MAX_PICKUPS);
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
