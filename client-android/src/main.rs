mod battle;
mod loader;

use battle::{BattleState, BattlePhase, BossInfo, BossEntry, PartyMember, SelectResult, run_boss_select};
use battle::save::{SaveData, SaveScreenResult, save_game, run_save_select_screen};
use loader::downloader::{run_updater, UpdaterResult};
use macroquad::prelude::*;

// ── App states ────────────────────────────────────────────────────────────────

enum AppState {
    SaveSelect,
    BossSelect(SaveData),
    Battle(BattleState, SaveData),
    Quit,
}

// ── Entry point ───────────────────────────────────────────────────────────────

fn window_conf() -> Conf {
    Conf {
        window_title: "Deltarune Battle Sim".to_string(),
        window_width: 1280,
        window_height: 720,
        fullscreen: false,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // ── Step 1: Run updater / splash ─────────────────────────────────────────
    let updater_result = run_updater().await;

    match updater_result {
        UpdaterResult::FatalError(msg) => {
            show_fatal_error(&msg).await;
            return;
        }
        UpdaterResult::NeedsApkUpdate | UpdaterResult::Ready | UpdaterResult::OfflineMode => {}
    }

    // ── Step 2: Main loop ────────────────────────────────────────────────────
    let mut state = AppState::SaveSelect;

    loop {
        state = match state {
            AppState::SaveSelect => {
                match run_save_select_screen().await {
                    SaveScreenResult::Load(_slot, save) => AppState::BossSelect(save),
                    SaveScreenResult::NewGame(slot) => {
                        let save = SaveData::new_game(slot);
                        let _ = save_game(&save);
                        AppState::BossSelect(save)
                    }
                    SaveScreenResult::Back => AppState::Quit,
                }
            }

            AppState::BossSelect(save) => {
                match run_boss_select(&save).await {
                    SelectResult::StartBattle(entry) => {
                        let boss = boss_from_entry(&entry);
                        let party = party_from_save(&save);
                        let battle = BattleState::new(boss, party);
                        AppState::Battle(battle, save)
                    }
                    SelectResult::OpenSave => AppState::SaveSelect,
                    SelectResult::Quit => AppState::Quit,
                }
            }

            AppState::Battle(mut battle, mut save) => {
                loop {
                    let dt = get_frame_time();
                    battle.update(dt);
                    battle.draw();
                    next_frame().await;

                    if battle.is_finished() {
                        match battle.phase {
                            BattlePhase::Victory | BattlePhase::Spared => {
                                save.mark_beaten(&battle.boss.id);
                                sync_party_to_save(&battle, &mut save);
                                let _ = save_game(&save);
                            }
                            _ => {}
                        }
                        break;
                    }
                }
                AppState::BossSelect(save)
            }

            AppState::Quit => break,
        };
    }
}

// ── Build BossInfo from BossEntry ─────────────────────────────────────────────

fn boss_from_entry(entry: &BossEntry) -> BossInfo {
    match entry.id.as_str() {
        "rudinn_hathy" => BossInfo {
            id: "rudinn_hathy".into(),
            name: "Rudinn & Hathy".into(),
            title: "THE DIAMOND PATROL".into(),
            chapter: 1,
            max_hp: 420,
            atk: 7,
            def: 1,
            is_spare_able: true,
            spare_threshold_hp: 100,
            check_text: "* Rudinn - ATK 7 DEF 1 - Sharp and prideful.".into(),
            battle_dialogs: vec![
                "* You wanna try me? Come on!".into(),
                "* Hathy, they're LOOKING at us!".into(),
                "* Nobody cuts through the Diamond Patrol!".into(),
            ],
            low_hp_dialogs: vec!["* H-hey... we're tough guys... right?".into()],
        },
        "lancer_susie" => BossInfo {
            id: "lancer_susie".into(),
            name: "Lancer & Susie".into(),
            title: "LANCER + SUSIE DUO".into(),
            chapter: 1,
            max_hp: 680,
            atk: 9,
            def: 2,
            is_spare_able: true,
            spare_threshold_hp: 200,
            check_text: "* Two chaotic forces... briefly allied.".into(),
            battle_dialogs: vec![
                "* LANCER LAUGHS AT YOUR STRATEGY!".into(),
                "* Susie! Why are you protecting them?!".into(),
                "* I wanted to be EVIL TOGETHER!".into(),
            ],
            low_hp_dialogs: vec!["* ...I don't understand you guys at all.".into()],
        },
        "chaos_king" => BossInfo {
            id: "chaos_king".into(),
            name: "Chaos King".into(),
            title: "THE CHAOS KING".into(),
            chapter: 1,
            max_hp: 1200,
            atk: 10,
            def: 3,
            is_spare_able: true,
            spare_threshold_hp: 300,
            check_text: "* The King - ATK 10 DEF 3 - Fighting for his son.".into(),
            battle_dialogs: vec![
                "* Tremble before the King of Darkness!".into(),
                "* You dare face me, lightners!?".into(),
                "* My son... I did this for you.".into(),
            ],
            low_hp_dialogs: vec!["* ...Lancer... I'm sorry.".into()],
        },
        "jevil" => BossInfo::jevil_fallback(),
        "berdly" => BossInfo {
            id: "berdly".into(),
            name: "Berdly".into(),
            title: "THE SMARTEST BIRD".into(),
            chapter: 2,
            max_hp: 1400,
            atk: 11,
            def: 2,
            is_spare_able: true,
            spare_threshold_hp: 400,
            check_text: "* Berdly - ATK 11 DEF 2 - Fighting to prove his worth.".into(),
            battle_dialogs: vec![
                "* My superior intellect predicted this exact scenario!".into(),
                "* Queen CHOSE me! That means I'm SPECIAL!".into(),
                "* I calculated a 97.3% chance of my victory!".into(),
            ],
            low_hp_dialogs: vec!["* ...Did Queen really just use me?".into()],
        },
        "queen" => BossInfo {
            id: "queen".into(),
            name: "Queen".into(),
            title: "THE CYBER QUEEN".into(),
            chapter: 2,
            max_hp: 2800,
            atk: 13,
            def: 4,
            is_spare_able: true,
            spare_threshold_hp: 600,
            check_text: "* Queen - ATK 13 DEF 4 - She just wants everyone to be happy.".into(),
            battle_dialogs: vec![
                "* Hee hee hee! Isn't this FUN?".into(),
                "* You want to leave? But we're having SUCH a good time!".into(),
                "* My darkners LOVE me! Tell them, darkners!".into(),
                "* I've run 10,000 simulations. You will all be happy.".into(),
            ],
            low_hp_dialogs: vec!["* ...Is this what BORED feels like?".into()],
        },
        "spamton_neo" => BossInfo {
            id: "spamton_neo".into(),
            name: "Spamton NEO".into(),
            title: "BIG SHOT".into(),
            chapter: 2,
            max_hp: 3300,
            atk: 15,
            def: 5,
            is_spare_able: true,
            spare_threshold_hp: 500,
            check_text: "* [[BIG SHOT]] - Strings everywhere. ATK 15 DEF 5.".into(),
            battle_dialogs: vec![
                "* [[Now is YOUR chance to be a [[BIG SHOT]]]]".into(),
                "* Did you know that [[YOU]] could save [[33% or more]] on car insurance?".into(),
                "* [[Please]] I [[need]] this [[FREE REAL ESTATE]]".into(),
                "* [[Spamton]] wants to [[fly]] but the [[strings]] won't let him".into(),
            ],
            low_hp_dialogs: vec!["* [[goodbye]] [[hyperlink blocked]]".into()],
        },
        _ => BossInfo::jevil_fallback(),
    }
}

// ── Build party from save data ────────────────────────────────────────────────

fn party_from_save(save: &SaveData) -> Vec<PartyMember> {
    if save.party.is_empty() {
        return vec![
            PartyMember { id: "kris".into(),   name: "Kris".into(),   current_hp: 92,  max_hp: 92,  atk: 11, def: 3 },
            PartyMember { id: "susie".into(),  name: "Susie".into(),  current_hp: 110, max_hp: 110, atk: 14, def: 4 },
            PartyMember { id: "ralsei".into(), name: "Ralsei".into(), current_hp: 70,  max_hp: 70,  atk: 7,  def: 2 },
        ];
    }

    save.party.iter().map(|p| {
        let (atk, def) = match p.id.as_str() {
            "kris"   => (11, 3),
            "susie"  => (14, 4),
            "ralsei" => (7,  2),
            _        => (10, 2),
        };
        let name = {
            let mut s = p.id.clone();
            if let Some(c) = s.get_mut(0..1) { c.make_ascii_uppercase(); }
            s
        };
        PartyMember { id: p.id.clone(), name, current_hp: p.current_hp, max_hp: p.max_hp, atk, def }
    }).collect()
}

// ── Sync party HP back to save ────────────────────────────────────────────────

fn sync_party_to_save(battle: &BattleState, save: &mut SaveData) {
    for member in &battle.party {
        if let Some(saved) = save.party.iter_mut().find(|p| p.id == member.id) {
            saved.current_hp = member.current_hp.max(1);
        }
    }
}

// ── Fatal error screen ────────────────────────────────────────────────────────

async fn show_fatal_error(msg: &str) {
    for _ in 0..300u32 {
        let sw = screen_width();
        let sh = screen_height();
        clear_background(Color::new(0.1, 0.0, 0.0, 1.0));
        draw_text("FATAL ERROR", sw * 0.5 - 90.0, sh * 0.4, 32.0, Color::new(1.0, 0.3, 0.3, 1.0));
        draw_text(msg, sw * 0.5 - msg.len() as f32 * 7.0, sh * 0.52, 20.0, WHITE);
        draw_text("(tap to exit)", sw * 0.5 - 70.0, sh * 0.65, 18.0, GRAY);
        next_frame().await;
        if is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::Escape)
            || is_mouse_button_pressed(MouseButton::Left)
            || !touches().is_empty()
        { break; }
    }
}
