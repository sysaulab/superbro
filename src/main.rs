mod input;
mod level;
mod physics;
mod render;
mod transition;

use crossterm::{
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use input::InputManager;
use level::{Level, WorldConfig};
use physics::{PlayerPower, World};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use transition::{LevelTransition, WipeStyle};

fn resolve_levels_dir(arg: Option<&str>) -> PathBuf {
    match arg {
        Some(raw) => {
            let p = PathBuf::from(raw);
            if p.is_file() {
                p.parent()
                    .filter(|d| !d.as_os_str().is_empty())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."))
            } else {
                p
            }
        }
        None => PathBuf::from("stages/levels"),
    }
}

fn resolve_world_config_path(levels_dir: &Path) -> PathBuf {
    if let Some(stage_root) = levels_dir.parent() {
        let candidate = stage_root.join("world.toml");
        if candidate.exists() {
            return candidate;
        }
    }
    PathBuf::from("stages/world.toml")
}

fn discover_levels_alphabetical(levels_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir(levels_dir)
        .map_err(|e| format!("Failed to read levels directory '{}': {e}", levels_dir.display()))?;

    let mut levels: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("txt"))
        .collect();

    levels.sort_by(|a, b| {
        let name_a = a.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let name_b = b.file_name().and_then(|s| s.to_str()).unwrap_or("");
        name_a.cmp(name_b)
    });

    if levels.is_empty() {
        return Err(format!(
            "No .txt level files found in '{}'",
            levels_dir.display()
        ));
    }

    Ok(levels)
}

fn build_next_world(
    path: &Path,
    world_cfg: &WorldConfig,
    carry_score: u32,
    carry_coins: u32,
    carry_power: PlayerPower,
) -> Result<World, String> {
    let lvl = Level::load_from_file(path, world_cfg)?;
    let mut next_world = World::new(lvl);
    next_world.score = carry_score;
    next_world.coins = carry_coins;
    if carry_power == PlayerPower::Super {
        next_world.player.y -= 0.95;
        next_world.player.power = PlayerPower::Super;
    }
    Ok(next_world)
}

fn format_level_title(path: &Path, fallback_meta_name: &str) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("LEVEL");
    if fallback_meta_name.is_empty() {
        stem.replace('_', " ").to_uppercase()
    } else {
        format!("{} ({})", fallback_meta_name, stem)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arg_str = env::args().nth(1);
    let levels_dir = resolve_levels_dir(arg_str.as_deref());
    let world_cfg_path = resolve_world_config_path(&levels_dir);

    let world_cfg = WorldConfig::load_from_file(&world_cfg_path)
        .map_err(|e| format!("Could not load '{}': {}", world_cfg_path.display(), e))?;

    let level_list = discover_levels_alphabetical(&levels_dir)?;
    let mut level_idx: usize = 0;

    let initial_level = Level::load_from_file(&level_list[level_idx], &world_cfg)
        .map_err(|e| format!("Could not load '{}': {}", level_list[level_idx].display(), e))?;

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut input_mgr = InputManager::new();
    let mut world = World::new(initial_level);
    let mut transition = LevelTransition::new(48, WipeStyle::LeftToRight);

    let tick_rate = Duration::from_nanos(1_000_000_000 / 60);
    let mut last_tick = Instant::now();

    loop {
        let now = Instant::now();
        if now.duration_since(last_tick) >= tick_rate {
            last_tick = now;

            let input_state = input_mgr.poll();
            if input_state.quit_pressed {
                break;
            }
            if input_state.restart_pressed && !transition.active {
                if let Ok(reloaded) = Level::load_from_file(&level_list[level_idx], &world_cfg) {
                    world = World::new(reloaded);
                }
            }

            if world.player.won && !transition.active {
                let next_idx = (level_idx + 1) % level_list.len();
                let next_title = format_level_title(&level_list[next_idx], &world_cfg.meta.name);
                transition.start(next_title);
            }

            if transition.tick() {
                let next_idx = (level_idx + 1) % level_list.len();
                let carry_score = world.score;
                let carry_coins = world.coins;
                let carry_power = world.player.power;

                if let Ok(next_world) = build_next_world(
                    &level_list[next_idx],
                    &world_cfg,
                    carry_score,
                    carry_coins,
                    carry_power,
                ) {
                    level_idx = next_idx;
                    world = next_world;
                } else if let Ok(reloaded) = build_next_world(
                    &level_list[level_idx],
                    &world_cfg,
                    carry_score,
                    carry_coins,
                    carry_power,
                ) {
                    world = reloaded;
                }
            }

            world.tick(&input_state);
            terminal.draw(|f| render::draw(f, &mut world, &input_state, &transition))?;
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())
}