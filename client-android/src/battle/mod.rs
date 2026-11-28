pub mod bullet_pattern;
pub mod controls;
pub mod dialog;
pub mod save;

use bullet_pattern::*;
use controls::TouchControls;
use dialog::{CommandMenu, FightTimingBar, MenuCommand, NarrativeBox, SpeechBubble};
use macroquad::prelude::*;
use save::SaveData;

// ── Boss data loaded from JSON ────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct BossInfo {
    pub id: String,
    pub name: String,
    pub title: String,
    pub chapter: u32,
    pub max_hp: i32,
    pub atk: i32,
    pub def: i32,
    pub is_spare_able: bool,
    pub spare_threshold_hp: i32,
    pub check_text: String,
    pub battle_dialogs: Vec<String>,
    pub low_hp_dialogs: Vec<String>,
}

impl BossInfo {
    /// Minimal in-code fallback if JSON not loaded yet.
    pub fn jevil_fallback() -> Self {
        Self {
            id: "jevil".to_string(),
            name: "Jevil".to_string(),
            title: "THE DEVILSKNIFE".to_string(),
            chapter: 1,
            max_hp: 2075,
            atk: 11,
            def: 2,
            is_spare_able: true,
            spare_threshold_hp: 500,
            check_text: "* Jevil - ATK 11 DEF 2 - Chaos incarnate.".to_string(),
            battle_dialogs: vec![
                "* I can do ANYTHING!".to_string(),
                "* Everything is a toy, everyone a plaything!".to_string(),
                "* CHAOS CHAOS!".to_string(),
            ],
            low_hp_dialogs: vec![
                "* Hee hee... it seems even I... have limits...".to_string(),
            ],
        }
    }
}

// ── Party member (battle instance) ────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct PartyMember {
    pub id: String,
    pub name: String,
    pub current_hp: i32,
    pub max_hp: i32,
    pub atk: i32,
    pub def: i32,
}

impl PartyMember {
    pub fn hp_ratio(&self) -> f32 {
        self.current_hp as f32 / self.max_hp as f32
    }
}

// ── SOUL ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum SoulColor {
    Red,
    Yellow,
}

pub struct Soul {
    pub pos: Vec2,
    pub radius: f32,
    pub color: SoulColor,
    pub invincibility_timer: f32,
    // Yellow soul: horizontal only, can shoot
    pub shoot_cooldown: f32,
}

impl Soul {
    pub fn new(start: Vec2) -> Self {
        Self {
            pos: start,
            radius: 7.0,
            color: SoulColor::Red,
            invincibility_timer: 0.0,
            shoot_cooldown: 0.0,
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        controls: &TouchControls,
        box_rect: Rect,
        speed: f32,
    ) {
        let mv = controls.movement_vec();
        let move_speed = speed * dt;

        match self.color {
            SoulColor::Red => {
                self.pos.x += mv.x * move_speed;
                self.pos.y += mv.y * move_speed;
            }
            SoulColor::Yellow => {
                // Only left/right
                self.pos.x += mv.x * move_speed;
            }
        }

        // Clamp inside battle box
        self.pos.x = self.pos.x.clamp(
            box_rect.x + self.radius,
            box_rect.x + box_rect.w - self.radius,
        );
        self.pos.y = self.pos.y.clamp(
            box_rect.y + self.radius,
            box_rect.y + box_rect.h - self.radius,
        );

        if self.invincibility_timer > 0.0 {
            self.invincibility_timer -= dt;
        }
        if self.shoot_cooldown > 0.0 {
            self.shoot_cooldown -= dt;
        }
    }

    pub fn draw(&self) {
        let visible = self.invincibility_timer <= 0.0
            || (get_time() * 10.0).sin() > 0.0;
        if !visible { return; }

        let col = match self.color {
            SoulColor::Red    => Color::new(0.95, 0.15, 0.15, 1.0),
            SoulColor::Yellow => Color::new(0.95, 0.95, 0.15, 1.0),
        };
        draw_circle(self.pos.x, self.pos.y, self.radius + 1.0, Color::new(1.0, 1.0, 1.0, 0.4));
        draw_circle(self.pos.x, self.pos.y, self.radius, col);
    }
}

// ── Yellow SOUL player bullets ────────────────────────────────────────────────

pub struct PlayerBullet {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub damage: f32,
    pub alive: bool,
}

impl PlayerBullet {
    pub fn new(pos: Vec2) -> Self {
        Self {
            pos,
            vel: vec2(0.0, -400.0),
            radius: 5.0,
            damage: 5.0,
            alive: true,
        }
    }

    pub fn update(&mut self, dt: f32, box_rect: Rect) {
        self.pos += self.vel * dt;
        if self.pos.y < box_rect.y - 10.0 {
            self.alive = false;
        }
    }

    pub fn draw(&self) {
        if !self.alive { return; }
        draw_circle(self.pos.x, self.pos.y, self.radius, Color::new(0.9, 0.9, 0.3, 1.0));
    }
}

// ── Battle phases ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum BattlePhase {
    FadeIn,
    CommandSelect,
    FightTiming,
    ActMenu,
    ItemMenu,
    MagicMenu,
    EnemyTurn,
    NarrativeDisplay,
    Victory,
    Defeat,
    Spared,
}

// ── ACT option ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ActOption {
    pub id: String,
    pub label: String,
    pub effect: ActEffect,
    pub flavor_text: String,
}

#[derive(Debug, Clone)]
pub enum ActEffect {
    PacifyStack(i32),
    TensionDown(i32),
    HealParty(i32),
    Check,
    None,
}

// ── Main battle state ─────────────────────────────────────────────────────────

pub struct BattleState {
    // Boss
    pub boss: BossInfo,
    pub boss_hp: i32,
    pub boss_phase: usize,
    pub pacify_stack: i32,
    pub can_spare: bool,

    // Party
    pub party: Vec<PartyMember>,
    pub party_tp: f32,

    // Battle box
    pub box_rect: Rect,

    // Soul
    pub soul: Soul,
    pub soul_speed: f32,

    // Bullets
    pub bullets: Vec<Bullet>,
    pub player_bullets: Vec<PlayerBullet>,

    // Phase
    pub phase: BattlePhase,
    pub phase_timer: f32,
    pub enemy_turn_timer: f32,
    pub enemy_turn_duration: f32,

    // Pattern index
    pub pattern_index: usize,

    // UI
    pub controls: TouchControls,
    pub command_menu: CommandMenu,
    pub fight_bar: FightTimingBar,
    pub narrative: Option<NarrativeBox>,
    pub speech_bubble: Option<SpeechBubble>,

    // ACT submenu
    pub act_options: Vec<ActOption>,
    pub act_selected: usize,

    // Item submenu (from save)
    pub item_selected: usize,

    // Damage flash
    pub damage_flash_timer: f32,
    pub damage_last: f32,

    // Dialog index cycling
    pub dialog_index: usize,

    // Frame counter for pattern spawning
    pub frame: u64,
}

const SOUL_SPEED: f32 = 200.0;
const INVINCIBILITY_SECS: f32 = 0.6;
const TP_MAX: f32 = 100.0;
const TP_ON_HIT: f32 = 20.0;
const TP_ON_DODGE: f32 = 15.0;

impl BattleState {
    pub fn new(boss: BossInfo, party: Vec<PartyMember>) -> Self {
        let sw = screen_width();
        let sh = screen_height();

        // Battle box: centered upper area
        let bw = sw * 0.38;
        let bh = sh * 0.42;
        let bx = sw * 0.5 - bw * 0.5;
        let by = sh * 0.08;

        let soul_start = vec2(bx + bw * 0.5, by + bh * 0.75);

        let hp = boss.max_hp;
        let act_options = default_act_options(&boss.id);

        Self {
            boss,
            boss_hp: hp,
            boss_phase: 0,
            pacify_stack: 0,
            can_spare: false,
            party,
            party_tp: 0.0,
            box_rect: Rect::new(bx, by, bw, bh),
            soul: Soul::new(soul_start),
            soul_speed: SOUL_SPEED,
            bullets: vec![],
            player_bullets: vec![],
            phase: BattlePhase::FadeIn,
            phase_timer: 0.0,
            enemy_turn_timer: 0.0,
            enemy_turn_duration: 4.0,
            pattern_index: 0,
            controls: TouchControls::new(),
            command_menu: CommandMenu::new(),
            fight_bar: FightTimingBar::new(1.4),
            narrative: None,
            speech_bubble: None,
            act_options,
            act_selected: 0,
            item_selected: 0,
            damage_flash_timer: 0.0,
            damage_last: 0.0,
            dialog_index: 0,
            frame: 0,
        }
    }

    // ── Update ──────────────────────────────────────────────────────────────

    pub fn update(&mut self, dt: f32) {
        self.frame += 1;
        self.controls.update();

        if self.damage_flash_timer > 0.0 {
            self.damage_flash_timer -= dt;
        }

        match self.phase.clone() {
            BattlePhase::FadeIn => {
                self.phase_timer += dt;
                if self.phase_timer > 0.6 {
                    self.show_enemy_dialog();
                    self.phase = BattlePhase::NarrativeDisplay;
                    self.phase_timer = 0.0;
                }
            }

            BattlePhase::NarrativeDisplay => {
                if let Some(ref mut narr) = self.narrative {
                    narr.update(dt);
                    if narr.finished && self.controls.confirm_pressed {
                        self.phase = BattlePhase::CommandSelect;
                        self.narrative = None;
                    }
                } else {
                    self.phase = BattlePhase::CommandSelect;
                }
            }

            BattlePhase::CommandSelect => {
                // Navigate
                let mv = self.controls.movement_vec();
                let dx = if mv.x < -0.5 { -1 } else if mv.x > 0.5 { 1 } else { 0 };
                let dy = if mv.y < -0.5 { -1 } else if mv.y > 0.5 { 1 } else { 0 };
                if dx != 0 || dy != 0 {
                    self.command_menu.navigate(dx, dy);
                }

                // Touch hit
                for touch in touches() {
                    if let Some(idx) = self.command_menu.touch_hit(
                        touch.position, screen_width(), screen_height()
                    ) {
                        self.command_menu.selected = idx;
                    }
                }

                if self.controls.confirm_pressed {
                    self.handle_command_select();
                }
            }

            BattlePhase::FightTiming => {
                self.fight_bar.update(dt);
                if self.controls.confirm_pressed {
                    let mult = self.fight_bar.confirm();
                    self.apply_fight_hit(mult);
                    self.phase = BattlePhase::EnemyTurn;
                    self.start_enemy_turn();
                }
            }

            BattlePhase::ActMenu => {
                let mv = self.controls.movement_vec();
                if mv.y < -0.5 && self.act_selected > 0 { self.act_selected -= 1; }
                if mv.y > 0.5 && self.act_selected < self.act_options.len().saturating_sub(1) {
                    self.act_selected += 1;
                }
                if self.controls.confirm_pressed {
                    self.apply_act();
                    self.phase = BattlePhase::EnemyTurn;
                    self.start_enemy_turn();
                }
                if self.controls.cancel_pressed {
                    self.phase = BattlePhase::CommandSelect;
                }
            }

            BattlePhase::MagicMenu | BattlePhase::ItemMenu => {
                if self.controls.cancel_pressed {
                    self.phase = BattlePhase::CommandSelect;
                }
                if self.controls.confirm_pressed {
                    // Simple: for now magic heals party (use Heal Prayer)
                    if self.phase == BattlePhase::MagicMenu {
                        self.apply_heal_prayer();
                    }
                    self.phase = BattlePhase::EnemyTurn;
                    self.start_enemy_turn();
                }
            }

            BattlePhase::EnemyTurn => {
                self.enemy_turn_timer += dt;

                // Update soul
                self.soul.update(dt, &self.controls, self.box_rect, self.soul_speed);

                // Yellow SOUL: player can shoot upward
                if self.soul.color == SoulColor::Yellow
                    && self.controls.confirm_pressed
                    && self.soul.shoot_cooldown <= 0.0
                {
                    self.player_bullets.push(PlayerBullet::new(self.soul.pos));
                    self.soul.shoot_cooldown = 0.2;
                }

                // Update bullets
                let soul_pos = self.soul.pos;
                for b in &mut self.bullets {
                    b.update(dt, self.box_rect, soul_pos);
                }
                for pb in &mut self.player_bullets {
                    pb.update(dt, self.box_rect);
                }

                // Apply pull fields
                let pull = total_pull(&self.bullets, soul_pos);
                if pull.length() > 0.0 {
                    self.soul.pos += pull * dt;
                    self.soul.pos.x = self.soul.pos.x.clamp(
                        self.box_rect.x + self.soul.radius,
                        self.box_rect.x + self.box_rect.w - self.soul.radius,
                    );
                    self.soul.pos.y = self.soul.pos.y.clamp(
                        self.box_rect.y + self.soul.radius,
                        self.box_rect.y + self.box_rect.h - self.soul.radius,
                    );
                }

                // Check hit
                if self.soul.invincibility_timer <= 0.0 {
                    if let Some(dmg) = check_soul_hit(&self.bullets, soul_pos, self.soul.radius) {
                        self.take_damage(dmg);
                    }
                }

                // Player bullet hits boss
                for pb in &mut self.player_bullets {
                    if !pb.alive { continue; }
                    // Boss sprite area (simplified: top of screen)
                    let boss_zone = Rect::new(
                        screen_width() * 0.25, 0.0,
                        screen_width() * 0.5, self.box_rect.y,
                    );
                    if pb.pos.x >= boss_zone.x
                        && pb.pos.x <= boss_zone.x + boss_zone.w
                        && pb.pos.y >= boss_zone.y
                        && pb.pos.y <= boss_zone.y + boss_zone.h
                    {
                        self.boss_hp -= pb.damage as i32;
                        pb.alive = false;
                        self.party_tp = (self.party_tp + 5.0).min(TP_MAX);
                    }
                }

                // Speech bubble
                if let Some(ref mut bubble) = self.speech_bubble {
                    bubble.update(dt);
                }
                if self.speech_bubble.as_ref().map(|b| !b.visible).unwrap_or(false) {
                    self.speech_bubble = None;
                }

                // Spawn next pattern
                if self.frame % 180 == 0 && self.enemy_turn_timer > 1.0 {
                    self.spawn_next_pattern();
                }

                // Cleanup dead bullets
                self.bullets.retain(|b| b.alive);
                self.player_bullets.retain(|b| b.alive);

                // Phase transition
                if self.boss_hp <= 0 {
                    self.boss_hp = 0;
                    self.phase = BattlePhase::Victory;
                    self.phase_timer = 0.0;
                    return;
                }
                if self.party.iter().all(|p| p.current_hp <= 0) {
                    self.phase = BattlePhase::Defeat;
                    return;
                }
                if self.enemy_turn_timer >= self.enemy_turn_duration {
                    self.bullets.clear();
                    self.soul.pos = vec2(
                        self.box_rect.x + self.box_rect.w * 0.5,
                        self.box_rect.y + self.box_rect.h * 0.75,
                    );
                    self.soul.color = SoulColor::Red;
                    self.show_enemy_dialog();
                    self.phase = BattlePhase::NarrativeDisplay;
                    self.party_tp = (self.party_tp + TP_ON_DODGE).min(TP_MAX);
                }
            }

            BattlePhase::Victory | BattlePhase::Defeat | BattlePhase::Spared => {
                self.phase_timer += dt;
            }
        }
    }

    // ── Handle command selection ─────────────────────────────────────────────

    fn handle_command_select(&mut self) {
        match self.command_menu.selected_command().clone() {
            MenuCommand::Fight => {
                self.fight_bar.start();
                self.phase = BattlePhase::FightTiming;
            }
            MenuCommand::Act => {
                self.act_selected = 0;
                self.phase = BattlePhase::ActMenu;
            }
            MenuCommand::Magic => {
                self.phase = BattlePhase::MagicMenu;
            }
            MenuCommand::Item => {
                self.phase = BattlePhase::ItemMenu;
            }
            MenuCommand::Spare => {
                if self.can_spare {
                    self.phase = BattlePhase::Spared;
                } else {
                    self.set_narrative("* (They don't want to be spared yet.)");
                    self.phase = BattlePhase::NarrativeDisplay;
                }
            }
            MenuCommand::Defend => {
                // Defend halves damage taken next turn
                self.set_narrative("* You take a defensive stance. DEF up this turn.");
                self.start_enemy_turn();
                self.soul_speed = SOUL_SPEED * 1.4; // faster dodging
                self.phase = BattlePhase::EnemyTurn;
            }
        }
    }

    fn apply_fight_hit(&mut self, multiplier: f32) {
        let atk = self.party.first().map(|p| p.atk).unwrap_or(10);
        let raw = (atk as f32 * multiplier * rand_range(0.9, 1.1)) as i32;
        let dmg = (raw - self.boss.def).max(1);
        self.boss_hp -= dmg;
        self.party_tp = (self.party_tp + TP_ON_HIT).min(TP_MAX);

        let flavor = if multiplier >= 1.9 { "* Critical hit!" }
            else if multiplier >= 1.5 { "* Nice hit!" }
            else { "* You attack." };
        self.set_narrative(&format!("{} ({} DMG)", flavor, dmg));
    }

    fn apply_act(&mut self) {
        let opt = self.act_options.get(self.act_selected).cloned();
        if let Some(opt) = opt {
            self.set_narrative(&opt.flavor_text);
            match opt.effect {
                ActEffect::PacifyStack(v) => {
                    self.pacify_stack += v;
                    if self.pacify_stack >= 3 || self.boss_hp <= self.boss.spare_threshold_hp {
                        self.can_spare = true;
                    }
                }
                ActEffect::TensionDown(v) => {
                    self.party_tp = (self.party_tp + v as f32).clamp(0.0, TP_MAX);
                }
                ActEffect::HealParty(v) => {
                    for m in &mut self.party {
                        m.current_hp = (m.current_hp + v).min(m.max_hp);
                    }
                }
                ActEffect::Check => {
                    self.set_narrative(&self.boss.check_text.clone());
                }
                ActEffect::None => {}
            }
        }
    }

    fn apply_heal_prayer(&mut self) {
        let heal = 30;
        for m in &mut self.party {
            m.current_hp = (m.current_hp + heal).min(m.max_hp);
        }
        self.party_tp -= 25.0;
        self.set_narrative("* Ralsei heals the party.");
    }

    // ── Enemy turn ───────────────────────────────────────────────────────────

    fn start_enemy_turn(&mut self) {
        self.enemy_turn_timer = 0.0;
        self.enemy_turn_duration = rand_range(3.5, 5.5);
        self.soul_speed = SOUL_SPEED;
        self.bullets.clear();
        self.player_bullets.clear();
        // Determine SOUL color based on boss phase
        self.soul.color = if self.boss_hp < self.boss.max_hp / 2 && self.boss.id == "spamton_neo" {
            SoulColor::Yellow
        } else {
            SoulColor::Red
        };
        self.spawn_next_pattern();
    }

    fn spawn_next_pattern(&mut self) {
        let center = vec2(
            self.box_rect.x + self.box_rect.w * 0.5,
            self.box_rect.y + self.box_rect.h * 0.5,
        );
        let soul_pos = self.soul.pos;

        let hp_ratio = self.boss_hp as f32 / self.boss.max_hp as f32;
        self.pattern_index = (self.pattern_index + 1) % 6;

        let new_bullets: Vec<Bullet> = match self.pattern_index % 6 {
            0 => {
                // Radial burst
                spawn_radial_burst(center, 8, 180.0, 7.0, 6.0,
                    Color::new(0.9, 0.3, 0.3, 1.0), 0.0)
            }
            1 => {
                // Aimed spread at soul
                spawn_aimed_spread(center, soul_pos, 5, 0.6, 200.0, 7.0, 7.0,
                    Color::new(0.3, 0.6, 0.9, 1.0))
            }
            2 => {
                // Falling rain
                spawn_falling_rain(self.box_rect, 10, 160.0, 6.0, 5.0,
                    Color::new(0.9, 0.7, 0.2, 1.0))
            }
            3 => {
                // Horizontal wave
                spawn_horizontal_wave(self.box_rect, 5, 150.0, 8.0, 6.0,
                    Color::new(0.6, 0.3, 0.9, 1.0), self.frame % 2 == 0)
            }
            4 => {
                // Phase 2: denser spread + bouncing
                let mut v = spawn_aimed_spread(center, soul_pos, 7, 0.9, 220.0, 6.0, 8.0,
                    Color::new(0.9, 0.4, 0.4, 1.0));
                if hp_ratio < 0.5 {
                    v.push(spawn_bouncing(center, rand_range(0.0, std::f32::consts::TAU),
                        160.0, 3, 8.0, 7.0, Color::new(1.0, 0.7, 0.2, 1.0)));
                }
                v
            }
            5 | _ => {
                // Yellow soul: rising wave (if yellow) or radial
                if self.soul.color == SoulColor::Yellow {
                    spawn_rising_wave(self.box_rect, 12, 140.0, 7.0, 6.0,
                        Color::new(1.0, 0.3, 0.7, 1.0))
                } else {
                    spawn_radial_burst(center, 12, 160.0, 6.0, 7.0,
                        Color::new(0.6, 0.6, 1.0, 1.0), std::f32::consts::PI / 12.0)
                }
            }
        };

        self.bullets.extend(new_bullets);

        // Spawn enemy dialog occasionally
        if self.frame % 240 == 0 {
            self.show_enemy_dialog();
        }
    }

    fn take_damage(&mut self, raw: f32) {
        let def = self.party.first().map(|p| p.def).unwrap_or(0);
        let dmg = (raw - def as f32).max(1.0) as i32;
        if let Some(first) = self.party.first_mut() {
            first.current_hp = (first.current_hp - dmg).max(0);
        }
        self.soul.invincibility_timer = INVINCIBILITY_SECS;
        self.damage_flash_timer = 0.25;
        self.damage_last = dmg as f32;
        self.party_tp = (self.party_tp + TP_ON_HIT).min(TP_MAX);
    }

    fn show_enemy_dialog(&mut self) {
        let dialogs = if self.boss_hp < self.boss.max_hp / 4 {
            &self.boss.low_hp_dialogs
        } else {
            &self.boss.battle_dialogs
        };
        if dialogs.is_empty() { return; }
        let idx = self.dialog_index % dialogs.len();
        self.dialog_index += 1;
        let text = dialogs[idx].clone();

        // Typewriter for narrative box
        self.narrative = Some(NarrativeBox::new(&text, 25.0));

        // Speech bubble above boss area
        let bx = screen_width() * 0.5;
        let by = self.box_rect.y;
        self.speech_bubble = Some(SpeechBubble::new(&text, vec2(bx, by - 10.0), 3.0));
    }

    fn set_narrative(&mut self, text: &str) {
        self.narrative = Some(NarrativeBox::new(text, 30.0));
        self.phase = BattlePhase::NarrativeDisplay;
    }

    // ── Draw ────────────────────────────────────────────────────────────────

    pub fn draw(&self) {
        let sw = screen_width();
        let sh = screen_height();

        clear_background(Color::new(0.07, 0.07, 0.10, 1.0));

        // Boss sprite area (placeholder coloured rectangle)
        let boss_alpha = match self.phase {
            BattlePhase::Victory => {
                (1.0 - (self.phase_timer / 1.5).min(1.0)).max(0.0)
            }
            _ => 1.0,
        };
        let boss_col = Color::new(0.6, 0.2, 0.7, boss_alpha);
        draw_rectangle(sw * 0.3, sh * 0.02, sw * 0.4, sh * 0.26, boss_col);
        draw_text(
            &self.boss.name,
            sw * 0.5 - self.boss.name.len() as f32 * 7.0,
            sh * 0.07,
            26.0,
            WHITE,
        );
        draw_text(&self.boss.title, sw * 0.5 - self.boss.title.len() as f32 * 5.5, sh * 0.12, 18.0, GRAY);

        // Boss HP bar
        let bbar_x = sw * 0.08;
        let bbar_w = sw * 0.84;
        let bbar_y = sh * 0.30;
        let bbar_h = 14.0;
        draw_rectangle(bbar_x, bbar_y, bbar_w, bbar_h, Color::new(0.2, 0.0, 0.0, 1.0));
        let ratio = (self.boss_hp as f32 / self.boss.max_hp as f32).clamp(0.0, 1.0);
        draw_rectangle(bbar_x, bbar_y, bbar_w * ratio, bbar_h, Color::new(0.9, 0.2, 0.2, 1.0));
        draw_rectangle_lines(bbar_x, bbar_y, bbar_w, bbar_h, 1.5, WHITE);
        draw_text(
            &format!("{} / {}", self.boss_hp.max(0), self.boss.max_hp),
            bbar_x + 4.0,
            bbar_y - 4.0,
            16.0,
            Color::new(0.8, 0.8, 0.8, 1.0),
        );

        // Battle box
        let box_col = if self.damage_flash_timer > 0.0 {
            Color::new(0.6, 0.0, 0.0, 1.0)
        } else {
            WHITE
        };
        draw_rectangle_lines(
            self.box_rect.x - 2.0,
            self.box_rect.y - 2.0,
            self.box_rect.w + 4.0,
            self.box_rect.h + 4.0,
            3.0,
            box_col,
        );
        draw_rectangle(
            self.box_rect.x,
            self.box_rect.y,
            self.box_rect.w,
            self.box_rect.h,
            Color::new(0.0, 0.0, 0.0, 1.0),
        );

        // Bullets
        for b in &self.bullets { b.draw(); }
        for pb in &self.player_bullets { pb.draw(); }

        // Soul
        self.soul.draw();

        // Damage number
        if self.damage_flash_timer > 0.0 {
            let alpha = self.damage_flash_timer / 0.25;
            draw_text(
                &format!("-{:.0}", self.damage_last),
                self.soul.pos.x + 10.0,
                self.soul.pos.y - 20.0 - (1.0 - alpha) * 20.0,
                22.0,
                Color::new(1.0, 0.3, 0.3, alpha),
            );
        }

        // HUD bottom
        self.draw_hud(sw, sh);

        // Speech bubble
        if let Some(ref bubble) = self.speech_bubble { bubble.draw(); }

        // Narrative / command menu
        match self.phase {
            BattlePhase::CommandSelect => {
                self.command_menu.draw(sw, sh);
            }
            BattlePhase::NarrativeDisplay => {
                if let Some(ref narr) = self.narrative {
                    narr.draw(sw, sh);
                }
            }
            BattlePhase::FightTiming => {
                self.fight_bar.draw(sw, sh);
            }
            BattlePhase::ActMenu => {
                self.draw_act_menu(sw, sh);
            }
            BattlePhase::MagicMenu => {
                self.draw_magic_menu(sw, sh);
            }
            BattlePhase::ItemMenu => {
                self.draw_item_menu(sw, sh);
            }
            BattlePhase::Victory => {
                self.draw_victory_screen(sw, sh);
            }
            BattlePhase::Defeat => {
                self.draw_defeat_screen(sw, sh);
            }
            BattlePhase::Spared => {
                self.draw_spared_screen(sw, sh);
            }
            _ => {}
        }

        // Touch controls overlay (during enemy turn)
        if self.phase == BattlePhase::EnemyTurn {
            self.controls.draw();
        }
    }

    fn draw_hud(&self, sw: f32, sh: f32) {
        let hud_y = sh * 0.35;
        let hud_x = sw * 0.01;
        let font = 16.0;

        for (i, member) in self.party.iter().enumerate() {
            let y = hud_y + i as f32 * 42.0;
            draw_text(&member.name, hud_x, y + 14.0, font, WHITE);

            // HP bar
            let bw = sw * 0.065;
            let bx = hud_x;
            let by = y + 18.0;
            let bh = 10.0;
            draw_rectangle(bx, by, bw, bh, Color::new(0.2, 0.0, 0.0, 1.0));
            let ratio = member.hp_ratio().clamp(0.0, 1.0);
            let hp_col = if ratio > 0.5 {
                Color::new(0.3, 0.9, 0.3, 1.0)
            } else if ratio > 0.25 {
                Color::new(0.9, 0.9, 0.2, 1.0)
            } else {
                Color::new(0.9, 0.2, 0.2, 1.0)
            };
            draw_rectangle(bx, by, bw * ratio, bh, hp_col);
            draw_rectangle_lines(bx, by, bw, bh, 1.0, WHITE);
            draw_text(&format!("{}/{}", member.current_hp, member.max_hp),
                bx, by - 2.0, 12.0, Color::new(0.8, 0.8, 0.8, 1.0));
        }

        // TP bar
        let tp_x = sw * 0.01;
        let tp_y = hud_y + self.party.len() as f32 * 42.0 + 8.0;
        let tp_w = sw * 0.065;
        draw_text("TP", tp_x, tp_y + 11.0, 14.0, Color::new(0.9, 0.85, 0.3, 1.0));
        draw_rectangle(tp_x, tp_y + 14.0, tp_w, 8.0, Color::new(0.2, 0.18, 0.0, 1.0));
        draw_rectangle(tp_x, tp_y + 14.0, tp_w * (self.party_tp / TP_MAX), 8.0,
            Color::new(0.9, 0.85, 0.3, 1.0));
        draw_rectangle_lines(tp_x, tp_y + 14.0, tp_w, 8.0, 1.0, WHITE);
    }

    fn draw_act_menu(&self, sw: f32, sh: f32) {
        let box_h = sh * 0.22;
        let box_y = sh - box_h - 4.0;
        let box_x = sw * 0.08;
        let box_w = sw * 0.84;
        draw_rectangle(box_x, box_y, box_w, box_h, Color::new(0.05, 0.05, 0.08, 0.95));
        draw_rectangle_lines(box_x, box_y, box_w, box_h, 2.0, WHITE);
        draw_text("ACT", box_x + 10.0, box_y + 20.0, 20.0, Color::new(0.4, 0.8, 1.0, 1.0));

        let item_h = 28.0;
        for (i, opt) in self.act_options.iter().enumerate() {
            let iy = box_y + 30.0 + i as f32 * item_h;
            let col = if i == self.act_selected { WHITE } else { Color::new(0.7, 0.7, 0.7, 1.0) };
            if i == self.act_selected {
                draw_rectangle(box_x + 4.0, iy, box_w - 8.0, item_h - 2.0,
                    Color::new(0.15, 0.15, 0.25, 1.0));
                draw_text("▶", box_x + 8.0, iy + 20.0, 18.0, YELLOW);
            }
            draw_text(&opt.label, box_x + 28.0, iy + 20.0, 18.0, col);
        }
    }

    fn draw_magic_menu(&self, sw: f32, sh: f32) {
        let box_h = sh * 0.18;
        let box_y = sh - box_h - 4.0;
        let box_x = sw * 0.08;
        let box_w = sw * 0.84;
        draw_rectangle(box_x, box_y, box_w, box_h, Color::new(0.05, 0.05, 0.08, 0.95));
        draw_rectangle_lines(box_x, box_y, box_w, box_h, 2.0, WHITE);
        draw_text("MAGIC", box_x + 10.0, box_y + 22.0, 20.0, Color::new(0.75, 0.35, 0.95, 1.0));
        draw_text("▶ Heal Prayer (25 TP) — Heal all party 30 HP",
            box_x + 20.0, box_y + 54.0, 18.0, WHITE);
        draw_text("[ Z: Use    X: Back ]", box_x + box_w - 180.0, box_y + box_h - 10.0, 16.0, GRAY);
    }

    fn draw_item_menu(&self, sw: f32, sh: f32) {
        let box_h = sh * 0.18;
        let box_y = sh - box_h - 4.0;
        let box_x = sw * 0.08;
        let box_w = sw * 0.84;
        draw_rectangle(box_x, box_y, box_w, box_h, Color::new(0.05, 0.05, 0.08, 0.95));
        draw_rectangle_lines(box_x, box_y, box_w, box_h, 2.0, WHITE);
        draw_text("ITEM", box_x + 10.0, box_y + 22.0, 20.0, Color::new(0.35, 0.90, 0.55, 1.0));
        draw_text("▶ Dark Candy — Restore 40 HP",
            box_x + 20.0, box_y + 54.0, 18.0, WHITE);
        draw_text("[ Z: Use    X: Back ]", box_x + box_w - 180.0, box_y + box_h - 10.0, 16.0, GRAY);
    }

    fn draw_victory_screen(&self, sw: f32, sh: f32) {
        let alpha = (self.phase_timer / 0.5).clamp(0.0, 1.0);
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, alpha * 0.75));
        if self.phase_timer > 0.5 {
            draw_text("* Victory!", sw * 0.5 - 70.0, sh * 0.44, 36.0,
                Color::new(1.0, 0.9, 0.3, 1.0));
            draw_text("(Press Z to continue)", sw * 0.5 - 110.0, sh * 0.56, 22.0, WHITE);
        }
    }

    fn draw_defeat_screen(&self, sw: f32, sh: f32) {
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.85));
        draw_text("* You lost.", sw * 0.5 - 60.0, sh * 0.44, 34.0,
            Color::new(0.9, 0.3, 0.3, 1.0));
        draw_text("(Press Z to try again)", sw * 0.5 - 115.0, sh * 0.56, 22.0, WHITE);
    }

    fn draw_spared_screen(&self, sw: f32, sh: f32) {
        let alpha = (self.phase_timer / 0.4).clamp(0.0, 1.0);
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.9, 0.9, 1.0, alpha * 0.5));
        if self.phase_timer > 0.4 {
            draw_text("* You spared them.", sw * 0.5 - 110.0, sh * 0.44, 32.0,
                Color::new(0.5, 0.9, 1.0, 1.0));
            draw_text("(Press Z to continue)", sw * 0.5 - 110.0, sh * 0.56, 22.0, WHITE);
        }
    }

    pub fn is_finished(&self) -> bool {
        matches!(self.phase, BattlePhase::Victory | BattlePhase::Defeat | BattlePhase::Spared)
            && self.phase_timer > 1.0
            && self.controls.confirm_pressed
    }
}

// ── Default ACT options by boss ID ───────────────────────────────────────────

fn default_act_options(boss_id: &str) -> Vec<ActOption> {
    let mut opts = vec![ActOption {
        id: "check".to_string(),
        label: "Check".to_string(),
        effect: ActEffect::Check,
        flavor_text: "* (Checking stats…)".to_string(),
    }];

    match boss_id {
        "jevil" => {
            opts.push(ActOption {
                id: "jester".to_string(),
                label: "Jester".to_string(),
                effect: ActEffect::PacifyStack(1),
                flavor_text: "* You play the fool. Jevil seems… briefly amused.".to_string(),
            });
            opts.push(ActOption {
                id: "caprice".to_string(),
                label: "Caprice".to_string(),
                effect: ActEffect::PacifyStack(1),
                flavor_text: "* 'Everything is a game.' Jevil tilts his head.".to_string(),
            });
        }
        "chaos_king" => {
            opts.push(ActOption {
                id: "kneel".to_string(),
                label: "Kneel".to_string(),
                effect: ActEffect::TensionDown(-15),
                flavor_text: "* You bow your head. The King seems surprised.".to_string(),
            });
            opts.push(ActOption {
                id: "implore".to_string(),
                label: "Implore".to_string(),
                effect: ActEffect::PacifyStack(1),
                flavor_text: "* 'Lancer cares about you.' The King's jaw tightens.".to_string(),
            });
        }
        "queen" => {
            opts.push(ActOption {
                id: "flatter".to_string(),
                label: "Flatter".to_string(),
                effect: ActEffect::TensionDown(-10),
                flavor_text: "* 'Your design is impeccable.' Queen preens.".to_string(),
            });
            opts.push(ActOption {
                id: "question".to_string(),
                label: "Question".to_string(),
                effect: ActEffect::PacifyStack(1),
                flavor_text: "* You ask why she's doing this. She explains. At length.".to_string(),
            });
        }
        "spamton_neo" => {
            opts.push(ActOption {
                id: "offer_deal".to_string(),
                label: "Offer Deal".to_string(),
                effect: ActEffect::TensionDown(-10),
                flavor_text: "* 'I'll make you a deal.' Spamton's eye twitches.".to_string(),
            });
            opts.push(ActOption {
                id: "call_name".to_string(),
                label: "Say His Name".to_string(),
                effect: ActEffect::PacifyStack(1),
                flavor_text: "* 'Spamton.' He pauses. It's the first time.".to_string(),
            });
        }
        _ => {
            opts.push(ActOption {
                id: "pray".to_string(),
                label: "Pray".to_string(),
                effect: ActEffect::HealParty(20),
                flavor_text: "* Ralsei prays. Everyone feels a little better.".to_string(),
            });
        }
    }

    opts.push(ActOption {
        id: "pray".to_string(),
        label: "Pray".to_string(),
        effect: ActEffect::HealParty(20),
        flavor_text: "* Ralsei prays quietly.".to_string(),
    });

    opts
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn rand_range(min: f32, max: f32) -> f32 {
    min + macroquad::rand::gen_range(0.0f32, 1.0) * (max - min)
}

// ── Chapter / Boss Select Screen ──────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct BossEntry {
    pub id: String,
    pub name: String,
    pub title: String,
    pub chapter: u32,
    pub beaten: bool,
}

#[derive(Debug, Clone)]
pub enum SelectResult {
    StartBattle(BossEntry),
    OpenSave,
    Quit,
}

pub async fn run_boss_select(save: &SaveData) -> SelectResult {
    let bosses = vec![
        BossEntry { id: "rudinn_hathy".into(), name: "Rudinn & Hathy".into(), title: "THE DIAMOND PATROL".into(), chapter: 1, beaten: save.has_beaten("rudinn_hathy") },
        BossEntry { id: "lancer_susie".into(), name: "Lancer & Susie".into(), title: "LANCER + SUSIE DUO".into(), chapter: 1, beaten: save.has_beaten("lancer_susie") },
        BossEntry { id: "chaos_king".into(), name: "Chaos King".into(), title: "THE CHAOS KING".into(), chapter: 1, beaten: save.has_beaten("chaos_king") },
        BossEntry { id: "jevil".into(), name: "Jevil".into(), title: "THE DEVILSKNIFE".into(), chapter: 1, beaten: save.has_beaten("jevil") },
        BossEntry { id: "berdly".into(), name: "Berdly".into(), title: "THE SMARTEST BIRD".into(), chapter: 2, beaten: save.has_beaten("berdly") },
        BossEntry { id: "queen".into(), name: "Queen".into(), title: "THE CYBER QUEEN".into(), chapter: 2, beaten: save.has_beaten("queen") },
        BossEntry { id: "spamton_neo".into(), name: "Spamton NEO".into(), title: "BIG SHOT".into(), chapter: 2, beaten: save.has_beaten("spamton_neo") },
    ];

    let mut selected = 0usize;
    let ch_filter: Option<u32> = None;
    let _ = ch_filter;

    loop {
        let sw = screen_width();
        let sh = screen_height();

        clear_background(Color::new(0.07, 0.07, 0.10, 1.0));

        draw_text("DELTARUNE BATTLE SIM", sw * 0.5 - 190.0, sh * 0.1, 36.0, YELLOW);
        draw_text("Select Boss", sw * 0.5 - 70.0, sh * 0.17, 24.0, WHITE);

        let item_h = sh * 0.09;
        let list_x = sw * 0.08;
        let list_w = sw * 0.70;

        for (i, boss) in bosses.iter().enumerate() {
            let iy = sh * 0.22 + i as f32 * (item_h + 6.0);
            let is_sel = i == selected;

            let ch_col = if boss.chapter == 1 {
                Color::new(0.4, 0.6, 1.0, 1.0)
            } else {
                Color::new(0.4, 1.0, 0.6, 1.0)
            };

            draw_rectangle(
                list_x, iy, list_w, item_h,
                if is_sel { Color::new(0.18, 0.18, 0.28, 1.0) } else { Color::new(0.1, 0.1, 0.14, 1.0) },
            );
            draw_rectangle_lines(list_x, iy, list_w, item_h, 1.5,
                if is_sel { WHITE } else { GRAY });

            draw_text(&format!("Ch.{}", boss.chapter), list_x + 8.0, iy + 20.0, 14.0, ch_col);
            draw_text(&boss.name, list_x + 55.0, iy + 22.0, 20.0,
                if is_sel { WHITE } else { Color::new(0.75, 0.75, 0.75, 1.0) });
            draw_text(&boss.title, list_x + 55.0, iy + 42.0, 14.0, Color::new(0.5, 0.5, 0.5, 1.0));
            if boss.beaten {
                draw_text("♡ BEATEN", list_x + list_w - 90.0, iy + 32.0, 14.0, Color::new(0.9, 0.5, 0.5, 1.0));
            }
        }

        // Right panel: Save + Quit
        let rpx = sw * 0.82;
        draw_text("[ SAVE ]", rpx, sh * 0.45, 20.0, Color::new(0.5, 0.9, 0.5, 1.0));
        draw_text("[ QUIT ]", rpx, sh * 0.55, 20.0, Color::new(0.9, 0.4, 0.4, 1.0));

        // Input
        if is_key_pressed(KeyCode::Up) && selected > 0 { selected -= 1; }
        if is_key_pressed(KeyCode::Down) && selected < bosses.len() - 1 { selected += 1; }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Z) {
            return SelectResult::StartBattle(bosses[selected].clone());
        }
        if is_key_pressed(KeyCode::S) {
            return SelectResult::OpenSave;
        }
        if is_key_pressed(KeyCode::Escape) {
            return SelectResult::Quit;
        }

        // Touch
        if is_mouse_button_pressed(MouseButton::Left) || touches().len() > 0 {
            let (mx, my) = if touches().len() > 0 {
                let t = &touches()[0];
                (t.position.x, t.position.y)
            } else {
                mouse_position()
            };
            let p = vec2(mx, my);

            for (i, _) in bosses.iter().enumerate() {
                let iy = sh * 0.22 + i as f32 * (item_h + 6.0);
                if p.x >= list_x && p.x <= list_x + list_w && p.y >= iy && p.y <= iy + item_h {
                    if i == selected {
                        return SelectResult::StartBattle(bosses[i].clone());
                    }
                    selected = i;
                }
            }

            // Save / Quit buttons
            if p.x >= rpx - 10.0 && p.y >= sh * 0.42 && p.y <= sh * 0.50 {
                return SelectResult::OpenSave;
            }
            if p.x >= rpx - 10.0 && p.y >= sh * 0.52 && p.y <= sh * 0.60 {
                return SelectResult::Quit;
            }
        }

        next_frame().await;
    }
}
