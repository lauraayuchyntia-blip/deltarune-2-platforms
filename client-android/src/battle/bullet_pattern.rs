use macroquad::prelude::*;

// ── Bullet types ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum BulletKind {
    Straight,         // constant velocity
    Aimed,            // fired toward player position at spawn
    Bouncing { bounces_left: u8 },
    Homing { strength: f32 }, // slight tracking
    SinWave { amplitude: f32, frequency: f32, phase: f32 },
    Explosion,        // stationary damage zone
    PullField { force: f32, direction: Vec2 }, // soul displacement
}

#[derive(Debug, Clone)]
pub struct Bullet {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub damage: f32,
    pub color: Color,
    pub kind: BulletKind,
    pub alive: bool,
    pub lifetime: f32,   // seconds remaining; < 0 = infinite
    pub age: f32,
}

impl Bullet {
    pub fn new(pos: Vec2, vel: Vec2, radius: f32, damage: f32, color: Color, kind: BulletKind) -> Self {
        Self {
            pos, vel, radius, damage, color, kind,
            alive: true,
            lifetime: -1.0,
            age: 0.0,
        }
    }

    pub fn with_lifetime(mut self, secs: f32) -> Self {
        self.lifetime = secs;
        self
    }

    pub fn update(&mut self, dt: f32, box_rect: Rect, player_pos: Vec2) {
        if !self.alive { return; }
        self.age += dt;

        if self.lifetime > 0.0 && self.age > self.lifetime {
            self.alive = false;
            return;
        }

        match &mut self.kind {
            BulletKind::Straight => {
                self.pos += self.vel * dt;
            }
            BulletKind::Aimed => {
                self.pos += self.vel * dt;
            }
            BulletKind::Bouncing { bounces_left } => {
                self.pos += self.vel * dt;
                let mut hit = false;
                if self.pos.x - self.radius < box_rect.x { self.vel.x = self.vel.x.abs(); hit = true; }
                if self.pos.x + self.radius > box_rect.x + box_rect.w { self.vel.x = -self.vel.x.abs(); hit = true; }
                if self.pos.y - self.radius < box_rect.y { self.vel.y = self.vel.y.abs(); hit = true; }
                if self.pos.y + self.radius > box_rect.y + box_rect.h { self.vel.y = -self.vel.y.abs(); hit = true; }
                if hit {
                    if *bounces_left == 0 { self.alive = false; }
                    else { *bounces_left -= 1; }
                }
            }
            BulletKind::Homing { strength } => {
                let to_player = player_pos - self.pos;
                let len = to_player.length();
                if len > 1.0 {
                    let dir = to_player / len;
                    self.vel += dir * (*strength) * dt * 60.0;
                    // cap speed
                    let speed = self.vel.length();
                    let max_speed = 250.0;
                    if speed > max_speed {
                        self.vel = self.vel / speed * max_speed;
                    }
                }
                self.pos += self.vel * dt;
            }
            BulletKind::SinWave { amplitude, frequency, phase } => {
                *phase += dt * *frequency;
                let perp = vec2(-self.vel.y, self.vel.x);
                let speed = self.vel.length();
                if speed > 0.0 {
                    let norm_vel = self.vel / speed;
                    let norm_perp = perp / speed;
                    self.pos += norm_vel * speed * dt + norm_perp * phase.sin() * *amplitude * dt;
                }
            }
            BulletKind::Explosion => {
                // Stationary; just age out
            }
            BulletKind::PullField { force, direction } => {
                // Movement of the field itself (stationary)
                let _ = (force, direction);
            }
        }

        // Kill if outside box (with margin)
        let margin = self.radius + 20.0;
        if self.pos.x < box_rect.x - margin
            || self.pos.x > box_rect.x + box_rect.w + margin
            || self.pos.y < box_rect.y - margin
            || self.pos.y > box_rect.y + box_rect.h + margin
        {
            if !matches!(self.kind, BulletKind::Bouncing { .. } | BulletKind::Explosion | BulletKind::PullField { .. }) {
                self.alive = false;
            }
        }
    }

    pub fn draw(&self) {
        if !self.alive { return; }
        match &self.kind {
            BulletKind::Explosion => {
                let alpha = (1.0 - self.age / self.lifetime.max(0.1)).clamp(0.0, 1.0);
                draw_circle(
                    self.pos.x,
                    self.pos.y,
                    self.radius,
                    Color::new(self.color.r, self.color.g, self.color.b, alpha * 0.4),
                );
                draw_circle_lines(self.pos.x, self.pos.y, self.radius, 2.0,
                    Color::new(self.color.r, self.color.g, self.color.b, alpha));
            }
            BulletKind::PullField { .. } => {
                draw_rectangle(
                    self.pos.x - self.radius,
                    self.pos.y - self.radius,
                    self.radius * 2.0,
                    self.radius * 2.0,
                    Color::new(1.0, 1.0, 1.0, 0.07),
                );
            }
            _ => {
                // White border for visibility
                draw_circle(self.pos.x, self.pos.y, self.radius + 1.5, Color::new(1.0, 1.0, 1.0, 0.3));
                draw_circle(self.pos.x, self.pos.y, self.radius, self.color);
            }
        }
    }

    /// Returns pull vector if this is a PullField bullet.
    pub fn pull_on(&self, pos: Vec2) -> Vec2 {
        if let BulletKind::PullField { force, direction } = &self.kind {
            if (pos - self.pos).length() < self.radius {
                return *direction * *force;
            }
        }
        Vec2::ZERO
    }
}

// ── Spawn functions ──────────────────────────────────────────────────────────

fn rand_f32(min: f32, max: f32) -> f32 {
    min + macroquad::rand::gen_range(0.0f32, 1.0) * (max - min)
}

fn angle_vel(angle_rad: f32, speed: f32) -> Vec2 {
    vec2(angle_rad.cos() * speed, angle_rad.sin() * speed)
}

pub fn spawn_radial_burst(
    center: Vec2,
    count: usize,
    speed: f32,
    radius: f32,
    damage: f32,
    color: Color,
    offset_angle: f32,
) -> Vec<Bullet> {
    (0..count)
        .map(|i| {
            let angle = offset_angle + (i as f32 / count as f32) * std::f32::consts::TAU;
            Bullet::new(center, angle_vel(angle, speed), radius, damage, color, BulletKind::Straight)
        })
        .collect()
}

pub fn spawn_aimed_spread(
    origin: Vec2,
    target: Vec2,
    count: usize,
    spread_rad: f32,
    speed: f32,
    radius: f32,
    damage: f32,
    color: Color,
) -> Vec<Bullet> {
    let base_angle = (target - origin).y.atan2((target - origin).x);
    (0..count)
        .map(|i| {
            let t = if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
            let angle = base_angle + (t - 0.5) * spread_rad;
            Bullet::new(origin, angle_vel(angle, speed), radius, damage, color, BulletKind::Aimed)
        })
        .collect()
}

pub fn spawn_falling_rain(
    box_rect: Rect,
    count: usize,
    speed: f32,
    radius: f32,
    damage: f32,
    color: Color,
) -> Vec<Bullet> {
    (0..count)
        .map(|_| {
            let x = rand_f32(box_rect.x, box_rect.x + box_rect.w);
            let pos = vec2(x, box_rect.y - radius - 4.0);
            Bullet::new(pos, vec2(0.0, speed), radius, damage, color, BulletKind::Straight)
        })
        .collect()
}

pub fn spawn_rising_wave(
    box_rect: Rect,
    count: usize,
    speed: f32,
    radius: f32,
    damage: f32,
    color: Color,
) -> Vec<Bullet> {
    (0..count)
        .map(|_| {
            let x = rand_f32(box_rect.x, box_rect.x + box_rect.w);
            let pos = vec2(x, box_rect.y + box_rect.h + radius + 4.0);
            Bullet::new(pos, vec2(0.0, -speed), radius, damage, color, BulletKind::Straight)
        })
        .collect()
}

pub fn spawn_horizontal_wave(
    box_rect: Rect,
    count: usize,
    speed: f32,
    radius: f32,
    damage: f32,
    color: Color,
    from_right: bool,
) -> Vec<Bullet> {
    let step = box_rect.h / (count as f32 + 1.0);
    (0..count)
        .map(|i| {
            let y = box_rect.y + step * (i as f32 + 1.0);
            let (x, vx) = if from_right {
                (box_rect.x + box_rect.w + radius, -speed)
            } else {
                (box_rect.x - radius, speed)
            };
            Bullet::new(vec2(x, y), vec2(vx, 0.0), radius, damage, color, BulletKind::Straight)
        })
        .collect()
}

pub fn spawn_bouncing(
    pos: Vec2,
    angle_rad: f32,
    speed: f32,
    bounces: u8,
    radius: f32,
    damage: f32,
    color: Color,
) -> Bullet {
    Bullet::new(
        pos,
        angle_vel(angle_rad, speed),
        radius,
        damage,
        color,
        BulletKind::Bouncing { bounces_left: bounces },
    )
}

pub fn spawn_pull_field(center: Vec2, radius: f32, force: f32, direction: Vec2) -> Bullet {
    Bullet::new(
        center,
        Vec2::ZERO,
        radius,
        0.0,
        Color::new(1.0, 1.0, 1.0, 0.1),
        BulletKind::PullField { force, direction },
    )
    .with_lifetime(2.0)
}

// ── Collision ────────────────────────────────────────────────────────────────

pub fn check_soul_hit(bullets: &[Bullet], soul_pos: Vec2, soul_radius: f32) -> Option<f32> {
    for b in bullets {
        if !b.alive { continue; }
        if matches!(b.kind, BulletKind::PullField { .. }) { continue; }
        let dist = (b.pos - soul_pos).length();
        if dist < b.radius + soul_radius {
            return Some(b.damage);
        }
    }
    None
}

pub fn total_pull(bullets: &[Bullet], soul_pos: Vec2) -> Vec2 {
    bullets.iter().map(|b| b.pull_on(soul_pos)).fold(Vec2::ZERO, |a, v| a + v)
}
