use crate::input::InputState;
use crate::level::{Level, SpawnKind, Tile};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlayerPower {
    Small,
    Super,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing: i8, // -1 left, 1 right
    pub power: PlayerPower,
    pub on_ground: bool,
    pub coyote_timer: u8,
    pub jump_buffer: u8,
    pub p_meter: f32, // 0.0 to 1.0
    pub invuln_timer: u8,
    pub dead: bool,
    pub won: bool,
    pub anim_frame: f32,
}

impl Player {
    pub fn width(&self) -> f32 {
        0.85
    }

    pub fn height(&self) -> f32 {
        match self.power {
            PlayerPower::Small => 0.95,
            PlayerPower::Super => 1.9,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntityKind {
    Walker,
    ShellWalk,
    ShellIdle,
    ShellSpin,
    Mushroom,
    Coin,
}

#[derive(Clone, Debug)]
pub struct Entity {
    pub kind: EntityKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub width: f32,
    pub height: f32,
    pub alive: bool,
    pub shell_cooldown: u8,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub ch: char,
    pub life: u8,
}

pub struct World {
    pub level: Level,
    pub player: Player,
    pub entities: Vec<Entity>,
    pub particles: Vec<Particle>,
    pub score: u32,
    pub coins: u32,
    pub time_ticks: u32,
    pub camera_x: f32,
    pub camera_y: f32,
}

impl World {
    pub fn new(level: Level) -> Self {
        let mut spawn_x = 2.0;
        let mut spawn_y = 5.0;
        let mut entities = Vec::new();

        for sp in &level.spawns {
            match sp.kind {
                SpawnKind::Player => {
                    spawn_x = sp.x + 0.075;
                    spawn_y = sp.y + 0.05;
                }
                SpawnKind::Walker => entities.push(Entity {
                    kind: EntityKind::Walker,
                    x: sp.x + 0.075,
                    y: sp.y + 0.05,
                    vx: -0.045,
                    vy: 0.0,
                    width: 0.85,
                    height: 0.95,
                    alive: true,
                    shell_cooldown: 0,
                }),
                SpawnKind::Shell => entities.push(Entity {
                    kind: EntityKind::ShellWalk,
                    x: sp.x + 0.075,
                    y: sp.y + 0.05,
                    vx: -0.045,
                    vy: 0.0,
                    width: 0.85,
                    height: 0.95,
                    alive: true,
                    shell_cooldown: 0,
                }),
                SpawnKind::Mushroom => entities.push(Entity {
                    kind: EntityKind::Mushroom,
                    x: sp.x + 0.075,
                    y: sp.y + 0.05,
                    vx: 0.055,
                    vy: 0.0,
                    width: 0.85,
                    height: 0.95,
                    alive: true,
                    shell_cooldown: 0,
                }),
                SpawnKind::Coin => entities.push(Entity {
                    kind: EntityKind::Coin,
                    x: sp.x + 0.15,
                    y: sp.y + 0.15,
                    vx: 0.0,
                    vy: 0.0,
                    width: 0.7,
                    height: 0.7,
                    alive: true,
                    shell_cooldown: 0,
                }),
            }
        }

        let time_ticks = level.meta.time_limit * 60;

        Self {
            level,
            player: Player {
                x: spawn_x,
                y: spawn_y,
                vx: 0.0,
                vy: 0.0,
                facing: 1,
                power: PlayerPower::Small,
                on_ground: false,
                coyote_timer: 0,
                jump_buffer: 0,
                p_meter: 0.0,
                invuln_timer: 0,
                dead: false,
                won: false,
                anim_frame: 0.0,
            },
            entities,
            particles: Vec::new(),
            score: 0,
            coins: 0,
            time_ticks,
            camera_x: 0.0,
            camera_y: 0.0,
        }
    }

    pub fn tick(&mut self, input: &InputState) {
        for row in &mut self.level.bump_offsets {
            for offset in row.iter_mut() {
                if *offset < 0.0 {
                    *offset = (*offset + 0.08).min(0.0);
                }
            }
        }

        self.update_particles();

        if self.player.dead || self.player.won {
            if self.player.dead {
                self.player.vy += self.level.physics.gravity;
                self.player.y += self.player.vy;
            }
            return;
        }

        if self.time_ticks > 0 {
            self.time_ticks -= 1;
        } else {
            self.kill_player();
            return;
        }

        if self.player.invuln_timer > 0 {
            self.player.invuln_timer -= 1;
        }

        self.update_player(input);
        self.update_entities();
        self.check_goal_and_pit();
    }

    fn update_player(&mut self, input: &InputState) {
        let cfg = self.level.physics.clone();

        if input.jump_pressed {
            self.player.jump_buffer = 6;
        } else if self.player.jump_buffer > 0 {
            self.player.jump_buffer -= 1;
        }

        if self.player.on_ground {
            self.player.coyote_timer = 6;
        } else if self.player.coyote_timer > 0 {
            self.player.coyote_timer -= 1;
        }

        let dir = (input.right as i8) - (input.left as i8);
        let max_speed = if input.run {
            cfg.max_run_speed
        } else {
            cfg.max_walk_speed
        };
        let accel = if input.run {
            cfg.run_accel
        } else {
            cfg.walk_accel
        };

        if dir != 0 {
            self.player.facing = dir;
            let fdir = dir as f32;
            if self.player.vx * fdir < 0.0 {
                self.player.vx += fdir * cfg.skid_decel;
            } else {
                self.player.vx += fdir * accel;
                // Cap speed — this was previously `.max(max_speed)` which never capped.
                if self.player.vx.abs() > max_speed {
                    self.player.vx = self.player.vx.signum() * max_speed;
                }
            }
        } else if self.player.on_ground {
            if self.player.vx.abs() <= cfg.friction {
                self.player.vx = 0.0;
            } else {
                self.player.vx -= self.player.vx.signum() * cfg.friction;
            }
        }

        if self.player.on_ground && input.run && self.player.vx.abs() >= cfg.max_run_speed * 0.92 {
            self.player.p_meter = (self.player.p_meter + 0.025).min(1.0);
        } else if !input.run || self.player.vx.abs() < cfg.max_walk_speed {
            self.player.p_meter = (self.player.p_meter - 0.015).max(0.0);
        }

        if self.player.jump_buffer > 0 && self.player.coyote_timer > 0 {
            let speed_ratio = (self.player.vx.abs() / cfg.max_run_speed).min(1.0);
            let p_bonus = if self.player.p_meter >= 0.99 {
                cfg.run_jump_bonus * 1.25
            } else {
                cfg.run_jump_bonus * speed_ratio
            };
            self.player.vy = cfg.jump_impulse - p_bonus;
            self.player.on_ground = false;
            self.player.coyote_timer = 0;
            self.player.jump_buffer = 0;
        }

        if !input.jump_held && self.player.vy < -0.22 {
            self.player.vy *= 0.68;
        }

        let grav = if self.player.vy > 0.0 {
            cfg.gravity * cfg.fall_gravity_multiplier
        } else {
            cfg.gravity
        };
        self.player.vy = (self.player.vy + grav).min(cfg.max_fall_speed);

        self.player.x += self.player.vx;
        self.resolve_player_x();

        let prev_bottom = self.player.y + self.player.height();
        self.player.y += self.player.vy;
        self.player.on_ground = false;
        self.resolve_player_y(prev_bottom);

        if self.player.on_ground && self.player.vx.abs() > 0.02 {
            self.player.anim_frame += self.player.vx.abs() * 1.4;
        } else if !self.player.on_ground {
            self.player.anim_frame = 1.0;
        } else {
            self.player.anim_frame = 0.0;
        }
    }

fn resolve_player_x(&mut self) {
        let w = self.player.width();
        let h = self.player.height();

        if self.player.vx == 0.0 {
            return;
        }

        // Sub-step horizontal movement when moving fast so walls cannot be tunneled
        let max_step = 0.25_f32;
        let total_dx = self.player.vx;
        let steps = (total_dx.abs() / max_step).ceil().max(1.0) as usize;
        let step_dx = total_dx / steps as f32;

        // Undo full move first, then advance in bounded sub-steps
        self.player.x -= total_dx;

        for _ in 0..steps {
            self.player.x += step_dx;

            let min_y = (self.player.y + 0.05).floor() as isize;
            let max_y = (self.player.y + h - 0.05).floor() as isize;

            if step_dx > 0.0 {
                let right_tile = (self.player.x + w).floor() as isize;
                let mut hit = false;
                for ty in min_y..=max_y {
                    if self.level.get_tile(right_tile, ty).is_solid() {
                        hit = true;
                        break;
                    }
                }
                if hit {
                    self.player.x = right_tile as f32 - w;
                    self.player.vx = 0.0;
                    break;
                }
            } else if step_dx < 0.0 {
                let left_tile = self.player.x.floor() as isize;
                let mut hit = false;
                for ty in min_y..=max_y {
                    if self.level.get_tile(left_tile, ty).is_solid() {
                        hit = true;
                        break;
                    }
                }
                if hit {
                    self.player.x = (left_tile + 1) as f32;
                    self.player.vx = 0.0;
                    break;
                }
            }
        }
    }

    fn resolve_player_y(&mut self, prev_bottom: f32) {
        let w = self.player.width();
        let h = self.player.height();
        let min_x = (self.player.x + 0.08).floor() as isize;
        let max_x = (self.player.x + w - 0.08).floor() as isize;
        let foot_y = self.player.y + h;

        // 1. Check slope tiles overlapping player's horizontal span (prefer leading/center foot)
        let sample_xs = [
            self.player.x + w * 0.5,
            if self.player.vx >= 0.0 {
                self.player.x + w - 0.08
            } else {
                self.player.x + 0.08
            },
        ];

        let mut best_slope_y: Option<f32> = None;

        for sx_f in sample_xs {
            let sx = sx_f.floor() as isize;
            let sy = foot_y.floor() as isize;
            let local_x = (sx_f - sx as f32).clamp(0.0, 1.0);

            for check_y in [sy - 1, sy, sy + 1] {
                let tile = self.level.get_tile(sx, check_y);
                if tile.is_slope() && self.player.vy >= -0.08 {
                    let surface_y = match tile {
                        Tile::SlopeUp => (check_y as f32 + 1.0) - local_x,
                        Tile::SlopeDown => check_y as f32 + local_x,
                        _ => continue,
                    };

                    // Snap if walking on slope or descending onto it (generous tolerance for handoffs)
                    let near_surface = foot_y >= surface_y - 0.25
                        && (prev_bottom <= surface_y + 0.45 || self.player.on_ground);

                    if near_surface {
                        best_slope_y = Some(match best_slope_y {
                            Some(cur) => cur.min(surface_y),
                            None => surface_y,
                        });
                    }
                }
            }
        }

        // 2. Vertical Solid & Semisolid Tiles (also runs alongside slope check for smooth handoffs)
        let mut landed_y: Option<f32> = best_slope_y;

        if self.player.vy >= -0.05 {
            let bottom_tile = foot_y.floor() as isize;
            for check_ty in [bottom_tile - 1, bottom_tile, bottom_tile + 1] {
                let tile_top = check_ty as f32;
                for tx in min_x..=max_x {
                    let tile = self.level.get_tile(tx, check_ty);
                    let is_solid = tile.is_solid();
                    let is_semi = tile == Tile::Semisolid;

                    if is_solid || is_semi {
                        // Allow smooth handoff off the top or bottom of a slope onto an adjacent block/platform
                        let from_slope = best_slope_y.is_some();
                        let valid_landing = if is_solid {
                            foot_y >= tile_top
                                && (prev_bottom <= tile_top + 0.35 || from_slope || self.player.on_ground)
                        } else {
                            foot_y >= tile_top
                                && (prev_bottom <= tile_top + 0.22 || from_slope)
                        };

                        if valid_landing {
                            landed_y = Some(match landed_y {
                                Some(cur) => cur.min(tile_top),
                                None => tile_top,
                            });
                        }
                    }
                }
            }
        }

        if let Some(floor_y) = landed_y {
            self.player.y = floor_y - h;
            self.player.vy = 0.0;
            self.player.on_ground = true;
            return;
        }

        // 3. Ceiling collision when moving upward
        if self.player.vy < 0.0 {
            let top_tile = self.player.y.floor() as isize;
            let head_tx = (self.player.x + w * 0.5).floor() as isize;
            let mut hit_ceiling = false;

            for tx in min_x..=max_x {
                if self.level.get_tile(tx, top_tile).is_solid() {
                    hit_ceiling = true;
                }
            }

            if hit_ceiling {
                self.player.y = (top_tile + 1) as f32;
                self.player.vy = 0.05;
                self.hit_block_from_below(head_tx, top_tile);
            }
        }
    }

    fn hit_block_from_below(&mut self, tx: isize, ty: isize) {
        let tile = self.level.get_tile(tx, ty);
        let ux = tx as usize;
        let uy = ty as usize;

        match tile {
            Tile::QuestionCoin => {
                self.level.tiles[uy][ux] = Tile::UsedBlock;
                self.level.bump_offsets[uy][ux] = -0.45;
                self.coins += 1;
                self.score += 100;
                self.spawn_particle(tx as f32 + 0.5, ty as f32 - 0.5, 0.0, -0.25, '$', 18);
            }
            Tile::QuestionPowerup => {
                self.level.tiles[uy][ux] = Tile::UsedBlock;
                self.level.bump_offsets[uy][ux] = -0.45;
                self.entities.push(Entity {
                    kind: EntityKind::Mushroom,
                    x: tx as f32 + 0.075,
                    y: ty as f32 - 0.95,
                    vx: 0.055,
                    vy: -0.1,
                    width: 0.85,
                    height: 0.95,
                    alive: true,
                    shell_cooldown: 0,
                });
            }
            Tile::Brick => {
                if self.player.power == PlayerPower::Super {
                    self.level.tiles[uy][ux] = Tile::Empty;
                    self.score += 50;
                    for (vx, vy) in [(-0.12, -0.3), (0.12, -0.3), (-0.08, -0.15), (0.08, -0.15)] {
                        self.spawn_particle(tx as f32 + 0.5, ty as f32 + 0.5, vx, vy, '*', 24);
                    }
                } else {
                    self.level.bump_offsets[uy][ux] = -0.35;
                }
            }
            _ => {}
        }
    }

    fn update_entities(&mut self) {
        let pw = self.player.width();
        let ph = self.player.height();

        for i in 0..self.entities.len() {
            if !self.entities[i].alive {
                continue;
            }
            if self.entities[i].shell_cooldown > 0 {
                self.entities[i].shell_cooldown -= 1;
            }

            if self.entities[i].kind != EntityKind::Coin {
                self.entities[i].vy = (self.entities[i].vy + 0.035).min(0.5);

                self.entities[i].x += self.entities[i].vx;
                let ew = self.entities[i].width;
                let eh = self.entities[i].height;
                let mid_y = (self.entities[i].y + eh * 0.5).floor() as isize;

                if self.entities[i].vx > 0.0 {
                    let rt = (self.entities[i].x + ew).floor() as isize;
                    if self.level.get_tile(rt, mid_y).is_solid() {
                        self.entities[i].x = rt as f32 - ew;
                        self.entities[i].vx = -self.entities[i].vx;
                    }
                } else if self.entities[i].vx < 0.0 {
                    let lt = self.entities[i].x.floor() as isize;
                    if self.level.get_tile(lt, mid_y).is_solid() {
                        self.entities[i].x = (lt + 1) as f32;
                        self.entities[i].vx = -self.entities[i].vx;
                    }
                }

                self.entities[i].y += self.entities[i].vy;
                let bt = (self.entities[i].y + eh).floor() as isize;
                let lx = (self.entities[i].x + 0.1).floor() as isize;
                let rx = (self.entities[i].x + ew - 0.1).floor() as isize;

                if self.level.get_tile(lx, bt).is_solid()
                    || self.level.get_tile(rx, bt).is_solid()
                    || self.level.get_tile(lx, bt) == Tile::Semisolid
                    || self.level.get_tile(rx, bt) == Tile::Semisolid
                {
                    self.entities[i].y = bt as f32 - eh;
                    self.entities[i].vy = 0.0;
                }

                if self.entities[i].y > self.level.height as f32 + 4.0 {
                    self.entities[i].alive = false;
                    continue;
                }
            }

            let ex = self.entities[i].x;
            let ey = self.entities[i].y;
            let ew = self.entities[i].width;
            let eh = self.entities[i].height;

            let overlap = self.player.x < ex + ew
                && self.player.x + pw > ex
                && self.player.y < ey + eh
                && self.player.y + ph > ey;

            if !overlap {
                continue;
            }

            match self.entities[i].kind {
                EntityKind::Coin => {
                    self.entities[i].alive = false;
                    self.coins += 1;
                    self.score += 100;
                }
                EntityKind::Mushroom => {
                    self.entities[i].alive = false;
                    self.score += 1000;
                    if self.player.power == PlayerPower::Small {
                        self.player.y -= 0.95;
                        self.player.power = PlayerPower::Super;
                    }
                }
                EntityKind::Walker => {
                    let stomping = self.player.vy > 0.0 && (self.player.y + ph - ey) < 0.55;
                    if stomping {
                        self.entities[i].alive = false;
                        self.player.vy = -0.42;
                        self.score += 200;
                        self.spawn_particle(ex + 0.4, ey + 0.4, 0.0, -0.1, '~', 14);
                    } else {
                        self.damage_player();
                    }
                }
                EntityKind::ShellWalk => {
                    let stomping = self.player.vy > 0.0 && (self.player.y + ph - ey) < 0.55;
                    if stomping {
                        self.entities[i].kind = EntityKind::ShellIdle;
                        self.entities[i].vx = 0.0;
                        self.entities[i].height = 0.65;
                        self.entities[i].y += 0.3;
                        self.entities[i].shell_cooldown = 10;
                        self.player.vy = -0.42;
                        self.score += 200;
                    } else {
                        self.damage_player();
                    }
                }
                EntityKind::ShellIdle => {
                    if self.entities[i].shell_cooldown == 0 {
                        let kick_dir = if (self.player.x + pw * 0.5) < (ex + ew * 0.5) {
                            1.0
                        } else {
                            -1.0
                        };
                        self.entities[i].kind = EntityKind::ShellSpin;
                        self.entities[i].vx = kick_dir * 0.34;
                        self.entities[i].shell_cooldown = 12;
                        self.score += 100;
                    }
                }
                EntityKind::ShellSpin => {
                    let stomping = self.player.vy > 0.0 && (self.player.y + ph - ey) < 0.55;
                    if stomping {
                        self.entities[i].kind = EntityKind::ShellIdle;
                        self.entities[i].vx = 0.0;
                        self.entities[i].shell_cooldown = 10;
                        self.player.vy = -0.42;
                    } else if self.entities[i].shell_cooldown == 0 {
                        self.damage_player();
                    }
                }
            }
        }

        // Spinning shells knock out other enemies
        for i in 0..self.entities.len() {
            if !self.entities[i].alive || self.entities[i].kind != EntityKind::ShellSpin {
                continue;
            }
            let ax = self.entities[i].x;
            let ay = self.entities[i].y;
            let aw = self.entities[i].width;
            let ah = self.entities[i].height;

            for j in 0..self.entities.len() {
                if i == j || !self.entities[j].alive {
                    continue;
                }
                if matches!(
                    self.entities[j].kind,
                    EntityKind::Walker | EntityKind::ShellWalk | EntityKind::ShellIdle
                ) {
                    let bx = self.entities[j].x;
                    let by = self.entities[j].y;
                    let bw = self.entities[j].width;
                    let bh = self.entities[j].height;

                    if ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by {
                        self.entities[j].alive = false;
                        self.score += 300;
                        self.spawn_particle(bx + 0.4, by, 0.0, -0.2, '!', 16);
                    }
                }
            }
        }
    }

    fn damage_player(&mut self) {
        if self.player.invuln_timer > 0 {
            return;
        }
        if self.player.power == PlayerPower::Super {
            self.player.power = PlayerPower::Small;
            self.player.invuln_timer = 75;
        } else {
            self.kill_player();
        }
    }

    fn kill_player(&mut self) {
        self.player.dead = true;
        self.player.vy = -0.55;
        self.player.vx = 0.0;
    }

    fn check_goal_and_pit(&mut self) {
        if self.player.y > self.level.height as f32 + 2.0 {
            self.kill_player();
            return;
        }

        let cx = (self.player.x + self.player.width() * 0.5).floor() as isize;
        let cy = (self.player.y + self.player.height() * 0.5).floor() as isize;
        if self.level.get_tile(cx, cy) == Tile::GoalFlag {
            self.player.won = true;
            self.score += (self.time_ticks / 60) * 50;
        }
    }

    fn spawn_particle(&mut self, x: f32, y: f32, vx: f32, vy: f32, ch: char, life: u8) {
        self.particles.push(Particle {
            x,
            y,
            vx,
            vy,
            ch,
            life,
        });
    }

    fn update_particles(&mut self) {
        for p in &mut self.particles {
            p.x += p.vx;
            p.y += p.vy;
            p.vy += 0.02;
            p.life = p.life.saturating_sub(1);
        }
        self.particles.retain(|p| p.life > 0);
    }

    pub fn update_camera(&mut self, view_w: f32, view_h: f32) {
        let look_ahead = self.player.facing as f32 * 4.5;
        let target_x = (self.player.x + look_ahead - view_w * 0.40)
            .clamp(0.0, (self.level.width as f32 - view_w).max(0.0));
        self.camera_x += (target_x - self.camera_x) * 0.14;

        let target_y = (self.player.y - view_h * 0.55)
            .clamp(0.0, (self.level.height as f32 - view_h).max(0.0));
        self.camera_y += (target_y - self.camera_y) * 0.14;
    }
}