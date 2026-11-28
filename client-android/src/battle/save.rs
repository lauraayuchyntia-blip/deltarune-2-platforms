use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::loader::downloader::internal_data_dir;

// ── Save data schema ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SaveData {
    pub schema_version: u32,
    pub slot: u32,
    pub saved_at: String,          // ISO-8601 timestamp approximation

    // Progress
    pub chapter_unlocked: u32,     // highest chapter unlocked
    pub bosses_beaten: Vec<String>, // list of boss IDs beaten (pacifist)
    pub bosses_killed: Vec<String>, // dark route

    // Party state
    pub party: Vec<PartyMemberSave>,

    // Flags
    pub flags: HashMap<String, bool>,
    pub counters: HashMap<String, i32>,

    // Settings
    pub music_volume: f32,
    pub sfx_volume: f32,
    pub touch_opacity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyMemberSave {
    pub id: String,
    pub current_hp: i32,
    pub max_hp: i32,
}

impl SaveData {
    pub fn new_game(slot: u32) -> Self {
        Self {
            schema_version: 1,
            slot,
            chapter_unlocked: 1,
            bosses_beaten: vec![],
            bosses_killed: vec![],
            party: vec![
                PartyMemberSave { id: "kris".to_string(),   current_hp: 92,  max_hp: 92  },
                PartyMemberSave { id: "susie".to_string(),  current_hp: 110, max_hp: 110 },
                PartyMemberSave { id: "ralsei".to_string(), current_hp: 70,  max_hp: 70  },
            ],
            flags: HashMap::new(),
            counters: HashMap::new(),
            music_volume: 0.8,
            sfx_volume: 0.9,
            touch_opacity: 0.65,
            saved_at: "".to_string(),
        }
    }

    pub fn has_beaten(&self, boss_id: &str) -> bool {
        self.bosses_beaten.iter().any(|b| b == boss_id)
    }

    pub fn mark_beaten(&mut self, boss_id: &str) {
        if !self.has_beaten(boss_id) {
            self.bosses_beaten.push(boss_id.to_string());
        }
    }

    pub fn set_flag(&mut self, key: &str, val: bool) {
        self.flags.insert(key.to_string(), val);
    }

    pub fn get_flag(&self, key: &str) -> bool {
        *self.flags.get(key).unwrap_or(&false)
    }
}

// ── File helpers ──────────────────────────────────────────────────────────────

fn save_path(slot: u32) -> String {
    format!("{}/saves/slot_{}.json", internal_data_dir(), slot)
}

pub fn save_game(data: &SaveData) -> Result<(), String> {
    let path = save_path(data.slot);
    if let Some(parent) = std::path::Path::new(&path).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("mkdir saves: {e}"))?;
    }
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| format!("serialize: {e}"))?;
    std::fs::write(&path, json)
        .map_err(|e| format!("write save: {e}"))
}

pub fn load_game(slot: u32) -> Option<SaveData> {
    let path = save_path(slot);
    let text = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save_exists(slot: u32) -> bool {
    std::path::Path::new(&save_path(slot)).exists()
}

pub fn delete_save(slot: u32) -> Result<(), String> {
    let path = save_path(slot);
    if std::path::Path::new(&path).exists() {
        std::fs::remove_file(&path).map_err(|e| format!("delete: {e}"))
    } else {
        Ok(())
    }
}

// ── Save select screen ────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum SaveScreenResult {
    Load(u32, SaveData),
    NewGame(u32),
    Back,
}

pub async fn run_save_select_screen() -> SaveScreenResult {
    let mut selected: usize = 0;
    let slots: [u32; 3] = [1, 2, 3];
    let saves: Vec<Option<SaveData>> = slots.iter().map(|&s| load_game(s)).collect();

    loop {
        let sw = macroquad::prelude::screen_width();
        let sh = macroquad::prelude::screen_height();

        macroquad::prelude::clear_background(macroquad::prelude::Color::new(0.07, 0.07, 0.10, 1.0));
        macroquad::prelude::draw_text(
            "SELECT SAVE FILE",
            sw * 0.5 - 140.0,
            sh * 0.18,
            34.0,
            macroquad::prelude::YELLOW,
        );

        let slot_h = sh * 0.14;
        let slot_w = sw * 0.70;
        let slot_x = sw * 0.15;

        for (i, slot) in slots.iter().enumerate() {
            let sy = sh * 0.28 + i as f32 * (slot_h + 12.0);
            let is_sel = i == selected;

            let bg = if is_sel {
                macroquad::prelude::Color::new(0.18, 0.18, 0.28, 1.0)
            } else {
                macroquad::prelude::Color::new(0.10, 0.10, 0.14, 1.0)
            };
            macroquad::prelude::draw_rectangle(slot_x, sy, slot_w, slot_h, bg);
            macroquad::prelude::draw_rectangle_lines(
                slot_x, sy, slot_w, slot_h, 2.0,
                if is_sel { macroquad::prelude::WHITE } else { macroquad::prelude::GRAY },
            );

            if let Some(ref save) = saves[i] {
                let ch_text = format!("Chapter {}  |  Bosses beaten: {}", save.chapter_unlocked, save.bosses_beaten.len());
                macroquad::prelude::draw_text(
                    &format!("SLOT {}  — {}", slot, ch_text),
                    slot_x + 16.0,
                    sy + slot_h * 0.55,
                    20.0,
                    macroquad::prelude::WHITE,
                );
            } else {
                macroquad::prelude::draw_text(
                    &format!("SLOT {} — NEW GAME", slot),
                    slot_x + 16.0,
                    sy + slot_h * 0.55,
                    20.0,
                    macroquad::prelude::Color::new(0.55, 0.55, 0.55, 1.0),
                );
            }
        }

        // Back button
        let back_y = sh * 0.85;
        macroquad::prelude::draw_text("[ BACK ]", sw * 0.5 - 44.0, back_y, 22.0, macroquad::prelude::GRAY);

        // Input
        use macroquad::prelude::*;
        if is_key_pressed(KeyCode::Up) && selected > 0 { selected -= 1; }
        if is_key_pressed(KeyCode::Down) && selected < slots.len() - 1 { selected += 1; }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Z) {
            let slot = slots[selected];
            if let Some(save) = saves[selected].clone() {
                return SaveScreenResult::Load(slot, save);
            } else {
                return SaveScreenResult::NewGame(slot);
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            return SaveScreenResult::Back;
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

            for (i, _) in slots.iter().enumerate() {
                let sy = sh * 0.28 + i as f32 * (slot_h + 12.0);
                if p.x >= slot_x && p.x <= slot_x + slot_w && p.y >= sy && p.y <= sy + slot_h {
                    if i == selected {
                        let slot = slots[i];
                        if let Some(save) = saves[i].clone() {
                            return SaveScreenResult::Load(slot, save);
                        } else {
                            return SaveScreenResult::NewGame(slot);
                        }
                    } else {
                        selected = i;
                    }
                }
            }

            if my >= back_y - 15.0 && my <= back_y + 10.0 {
                return SaveScreenResult::Back;
            }
        }

        next_frame().await;
    }
}
