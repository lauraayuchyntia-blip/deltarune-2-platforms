use macroquad::prelude::*;

// ── Typewriter narrative box ──────────────────────────────────────────────────

pub struct NarrativeBox {
    full_text: String,
    visible_chars: f32,
    chars_per_sec: f32,
    pub finished: bool,
    bip_timer: f32,
    bip_interval: f32,
}

impl NarrativeBox {
    pub fn new(text: &str, speed: f32) -> Self {
        Self {
            full_text: text.to_string(),
            visible_chars: 0.0,
            chars_per_sec: speed,
            finished: false,
            bip_timer: 0.0,
            bip_interval: 1.0 / speed,
        }
    }

    pub fn update(&mut self, dt: f32) {
        if self.finished { return; }
        let prev = self.visible_chars as usize;
        self.visible_chars = (self.visible_chars + self.chars_per_sec * dt)
            .min(self.full_text.len() as f32);
        let now = self.visible_chars as usize;
        if now > prev {
            self.bip_timer = 0.0; // signal bip
        }
        if self.visible_chars >= self.full_text.len() as f32 {
            self.finished = true;
        }
    }

    /// Returns true if a bip sound should play this frame.
    pub fn should_bip(&mut self, dt: f32) -> bool {
        if self.finished { return false; }
        self.bip_timer += dt;
        if self.bip_timer >= self.bip_interval {
            self.bip_timer = 0.0;
            return true;
        }
        false
    }

    /// Skip to end instantly.
    pub fn finish(&mut self) {
        self.visible_chars = self.full_text.len() as f32;
        self.finished = true;
    }

    pub fn visible_text(&self) -> &str {
        let n = self.visible_chars as usize;
        let n = n.min(self.full_text.len());
        // Safe utf-8 slice
        let mut end = n;
        while end > 0 && !self.full_text.is_char_boundary(end) {
            end -= 1;
        }
        &self.full_text[..end]
    }

    /// Draw the narrative box at the bottom of the screen.
    pub fn draw(&self, sw: f32, sh: f32) {
        let box_h = sh * 0.18;
        let box_y = sh - box_h - 4.0;
        let box_x = sw * 0.08;
        let box_w = sw * 0.84;

        draw_rectangle(box_x, box_y, box_w, box_h, Color::new(0.05, 0.05, 0.08, 0.95));
        draw_rectangle_lines(box_x, box_y, box_w, box_h, 2.0, WHITE);

        // Word-wrap and render
        let text = self.visible_text();
        let font_size = 20.0;
        let max_chars_per_line = (box_w / (font_size * 0.55)) as usize;

        let mut y_offset = box_y + 24.0;
        let mut line = String::new();
        for word in text.split_whitespace() {
            if line.len() + word.len() + 1 > max_chars_per_line {
                draw_text(&line, box_x + 14.0, y_offset, font_size, WHITE);
                y_offset += font_size + 4.0;
                line = word.to_string();
            } else {
                if !line.is_empty() { line.push(' '); }
                line.push_str(word);
            }
        }
        if !line.is_empty() {
            draw_text(&line, box_x + 14.0, y_offset, font_size, WHITE);
        }

        // Blinking arrow when done
        if self.finished {
            let blink = (get_time() * 2.0).sin() > 0.0;
            if blink {
                draw_text("▼", box_x + box_w - 24.0, box_y + box_h - 8.0, 18.0, WHITE);
            }
        }
    }
}

// ── Speech bubble (enemy dialog) ─────────────────────────────────────────────

pub struct SpeechBubble {
    pub text: String,
    pub origin: Vec2,  // tail anchor point
    pub color: Color,
    pub visible: bool,
    pub timer: f32,
    pub duration: f32,
}

impl SpeechBubble {
    pub fn new(text: &str, origin: Vec2, duration: f32) -> Self {
        Self {
            text: text.to_string(),
            origin,
            color: Color::new(0.95, 0.95, 0.9, 1.0),
            visible: true,
            timer: 0.0,
            duration,
        }
    }

    pub fn update(&mut self, dt: f32) {
        if !self.visible { return; }
        self.timer += dt;
        if self.timer >= self.duration {
            self.visible = false;
        }
    }

    pub fn draw(&self) {
        if !self.visible { return; }

        let font_size = 18.0;
        let pad = 10.0;
        let tw = self.text.len() as f32 * font_size * 0.55;
        let th = font_size + 2.0;
        let bw = tw + pad * 2.0;
        let bh = th + pad * 2.0;

        // Position bubble above anchor
        let bx = self.origin.x - bw * 0.5;
        let by = self.origin.y - bh - 20.0;

        // Fade out last 25%
        let fade = if self.duration > 0.0 {
            let t = self.timer / self.duration;
            if t > 0.75 { 1.0 - (t - 0.75) / 0.25 } else { 1.0 }
        } else { 1.0 };

        let bg = Color::new(0.95, 0.95, 0.9, 0.95 * fade);
        let border = Color::new(0.1, 0.1, 0.1, fade);
        let text_col = Color::new(0.0, 0.0, 0.0, fade);

        // Background
        draw_rectangle(bx, by, bw, bh, bg);
        draw_rectangle_lines(bx, by, bw, bh, 1.5, border);

        // Tail triangle
        let tx = self.origin.x;
        let ty = self.origin.y;
        draw_triangle(
            vec2(tx - 6.0, by + bh),
            vec2(tx + 6.0, by + bh),
            vec2(tx, ty),
            bg,
        );

        draw_text(&self.text, bx + pad, by + pad + font_size, font_size, text_col);
    }
}

// ── Command menu ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum MenuCommand {
    Fight,
    Act,
    Magic,
    Item,
    Spare,
    Defend,
}

impl MenuCommand {
    pub fn label(&self) -> &str {
        match self {
            MenuCommand::Fight  => "⚔ FIGHT",
            MenuCommand::Act    => "✦ ACT",
            MenuCommand::Magic  => "✶ MAGIC",
            MenuCommand::Item   => "◈ ITEM",
            MenuCommand::Spare  => "♡ SPARE",
            MenuCommand::Defend => "🛡 DEFEND",
        }
    }

    pub fn color(&self) -> Color {
        match self {
            MenuCommand::Fight  => Color::new(0.95, 0.35, 0.35, 1.0),
            MenuCommand::Act    => Color::new(0.35, 0.75, 0.95, 1.0),
            MenuCommand::Magic  => Color::new(0.75, 0.35, 0.95, 1.0),
            MenuCommand::Item   => Color::new(0.35, 0.90, 0.55, 1.0),
            MenuCommand::Spare  => Color::new(0.95, 0.80, 0.30, 1.0),
            MenuCommand::Defend => Color::new(0.60, 0.60, 0.65, 1.0),
        }
    }
}

pub struct CommandMenu {
    pub commands: Vec<MenuCommand>,
    pub selected: usize,
    pub visible: bool,
}

impl CommandMenu {
    pub fn new() -> Self {
        Self {
            commands: vec![
                MenuCommand::Fight,
                MenuCommand::Act,
                MenuCommand::Magic,
                MenuCommand::Item,
                MenuCommand::Spare,
                MenuCommand::Defend,
            ],
            selected: 0,
            visible: true,
        }
    }

    pub fn selected_command(&self) -> &MenuCommand {
        &self.commands[self.selected]
    }

    pub fn navigate(&mut self, dx: i32, dy: i32) {
        let n = self.commands.len();
        // 2-column layout: col 0 = even, col 1 = odd
        let col = self.selected % 2;
        let row = self.selected / 2;
        let rows = (n + 1) / 2;

        let new_col = ((col as i32 + dx).rem_euclid(2)) as usize;
        let new_row = ((row as i32 + dy).rem_euclid(rows as i32)) as usize;
        let idx = new_row * 2 + new_col;
        if idx < n {
            self.selected = idx;
        }
    }

    pub fn draw(&self, sw: f32, sh: f32) {
        if !self.visible { return; }

        let box_h = sh * 0.18;
        let box_y = sh - box_h - 4.0;
        let box_x = sw * 0.08;
        let box_w = sw * 0.84;

        draw_rectangle(box_x, box_y, box_w, box_h, Color::new(0.05, 0.05, 0.08, 0.95));
        draw_rectangle_lines(box_x, box_y, box_w, box_h, 2.0, WHITE);

        let n = self.commands.len();
        let cols = 2usize;
        let rows = (n + 1) / 2;
        let cell_w = box_w / cols as f32;
        let cell_h = box_h / rows as f32;

        for (i, cmd) in self.commands.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let cx = box_x + col as f32 * cell_w;
            let cy = box_y + row as f32 * cell_h;

            if i == self.selected {
                draw_rectangle(cx + 4.0, cy + 4.0, cell_w - 8.0, cell_h - 8.0,
                    Color::new(0.2, 0.2, 0.3, 1.0));
                // Animated selection border
                let t = get_time() as f32;
                let alpha = 0.6 + 0.4 * (t * 3.0).sin();
                draw_rectangle_lines(cx + 4.0, cy + 4.0, cell_w - 8.0, cell_h - 8.0, 2.5,
                    Color::new(1.0, 1.0, 1.0, alpha));
            }

            let lbl = cmd.label();
            let font_size = 20.0;
            let tx = cx + 16.0;
            let ty = cy + cell_h * 0.5 + font_size * 0.35;
            draw_text(lbl, tx, ty, font_size, cmd.color());
        }
    }

    /// Check if a touch landed on a command button. Returns Some(index) if hit.
    pub fn touch_hit(&self, pos: Vec2, sw: f32, sh: f32) -> Option<usize> {
        let box_h = sh * 0.18;
        let box_y = sh - box_h - 4.0;
        let box_x = sw * 0.08;
        let box_w = sw * 0.84;
        let cols = 2usize;
        let rows = (self.commands.len() + 1) / 2;
        let cell_w = box_w / cols as f32;
        let cell_h = box_h / rows as f32;

        for (i, _) in self.commands.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let cx = box_x + col as f32 * cell_w;
            let cy = box_y + row as f32 * cell_h;
            if pos.x >= cx && pos.x <= cx + cell_w && pos.y >= cy && pos.y <= cy + cell_h {
                return Some(i);
            }
        }
        None
    }
}

// ── FIGHT timing bar ─────────────────────────────────────────────────────────

pub struct FightTimingBar {
    pub progress: f32,   // 0.0 → 1.0 oscillating
    speed: f32,
    direction: f32,
    pub active: bool,
    pub result: Option<f32>, // multiplier 0.0–2.0 on confirm
}

impl FightTimingBar {
    pub fn new(speed: f32) -> Self {
        Self {
            progress: 0.0,
            speed,
            direction: 1.0,
            active: false,
            result: None,
        }
    }

    pub fn start(&mut self) {
        self.progress = 0.0;
        self.direction = 1.0;
        self.active = true;
        self.result = None;
    }

    pub fn update(&mut self, dt: f32) {
        if !self.active { return; }
        self.progress += self.speed * self.direction * dt;
        if self.progress >= 1.0 { self.progress = 1.0; self.direction = -1.0; }
        if self.progress <= 0.0 { self.progress = 0.0; self.direction = 1.0; }
    }

    /// Call when player presses Z/confirm during fight phase.
    pub fn confirm(&mut self) -> f32 {
        self.active = false;
        // Sweet spot 0.42–0.58 → 2x, outer → scale linearly
        let p = self.progress;
        let mult = if p >= 0.42 && p <= 0.58 {
            2.0
        } else {
            let dist = (p - 0.5).abs();
            (1.0 - dist * 2.0).max(0.1) * 1.8 + 0.1
        };
        self.result = Some(mult);
        mult
    }

    pub fn draw(&self, sw: f32, sh: f32) {
        if !self.active { return; }
        let bar_w = sw * 0.5;
        let bar_h = 28.0;
        let bar_x = sw * 0.25;
        let bar_y = sh * 0.42;

        // Background
        draw_rectangle(bar_x, bar_y, bar_w, bar_h, Color::new(0.1, 0.1, 0.12, 1.0));

        // Sweet spot highlight
        let sweet_x = bar_x + bar_w * 0.42;
        let sweet_w = bar_w * 0.16;
        draw_rectangle(sweet_x, bar_y, sweet_w, bar_h, Color::new(1.0, 0.9, 0.2, 0.35));

        // Cursor
        let cursor_x = bar_x + bar_w * self.progress - 4.0;
        draw_rectangle(cursor_x, bar_y - 4.0, 8.0, bar_h + 8.0, Color::new(1.0, 0.3, 0.3, 1.0));

        draw_rectangle_lines(bar_x, bar_y, bar_w, bar_h, 2.0, WHITE);
        draw_text("FIGHT!", bar_x - 60.0, bar_y + 20.0, 22.0, Color::new(1.0, 0.4, 0.4, 1.0));
    }
}
