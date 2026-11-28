use macroquad::prelude::*;

// ── Virtual touch controls ────────────────────────────────────────────────────
// Layout (landscape):
//  Left side : D-Pad / analogue stick
//  Right side: Z (confirm), X (cancel), C (menu), Defend

#[derive(Debug, Clone, Default)]
pub struct TouchControls {
    // Analogue movement from stick/dpad
    pub move_x: f32, // -1.0 … 1.0
    pub move_y: f32, // -1.0 … 1.0

    // Digital buttons (true = pressed this frame)
    pub confirm_pressed: bool,
    pub cancel_pressed: bool,
    pub menu_pressed: bool,
    pub defend_pressed: bool,

    // Held state
    pub confirm_held: bool,
    pub cancel_held: bool,

    // Internal
    stick_origin: Vec2,
    stick_active_id: Option<u64>,
    btn_z_id: Option<u64>,
    btn_x_id: Option<u64>,
    btn_c_id: Option<u64>,
    btn_d_id: Option<u64>,

    // Previous held state
    prev_confirm: bool,
    prev_cancel: bool,
}

impl TouchControls {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self) {
        // Reset edge-trigger flags
        self.confirm_pressed = false;
        self.cancel_pressed = false;
        self.menu_pressed = false;
        self.defend_pressed = false;
        let prev_confirm = self.confirm_held;
        let prev_cancel = self.cancel_held;

        let sw = screen_width();
        let sh = screen_height();

        // Layout constants
        let stick_center = vec2(sw * 0.14, sh * 0.68);
        let stick_radius = sh * 0.18;

        let btn_z_pos = vec2(sw * 0.82, sh * 0.72);
        let btn_x_pos = vec2(sw * 0.73, sh * 0.60);
        let btn_c_pos = vec2(sw * 0.91, sh * 0.60);
        let btn_d_pos = vec2(sw * 0.82, sh * 0.48);
        let btn_radius = sh * 0.07;

        // Reset stick if no active touch
        let mut stick_touched = false;
        let mut btn_z = false;
        let mut btn_x = false;
        let mut btn_c = false;
        let mut btn_d = false;

        for touch in touches() {
            let pos = touch.position;

            // Assign stick touch
            if self.stick_active_id == Some(touch.id)
                || (self.stick_active_id.is_none()
                    && (pos - stick_center).length() < stick_radius * 1.3)
            {
                self.stick_active_id = Some(touch.id);
                stick_touched = true;
                let delta = pos - stick_center;
                let len = delta.length().min(stick_radius);
                let norm = if len > 0.0 { delta / delta.length() } else { Vec2::ZERO };
                self.move_x = norm.x * (len / stick_radius);
                self.move_y = norm.y * (len / stick_radius);
            }

            if (pos - btn_z_pos).length() < btn_radius * 1.2 {
                btn_z = true;
                self.btn_z_id = Some(touch.id);
            }
            if (pos - btn_x_pos).length() < btn_radius * 1.2 {
                btn_x = true;
                self.btn_x_id = Some(touch.id);
            }
            if (pos - btn_c_pos).length() < btn_radius * 1.2 {
                btn_c = true;
                self.btn_c_id = Some(touch.id);
            }
            if (pos - btn_d_pos).length() < btn_radius * 1.2 {
                btn_d = true;
                self.btn_d_id = Some(touch.id);
            }
        }

        // Check for released touches
        let active_ids: Vec<u64> = touches().iter().map(|t| t.id).collect();
        if let Some(id) = self.stick_active_id {
            if !active_ids.contains(&id) {
                self.stick_active_id = None;
                stick_touched = false;
            }
        }

        if !stick_touched {
            // Snap to zero with gentle deadzone
            self.move_x = 0.0;
            self.move_y = 0.0;
        }

        self.confirm_held = btn_z;
        self.cancel_held = btn_x;

        self.confirm_pressed = !prev_confirm && btn_z;
        self.cancel_pressed = !prev_cancel && btn_x;
        self.menu_pressed = !self.prev_confirm && btn_c; // treated as rising edge
        self.defend_pressed = btn_d;

        // Keyboard fallback (desktop testing)
        let kl = is_key_down(KeyCode::Left);
        let kr = is_key_down(KeyCode::Right);
        let ku = is_key_down(KeyCode::Up);
        let kd = is_key_down(KeyCode::Down);
        if kl || kr || ku || kd {
            self.move_x = if kl { -1.0 } else if kr { 1.0 } else { 0.0 };
            self.move_y = if ku { -1.0 } else if kd { 1.0 } else { 0.0 };
        }
        if is_key_pressed(KeyCode::Z) || is_key_pressed(KeyCode::Enter) {
            self.confirm_pressed = true;
            self.confirm_held = true;
        }
        if is_key_pressed(KeyCode::X) || is_key_pressed(KeyCode::Escape) {
            self.cancel_pressed = true;
            self.cancel_held = true;
        }
        if is_key_pressed(KeyCode::C) {
            self.menu_pressed = true;
        }

        self.prev_confirm = self.confirm_held;
        self.prev_cancel = self.cancel_held;
    }

    pub fn movement_vec(&self) -> Vec2 {
        vec2(self.move_x, self.move_y)
    }

    // ── Render overlay ────────────────────────────────────────────────────

    pub fn draw(&self) {
        let sw = screen_width();
        let sh = screen_height();

        let stick_center = vec2(sw * 0.14, sh * 0.68);
        let stick_radius = sh * 0.18;

        let btn_z_pos = vec2(sw * 0.82, sh * 0.72);
        let btn_x_pos = vec2(sw * 0.73, sh * 0.60);
        let btn_c_pos = vec2(sw * 0.91, sh * 0.60);
        let btn_d_pos = vec2(sw * 0.82, sh * 0.48);
        let btn_radius = sh * 0.07;

        // Stick base ring
        draw_circle_lines(
            stick_center.x,
            stick_center.y,
            stick_radius,
            2.0,
            Color::new(1.0, 1.0, 1.0, 0.25),
        );

        // Stick knob
        let knob = stick_center + vec2(self.move_x, self.move_y) * stick_radius;
        draw_circle(
            knob.x,
            knob.y,
            stick_radius * 0.32,
            Color::new(1.0, 1.0, 1.0, 0.45),
        );

        // Direction arrows on dpad ring
        for (dx, dy, label) in [(-1.0f32, 0.0, "◀"), (1.0, 0.0, "▶"), (0.0, -1.0, "▲"), (0.0, 1.0, "▼")] {
            let p = stick_center + vec2(dx, dy) * (stick_radius * 0.72);
            draw_text(label, p.x - 8.0, p.y + 8.0, 20.0, Color::new(1.0, 1.0, 1.0, 0.35));
        }

        // Action buttons
        Self::draw_button(btn_z_pos, btn_radius, "Z", Color::new(0.9, 0.3, 0.3, 0.75), self.confirm_held);
        Self::draw_button(btn_x_pos, btn_radius, "X", Color::new(0.3, 0.3, 0.9, 0.75), self.cancel_held);
        Self::draw_button(btn_c_pos, btn_radius, "C", Color::new(0.3, 0.7, 0.3, 0.75), self.menu_pressed);
        Self::draw_button(btn_d_pos, btn_radius, "DEF", Color::new(0.6, 0.6, 0.2, 0.75), self.defend_pressed);
    }

    fn draw_button(pos: Vec2, radius: f32, label: &str, color: Color, pressed: bool) {
        let scale = if pressed { 0.88 } else { 1.0 };
        let r = radius * scale;
        draw_circle(pos.x, pos.y, r, Color::new(color.r, color.g, color.b, 0.5));
        draw_circle_lines(pos.x, pos.y, r, 2.0, color);
        let text_x = pos.x - label.len() as f32 * 7.0 * 0.5;
        draw_text(label, text_x, pos.y + 7.0, 20.0, WHITE);
    }
}
