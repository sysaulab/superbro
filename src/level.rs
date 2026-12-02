use serde::Deserialize;
use std::fs;
use std::path::Path;

#[derive(Deserialize, Clone, Debug)]
pub struct StageMeta {
    pub name: String,
    pub author: String,
    pub time_limit: u32,
    pub bg_color: String,
    pub ground_color: String,
    pub accent_color: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct PhysicsConfig {
    pub gravity: f32,
    pub fall_gravity_multiplier: f32,
    pub max_fall_speed: f32,
    pub walk_accel: f32,
    pub run_accel: f32,
    pub friction: f32,
    pub skid_decel: f32,
    pub max_walk_speed: f32,
    pub max_run_speed: f32,
    pub jump_impulse: f32,
    pub run_jump_bonus: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct WorldConfig {
    pub meta: StageMeta,
    pub physics: PhysicsConfig,
}

impl WorldConfig {
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let raw =
            fs::read_to_string(path).map_err(|e| format!("Failed to read world config: {e}"))?;
        toml::from_str(&raw).map_err(|e| format!("Invalid world.toml syntax: {e}"))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Empty,
    Ground,
    Semisolid,
    QuestionCoin,
    QuestionPowerup,
    UsedBlock,
    Brick,
    SlopeUp,   // '/'
    SlopeDown, // '\'
    GoalFlag,
}

impl Tile {
    pub fn is_solid(self) -> bool {
        matches!(
            self,
            Tile::Ground
                | Tile::QuestionCoin
                | Tile::QuestionPowerup
                | Tile::UsedBlock
                | Tile::Brick
        )
    }

    pub fn is_slope(self) -> bool {
        matches!(self, Tile::SlopeUp | Tile::SlopeDown)
    }
}

#[derive(Clone, Debug)]
pub struct SpawnPoint {
    pub kind: SpawnKind,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpawnKind {
    Player,
    Walker,
    Shell,
    Mushroom,
    Coin,
}

#[derive(Clone, Debug)]
pub struct Level {
    pub meta: StageMeta,
    pub physics: PhysicsConfig,
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<Vec<Tile>>,
    pub bump_offsets: Vec<Vec<f32>>,
    pub spawns: Vec<SpawnPoint>,
}

impl Level {
    pub fn load_from_file<P: AsRef<Path>>(
        level_path: P,
        world_cfg: &WorldConfig,
    ) -> Result<Self, String> {
        let raw = fs::read_to_string(level_path)
            .map_err(|e| format!("Failed to read level file: {e}"))?;

        let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();

        if lines.is_empty() {
            return Err("Level layout cannot be empty".into());
        }

        let height = lines.len();
        let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);

        let mut tiles = vec![vec![Tile::Empty; width]; height];
        let bump_offsets = vec![vec![0.0; width]; height];
        let mut spawns = Vec::new();

        for (y, line) in lines.iter().enumerate() {
            for (x, ch) in line.chars().enumerate() {
                let fx = x as f32;
                let fy = y as f32;
                match ch {
                    '#' => tiles[y][x] = Tile::Ground,
                    '=' => tiles[y][x] = Tile::Semisolid,
                    '?' => tiles[y][x] = Tile::QuestionCoin,
                    '!' => tiles[y][x] = Tile::QuestionPowerup,
                    'B' => tiles[y][x] = Tile::Brick,
                    '/' => tiles[y][x] = Tile::SlopeUp,
                    '\\' => tiles[y][x] = Tile::SlopeDown,
                    'F' => tiles[y][x] = Tile::GoalFlag,
                    'P' => spawns.push(SpawnPoint {
                        kind: SpawnKind::Player,
                        x: fx,
                        y: fy,
                    }),
                    'G' => spawns.push(SpawnPoint {
                        kind: SpawnKind::Walker,
                        x: fx,
                        y: fy,
                    }),
                    'K' => spawns.push(SpawnPoint {
                        kind: SpawnKind::Shell,
                        x: fx,
                        y: fy,
                    }),
                    'M' => spawns.push(SpawnPoint {
                        kind: SpawnKind::Mushroom,
                        x: fx,
                        y: fy,
                    }),
                    'o' => spawns.push(SpawnPoint {
                        kind: SpawnKind::Coin,
                        x: fx,
                        y: fy,
                    }),
                    _ => tiles[y][x] = Tile::Empty,
                }
            }
        }

        Ok(Self {
            meta: world_cfg.meta.clone(),
            physics: world_cfg.physics.clone(),
            width,
            height,
            tiles,
            bump_offsets,
            spawns,
        })
    }

    pub fn get_tile(&self, x: isize, y: isize) -> Tile {
        if x < 0 || x >= self.width as isize {
            return Tile::Ground;
        }
        if y < 0 || y >= self.height as isize {
            return Tile::Empty;
        }
        self.tiles[y as usize][x as usize]
    }
}