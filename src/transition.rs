use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WipeStyle {
    LeftToRight,
    CenterIris,
}

#[derive(Clone, Debug)]
pub struct LevelTransition {
    pub active: bool,
    pub progress: f32, // 0.0..=1.0
    pub duration_ticks: u16,
    pub elapsed_ticks: u16,
    pub swapped: bool,
    pub style: WipeStyle,
    pub next_title: String,
}

impl LevelTransition {
    pub fn new(duration_ticks: u16, style: WipeStyle) -> Self {
        Self {
            active: false,
            progress: 0.0,
            duration_ticks: duration_ticks.max(10),
            elapsed_ticks: 0,
            swapped: false,
            style,
            next_title: String::new(),
        }
    }

    pub fn start(&mut self, next_title: impl Into<String>) {
        self.active = true;
        self.progress = 0.0;
        self.elapsed_ticks = 0;
        self.swapped = false;
        self.next_title = next_title.into();
    }

    /// Returns `true` on the single tick when the screen is fully closed and the level should swap.
    pub fn tick(&mut self) -> bool {
        if !self.active {
            return false;
        }

        self.elapsed_ticks += 1;
        self.progress = (self.elapsed_ticks as f32 / self.duration_ticks as f32).min(1.0);

        let mut should_swap = false;
        if !self.swapped && self.progress >= 0.5 {
            self.swapped = true;
            should_swap = true;
        }

        if self.elapsed_ticks >= self.duration_ticks {
            self.active = false;
            self.progress = 0.0;
            self.elapsed_ticks = 0;
        }

        should_swap
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        if !self.active || area.width == 0 || area.height == 0 {
            return;
        }

        // Map 0.0..0.5 -> closing (0.0..1.0), 0.5..1.0 -> opening (1.0..0.0)
        let coverage = if self.progress < 0.5 {
            self.progress * 2.0
        } else {
            (1.0 - self.progress) * 2.0
        };

        let w = area.width as f32;
        let h = area.height as f32;
        let cx = w * 0.5;
        let cy = h * 0.5;
        let max_radius = (cx * cx + cy * cy).sqrt().max(1.0);

        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                let fx = (x - area.left()) as f32;
                let fy = (y - area.top()) as f32;

                // Signed distance from wipe threshold (positive = inside masked region)
                let delta = match self.style {
                    WipeStyle::LeftToRight => {
                        let front_x = coverage * (w + 8.0);
                        front_x - fx
                    }
                    WipeStyle::CenterIris => {
                        let dx = (fx - cx) * 0.5; // Compensate for tall terminal cells
                        let dy = fy - cy;
                        let dist = (dx * dx + dy * dy).sqrt();
                        let open_radius = (1.0 - coverage) * max_radius * 0.65;
                        open_radius - dist // Positive = outside radius (covered)
                    }
                };

                let mask_val = match self.style {
                    WipeStyle::LeftToRight => (delta / 6.0).clamp(0.0, 1.0),
                    WipeStyle::CenterIris => (delta / 4.0).clamp(0.0, 1.0),
                };

                if mask_val <= 0.0 {
                    continue;
                }

                let (ch, fg) = if mask_val >= 0.85 {
                    ('█', Color::Rgb(10, 12, 18))
                } else if mask_val >= 0.55 {
                    ('▓', Color::Rgb(71, 85, 105))
                } else if mask_val >= 0.25 {
                    ('▒', Color::Rgb(148, 163, 184))
                } else {
                    ('░', Color::Rgb(226, 232, 240))
                };

                buf[(x, y)]
                    .set_char(ch)
                    .set_style(Style::default().fg(fg).bg(Color::Rgb(10, 12, 18)));
            }
        }

        // Centered stage banner while screen is mostly closed
        if coverage > 0.75 && !self.next_title.is_empty() {
            let label = format!(" {} ", self.next_title);
            let lx = area.left() + area.width.saturating_sub(label.len() as u16) / 2;
            let ly = area.top() + area.height / 2;
            for (i, ch) in label.chars().enumerate() {
                let px = lx + i as u16;
                if px < area.right() && ly < area.bottom() {
                    buf[(px, ly)]
                        .set_char(ch)
                        .set_style(Style::default().fg(Color::Black).bg(Color::Yellow));
                }
            }
        }
    }
}