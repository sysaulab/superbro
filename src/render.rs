use crate::input::InputState;
use crate::level::Tile;
use crate::physics::{EntityKind, PlayerPower, World};
use crate::transition::LevelTransition;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Widget},
    Frame,
};

pub const TILE_W: f32 = 3.0;
pub const TILE_H: f32 = 2.0;

fn parse_hex_color(hex: &str, fallback: Color) -> Color {
    let h = hex.trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return Color::Rgb(r, g, b);
        }
    }
    fallback
}

pub fn draw(
    frame: &mut Frame,
    world: &mut World,
    input: &InputState,
    transition: &LevelTransition,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(10)])
        .split(frame.area());

    draw_hud(frame, chunks[0], world, input);

    let view_w = chunks[1].width as f32 / TILE_W;
    let view_h = chunks[1].height as f32 / TILE_H;
    world.update_camera(view_w, view_h);

    frame.render_widget(StageViewport { world }, chunks[1]);
    transition.render(chunks[1], frame.buffer_mut());
}

fn draw_hud(frame: &mut Frame, area: Rect, world: &World, input: &InputState) {
    let p_filled = (world.player.p_meter * 6.0).round() as usize;
    let p_arrows: String = (0..6)
        .map(|i| if i < p_filled { '>' } else { '-' })
        .collect();
    let p_badge = if world.player.p_meter >= 0.99 {
        "[P]"
    } else {
        "[ ]"
    };

    let pad_status = match &input.active_gamepad {
        Some(name) => format!("PAD: {}", name.chars().take(16).collect::<String>()),
        None => "KB: Arrows/WASD + Z(Run) + X/Space(Jump)".to_string(),
    };

    let hud_line = Line::from(vec![
        Span::styled(
            format!(" {} ", world.level.meta.name),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" | "),
        Span::styled(
            format!("SCORE {:06}", world.score),
            Style::default().fg(Color::White),
        ),
        Span::raw(" | "),
        Span::styled(
            format!("COINS {:02}", world.coins),
            Style::default().fg(Color::Yellow),
        ),
        Span::raw(" | "),
        Span::styled(
            format!("P-METER {}{}", p_arrows, p_badge),
            Style::default().fg(if world.player.p_meter >= 0.99 {
                Color::LightRed
            } else {
                Color::Green
            }),
        ),
        Span::raw(" | "),
        Span::styled(
            format!("TIME {:03}", world.time_ticks / 60),
            Style::default().fg(Color::LightMagenta),
        ),
        Span::raw(" | "),
        Span::styled(pad_status, Style::default().fg(Color::DarkGray)),
    ]);

    let hud = Paragraph::new(hud_line).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray)),
    );
    frame.render_widget(hud, area);
}

struct StageViewport<'a> {
    world: &'a World,
}

impl<'a> Widget for StageViewport<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let bg = parse_hex_color(&self.world.level.meta.bg_color, Color::Rgb(16, 20, 31));
        let ground_fg =
            parse_hex_color(&self.world.level.meta.ground_color, Color::Rgb(74, 222, 128));
        let accent_fg =
            parse_hex_color(&self.world.level.meta.accent_color, Color::Rgb(250, 204, 21));

        // Fill background
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                buf[(x, y)].set_char(' ').set_bg(bg);
            }
        }

        let cam_x = self.world.camera_x;
        let cam_y = self.world.camera_y;

        // 1. Render 3x2 Tiles
        let start_tx = cam_x.floor() as isize;
        let end_tx = (cam_x + area.width as f32 / TILE_W).ceil() as isize;
        let start_ty = cam_y.floor() as isize;
        let end_ty = (cam_y + area.height as f32 / TILE_H).ceil() as isize;

        for ty in start_ty..=end_ty {
            for tx in start_tx..=end_tx {
                let tile = self.world.level.get_tile(tx, ty);
                if tile == Tile::Empty {
                    continue;
                }

                let bump = if tx >= 0
                    && tx < self.world.level.width as isize
                    && ty >= 0
                    && ty < self.world.level.height as isize
                {
                    self.world.level.bump_offsets[ty as usize][tx as usize]
                } else {
                    0.0
                };

                let sx = (area.left() as f32 + (tx as f32 - cam_x) * TILE_W).round() as i32;
                let sy = (area.top() as f32 + (ty as f32 + bump - cam_y) * TILE_H).round() as i32;

                match tile {
                    Tile::Ground => {
                        let is_top = !self.world.level.get_tile(tx, ty - 1).is_solid();
                        if is_top {
                            put_block(
                                buf,
                                area,
                                sx,
                                sy,
                                ["▀▀▀", "▒▒▒"],
                                ground_fg,
                                Color::Rgb(45, 35, 25),
                            );
                        } else {
                            put_block(
                                buf,
                                area,
                                sx,
                                sy,
                                ["▒▒▒", "▒▒▒"],
                                Color::Rgb(120, 85, 55),
                                Color::Rgb(30, 22, 16),
                            );
                        }
                    }
                    Tile::Semisolid => {
                        put_sprite(buf, area, sx, sy, &["═══"], Color::Rgb(147, 197, 253), bg);
                    }
                    Tile::QuestionCoin | Tile::QuestionPowerup => {
                        put_block(buf, area, sx, sy, ["???", "???"], Color::Black, accent_fg);
                    }
                    Tile::UsedBlock => {
                        put_block(
                            buf,
                            area,
                            sx,
                            sy,
                            ["░░░", "░░░"],
                            Color::DarkGray,
                            Color::Rgb(40, 40, 45),
                        );
                    }
                    Tile::Brick => {
                        put_block(
                            buf,
                            area,
                            sx,
                            sy,
                            ["▓▓▓", "▓▓▓"],
                            Color::Rgb(217, 119, 6),
                            Color::Rgb(120, 53, 15),
                        );
                    }
                    Tile::SlopeUp => {
                        put_sprite(buf, area, sx, sy, &["  /", "/  "], ground_fg, bg);
                    }
                    Tile::SlopeDown => {
                        put_sprite(buf, area, sx, sy, &["\\  ", "  \\"], ground_fg, bg);
                    }
                    Tile::GoalFlag => {
                        put_sprite(buf, area, sx, sy, &[" |⚑", " | "], Color::LightRed, bg);
                    }
                    Tile::Empty => {}
                }
            }
        }

        // 2. Render Entities
        for ent in &self.world.entities {
            if !ent.alive {
                continue;
            }
            let sx = (area.left() as f32 + (ent.x - cam_x) * TILE_W).round() as i32;
            let sy = (area.top() as f32 + (ent.y - cam_y) * TILE_H).round() as i32;

            match ent.kind {
                EntityKind::Coin => {
                    put_sprite(buf, area, sx, sy, &["(◉)"], Color::Yellow, bg);
                }
                EntityKind::Mushroom => {
                    put_sprite(
                        buf,
                        area,
                        sx,
                        sy,
                        &["/▲\\", "|o|"],
                        Color::LightRed,
                        bg,
                    );
                }
                EntityKind::Walker => {
                    let frame = if (self.world.time_ticks / 10) % 2 == 0 {
                        ["ò_ó", "/ \\"]
                    } else {
                        ["ò_ó", " | "]
                    };
                    put_sprite(buf, area, sx, sy, &frame, Color::Rgb(234, 88, 12), bg);
                }
                EntityKind::ShellWalk => {
                    put_sprite(
                        buf,
                        area,
                        sx,
                        sy,
                        &["{@}", "/|\\"],
                        Color::LightGreen,
                        bg,
                    );
                }
                EntityKind::ShellIdle => {
                    put_sprite(buf, area, sx, sy, &["[@]"], Color::Green, bg);
                }
                EntityKind::ShellSpin => {
                    let spin = if (self.world.time_ticks / 3) % 2 == 0 {
                        ["[=]"]
                    } else {
                        ["[#]"]
                    };
                    put_sprite(buf, area, sx, sy, &spin, Color::LightCyan, bg);
                }
            }
        }

        // 3. Render Player (3x2 Small, 3x4 Super)
        let blink = self.world.player.invuln_timer > 0 && (self.world.player.invuln_timer % 4 < 2);
        if !blink {
            let px = (area.left() as f32 + (self.world.player.x - cam_x) * TILE_W).round() as i32;
            let py = (area.top() as f32 + (self.world.player.y - cam_y) * TILE_H).round() as i32;
            let right = self.world.player.facing >= 0;
            let step = (self.world.player.anim_frame as usize) % 2 == 1;

            let p_color = if self.world.player.p_meter >= 0.99 {
                Color::LightYellow
            } else {
                Color::LightRed
            };

            match self.world.player.power {
                PlayerPower::Small => {
                    let sprite = match (right, self.world.player.on_ground, step) {
                        (true, false, _) => [" o>", "/\\ "],
                        (false, false, _) => ["<o ", " /\\"],
                        (true, true, true) => [" o>", "/ |"],
                        (true, true, false) => [" o>", "| \\"],
                        (false, true, true) => ["<o ", "| \\"],
                        (false, true, false) => ["<o ", "/ |"],
                    };
                    put_sprite(buf, area, px, py, &sprite, p_color, bg);
                }
                PlayerPower::Super => {
                    let sprite = match (right, self.world.player.on_ground, step) {
                        (true, false, _) => [" ☻>", "/|\\", " | ", "/ \\"],
                        (false, false, _) => ["<☻ ", "/|\\", " | ", "/ \\"],
                        (true, true, true) => [" ☻>", "/|>", " | ", "/ |"],
                        (true, true, false) => [" ☻>", "/|>", " | ", "| \\"],
                        (false, true, true) => ["<☻ ", "<|\\", " | ", "| \\"],
                        (false, true, false) => ["<☻ ", "<|\\", " | ", "/ |"],
                    };
                    put_sprite(buf, area, px, py, &sprite, p_color, bg);
                }
            }
        }

        // 4. Render Particles
        for p in &self.world.particles {
            let sx = (area.left() as f32 + (p.x - cam_x) * TILE_W).round() as i32;
            let sy = (area.top() as f32 + (p.y - cam_y) * TILE_H).round() as i32;
            put_char(buf, area, sx, sy, p.ch, accent_fg, bg);
        }

        // 5. Death Banner
        if self.world.player.dead {
            let msg = " TRY AGAIN! Press R / Start to restart, Q / Select to quit ";
            let bx = area.left() + area.width.saturating_sub(msg.len() as u16) / 2;
            let by = area.top() + area.height / 2;
            for (i, ch) in msg.chars().enumerate() {
                put_char(
                    buf,
                    area,
                    (bx + i as u16) as i32,
                    by as i32,
                    ch,
                    Color::Black,
                    Color::Yellow,
                );
            }
        }
    }
}

/// Renders a solid 3x2 tile block, filling every cell including spaces with `bg`.
fn put_block(
    buf: &mut Buffer,
    area: Rect,
    x: i32,
    y: i32,
    rows: [&str; 2],
    fg: Color,
    bg: Color,
) {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, ch) in row.chars().enumerate() {
            put_char(buf, area, x + dx as i32, y + dy as i32, ch, fg, bg);
        }
    }
}

/// Renders a transparent sprite (spaces do not overwrite the background).
fn put_sprite(
    buf: &mut Buffer,
    area: Rect,
    x: i32,
    y: i32,
    rows: &[&str],
    fg: Color,
    bg: Color,
) {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, ch) in row.chars().enumerate() {
            if ch != ' ' {
                put_char(buf, area, x + dx as i32, y + dy as i32, ch, fg, bg);
            }
        }
    }
}

fn put_char(buf: &mut Buffer, area: Rect, x: i32, y: i32, ch: char, fg: Color, bg: Color) {
    if x >= area.left() as i32
        && x < area.right() as i32
        && y >= area.top() as i32
        && y < area.bottom() as i32
    {
        buf[(x as u16, y as u16)]
            .set_char(ch)
            .set_fg(fg)
            .set_bg(bg);
    }
}