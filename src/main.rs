mod battle;
mod campaign;
mod game;
mod save;

use battle::Controls;
use bevy::prelude::*;
use game::*;

#[derive(Component)]
struct Board;

#[derive(Component)]
struct BaseFontSize(f32);

#[derive(Resource)]
struct ArtHandles {
    _images: Vec<Handle<Image>>,
    _audio: Vec<Handle<AudioSource>>,
}

#[derive(Resource, Default)]
struct AudioOptions {
    muted: bool,
}

fn load_art(
    mut commands: Commands,
    assets: Res<AssetServer>,
    game: Res<Game>,
    mut fonts: ResMut<Assets<Font>>,
) {
    let font = Font::try_from_bytes(include_bytes!("../assets/fonts/ThreeKingdomsTC.ttf").to_vec())
        .expect("繁中字型無法載入");
    fonts.insert(Handle::<Font>::default().id(), font);
    let mut paths = vec![
        "art/terrain.png".to_string(),
        "art/battlefields.png".to_string(),
        "art/battle-obstacles.png".to_string(),
        "art/battlefields-expanded.png".to_string(),
        "art/battle-props-expanded.png".to_string(),
        "art/powder-barrel.png".to_string(),
    ];
    paths.extend(game.data.animations.iter().flatten().cloned());
    paths.extend(
        game.data
            .animations
            .iter()
            .flatten()
            .map(|path| gray_sprite_path(path)),
    );
    commands.insert_resource(ArtHandles {
        _images: paths.into_iter().map(|path| assets.load(path)).collect(),
        _audio: [
            "audio/shot.wav",
            "audio/slash.wav",
            "audio/hit.wav",
            "audio/explosion.wav",
        ]
        .into_iter()
        .map(|path| assets.load(path))
        .collect(),
    });
    commands.spawn(Camera2d);
}

fn gray_sprite_path(path: &str) -> String {
    format!(
        "art/animations/gray/{}",
        path.rsplit('/').next().unwrap_or(path)
    )
}

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: asset_path(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "三國爭鋒｜蜀魏對決".into(),
                        resolution: (900.0_f32, 675.0_f32).into(),
                        canvas: Some("#starfront".into()),
                        fit_canvas_to_parent: true,
                        prevent_default_event_handling: true,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .init_resource::<Game>()
        .init_resource::<AudioOptions>()
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .add_systems(Startup, (load_art, load_campaign))
        .add_systems(FixedUpdate, (map_animation, battle_input).chain())
        .add_systems(
            Update,
            (sync_campaign, input, draw, scale_text, sound_effects).chain(),
        )
        .run();
}

fn load_campaign(mut game: ResMut<Game>) {
    game.load_profile();
}

fn sync_campaign(mut game: ResMut<Game>) {
    if game.needs_campaign_sync() {
        game.sync_campaign();
    }
}

fn asset_path() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        "assets".to_string()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let beside_executable = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|parent| parent.join("assets")));
        let path = beside_executable
            .filter(|path| path.is_dir())
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"));
        path.to_string_lossy().into_owned()
    }
}

fn board_position(game: &Game, p: Vec2) -> Option<usize> {
    if !(72. ..888.).contains(&p.x) || !(108. ..588.).contains(&p.y) {
        return None;
    }
    let col = ((p.x - 72.) / 68.) as usize;
    let row = ((p.y - 108.) / 60.) as usize;
    Some((row + game.camera.1) * game.data.width + col + game.camera.0)
}

fn command_label(command: MapCommand) -> &'static str {
    match command {
        MapCommand::Move => "移動",
        MapCommand::Capture => "佔領",
        MapCommand::Attack => "普通攻擊",
        MapCommand::Duel => "單挑",
        MapCommand::Tactics => "計謀",
        MapCommand::Supply => "補兵",
        MapCommand::Wait => "待機",
    }
}

fn map_command_input(game: &mut Game, keys: &ButtonInput<KeyCode>, pointer: Option<Vec2>) {
    if keys.just_pressed(KeyCode::Escape)
        || pointer.is_some_and(|p| (520. ..690.).contains(&p.x) && (670. ..700.).contains(&p.y))
    {
        game.command_cancel();
        return;
    }
    let mode = game.command_mode;
    if mode == Some(CommandMode::Menu) || mode == Some(CommandMode::Tactics) {
        let count = if mode == Some(CommandMode::Menu) {
            game.map_commands().len()
        } else {
            game.available_tactics().len()
        };
        if count == 0 {
            game.command_cancel();
            return;
        }
        let cols = if mode == Some(CommandMode::Menu) {
            3
        } else {
            5
        };
        for (key, step) in [
            (KeyCode::ArrowLeft, -1),
            (KeyCode::ArrowRight, 1),
            (KeyCode::ArrowUp, -cols),
            (KeyCode::ArrowDown, cols),
        ] {
            if keys.just_pressed(key) {
                game.command_index =
                    (game.command_index as i32 + step).rem_euclid(count as i32) as usize;
                return;
            }
        }
        let mut choice = None;
        for (i, key) in [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ]
        .into_iter()
        .enumerate()
        {
            if keys.just_pressed(key) && i < count {
                choice = Some(i);
            }
        }
        if keys.just_pressed(KeyCode::Enter) {
            choice = Some(game.command_index.min(count - 1));
        }
        if let Some(p) = pointer {
            if (72. ..888.).contains(&p.x) && (600. ..656.).contains(&p.y) {
                let width = if cols == 3 { 272. } else { 163. };
                let i =
                    ((p.y - 600.) / 28.) as usize * cols as usize + ((p.x - 72.) / width) as usize;
                if i < count {
                    choice = Some(i);
                }
            }
        }
        if let Some(i) = choice {
            if mode == Some(CommandMode::Menu) {
                game.execute_map_command(i);
            } else {
                game.select_map_tactic(i);
            }
        }
        return;
    }
    for (key, dx, dy) in [
        (KeyCode::ArrowLeft, -1, 0),
        (KeyCode::ArrowRight, 1, 0),
        (KeyCode::ArrowUp, 0, -1),
        (KeyCode::ArrowDown, 0, 1),
    ] {
        if keys.just_pressed(key) {
            game.cursor_step(dx, dy);
            return;
        }
    }
    if keys.just_pressed(KeyCode::Enter) {
        game.focus_confirm(game.cursor);
        return;
    }
    if let Some(p) = pointer {
        if let Some(pos) = board_position(game, p) {
            game.focus_confirm(pos);
        } else if (670. ..700.).contains(&p.y) && (700. ..888.).contains(&p.x) {
            let (dx, dy) = match ((p.x - 700.) / 47.) as usize {
                0 => (-1, 0),
                1 => (1, 0),
                2 => (0, -1),
                _ => (0, 1),
            };
            game.cursor_step(dx, dy);
        }
    }
}

fn input(
    mut game: ResMut<Game>,
    mut audio: ResMut<AudioOptions>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    windows: Query<&Window>,
) {
    if keys.just_pressed(KeyCode::KeyQ) {
        audio.muted = !audio.muted;
    }
    let Ok(window) = windows.get_single() else {
        return;
    };
    let position = touches
        .iter_just_pressed()
        .next()
        .map(|touch| touch.position())
        .or_else(|| {
            mouse
                .just_pressed(MouseButton::Left)
                .then(|| window.cursor_position())
                .flatten()
        });
    let pointer = position.map(|pos| {
        Vec2::new(
            pos.x * 960. / window.width(),
            pos.y * 720. / window.height(),
        )
    });
    let mute_y = if game.skirmish.is_some() {
        18. ..48.
    } else {
        68. ..100.
    };
    if pointer.is_some_and(|pos| (752. ..888.).contains(&pos.x) && mute_y.contains(&pos.y)) {
        audio.muted = !audio.muted;
        return;
    }
    if let Some(s) = &game.skirmish {
        if s.playing() {
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyB) {
                game.stop_auto_battle();
            }
            return;
        }
        if s.finished {
            if keys.just_pressed(KeyCode::Enter)
                || keys.just_pressed(KeyCode::Space)
                || pointer
                    .is_some_and(|p| (350. ..890.).contains(&p.x) && (490. ..670.).contains(&p.y))
            {
                game.close_skirmish();
            }
            return;
        }
        if keys.just_pressed(KeyCode::Escape) {
            game.battle_back();
            return;
        }
        for (key, step) in [
            (KeyCode::ArrowLeft, -1),
            (KeyCode::ArrowRight, 1),
            (KeyCode::ArrowUp, -2),
            (KeyCode::ArrowDown, 2),
        ] {
            if keys.just_pressed(key) {
                game.battle_navigate(step);
                return;
            }
        }
        for (i, key) in [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
        ]
        .into_iter()
        .enumerate()
        {
            if keys.just_pressed(key) {
                game.battle_pick(i);
                return;
            }
        }
        if keys.just_pressed(KeyCode::Enter) {
            let choices = game.battle_choices();
            let index = if choices.contains(&s.cursor) {
                s.cursor
            } else {
                choices.first().copied().unwrap_or(0)
            };
            game.battle_pick(index);
            return;
        }
        if let Some(p) = pointer {
            if matches!(s.menu, BattleMenu::Inspect(_, _)) && (590. ..640.).contains(&p.y) {
                game.battle_pick(if p.x < 625. { 0 } else { 1 });
                return;
            }
            if (70. ..890.).contains(&p.x) && (70. ..465.).contains(&p.y) {
                let slot = ((p.y - 70.) / 79.) as usize;
                match s.menu {
                    BattleMenu::Target(action) if (p.x < 480.) == action.friendly() => {
                        game.battle_pick(slot)
                    }
                    BattleMenu::General if p.x < 480. => game.battle_pick(slot),
                    BattleMenu::Enemy if p.x >= 480. => game.battle_pick(slot),
                    BattleMenu::Main if p.x < 480. => {
                        game.battle_pick(3);
                        game.battle_pick(slot);
                    }
                    _ => {}
                }
            } else if (350. ..890.).contains(&p.x) && (490. ..661.).contains(&p.y) {
                let col = ((p.x - 350.) / 270.) as usize;
                let row = ((p.y - 490.) / 52.) as usize;
                game.battle_pick(row * 2 + col);
            } else if (72. ..310.).contains(&p.x) && (665. ..710.).contains(&p.y) {
                game.battle_back();
            }
        }
        return;
    }
    if game.arena.is_some() {
        if keys.just_pressed(KeyCode::Escape)
            || pointer
                .is_some_and(|pos| (375. ..590.).contains(&pos.x) && (570. ..680.).contains(&pos.y))
        {
            game.leave_practice();
        }
        return;
    }
    if game.command_mode.is_some() {
        map_command_input(&mut game, &keys, pointer);
        return;
    }
    if game.review_open {
        if keys.just_pressed(KeyCode::Escape)
            || keys.just_pressed(KeyCode::F5)
            || pointer.is_some_and(|p| (390. ..580.).contains(&p.x) && (610. ..670.).contains(&p.y))
        {
            game.review_open = false;
        } else if keys.just_pressed(KeyCode::ArrowLeft)
            || pointer.is_some_and(|p| (180. ..390.).contains(&p.x) && (610. ..670.).contains(&p.y))
        {
            game.move_review(false);
        } else if keys.just_pressed(KeyCode::ArrowRight)
            || pointer.is_some_and(|p| (580. ..780.).contains(&p.x) && (610. ..670.).contains(&p.y))
        {
            game.move_review(true);
        }
        return;
    }
    if !game.decision_queue.is_empty() {
        if keys.just_pressed(KeyCode::Enter) {
            game.confirm_decision();
            return;
        }
        for (i, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
            .into_iter()
            .enumerate()
        {
            if keys.just_pressed(key) {
                game.select_decision(i);
                return;
            }
        }
        if let Some(p) = pointer {
            if (180. ..780.).contains(&p.x) && (280. ..550.).contains(&p.y) {
                game.select_decision(((p.y - 280.) / 90.) as usize);
            } else if (180. ..780.).contains(&p.x) && (600. ..660.).contains(&p.y) {
                game.confirm_decision();
            }
        }
        return;
    }
    if game.journal_open {
        if keys.just_pressed(KeyCode::Escape)
            || keys.just_pressed(KeyCode::F4)
            || pointer.is_some_and(|p| (180. ..780.).contains(&p.x) && (625. ..680.).contains(&p.y))
        {
            game.journal_open = false;
        }
        return;
    }
    if game.briefing {
        if keys.just_pressed(KeyCode::Enter)
            || keys.just_pressed(KeyCode::Escape)
            || pointer.is_some_and(|p| (180. ..780.).contains(&p.x) && (550. ..635.).contains(&p.y))
        {
            game.briefing = false;
        }
        return;
    }
    if game.formation.is_some() {
        let available = game.formation_available();
        let count = available.len() + 1;
        for (key, step) in [(KeyCode::ArrowUp, -1), (KeyCode::ArrowDown, 1)] {
            if keys.just_pressed(key) {
                game.formation_cursor =
                    (game.formation_cursor as i32 + step).rem_euclid(count as i32) as usize;
                return;
            }
        }
        for (i, key) in [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
        ]
        .into_iter()
        .enumerate()
        {
            if keys.just_pressed(key) && i < available.len() {
                game.formation_cursor = i;
                game.formation_toggle(available[i]);
                return;
            }
        }
        if keys.just_pressed(KeyCode::Escape) {
            game.briefing = true;
            return;
        }
        if keys.just_pressed(KeyCode::KeyC) {
            game.formation_confirm();
            return;
        }
        if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
            let index = game.formation_cursor;
            if index == available.len() {
                game.formation_confirm();
            } else {
                game.formation_toggle(available[index]);
            }
            return;
        }
        if let Some(p) = pointer {
            if (75. ..410.).contains(&p.x) && (150. ..510.).contains(&p.y) {
                let index = ((p.y - 150.) / 72.) as usize;
                if let Some(&kind) = available.get(index) {
                    game.formation_cursor = index;
                    game.formation_toggle(kind);
                }
            } else if (535. ..890.).contains(&p.x) && (590. ..660.).contains(&p.y) {
                game.formation_confirm();
            }
        }
        return;
    }
    if keys.just_pressed(KeyCode::F5)
        || pointer.is_some_and(|p| (630. ..746.).contains(&p.x) && (68. ..100.).contains(&p.y))
    {
        game.open_review();
        return;
    }
    if (game.won.is_some() || game.drawn) && !game.result_dismissed {
        if keys.just_pressed(KeyCode::Escape)
            || pointer.is_some_and(|p| (660. ..820.).contains(&p.x) && (575. ..635.).contains(&p.y))
        {
            game.result_dismissed = true;
        } else if keys.just_pressed(KeyCode::Enter)
            || pointer.is_some_and(|p| (180. ..640.).contains(&p.x) && (575. ..635.).contains(&p.y))
        {
            game.result_dismissed = true;
            if game.won == Some(0) && game.scenario + 1 < campaign::scenarios().len() {
                game.next_scenario();
            } else if game.won == Some(0) {
                game.open_review();
            } else {
                game.restart();
            }
        }
        return;
    }
    if keys.just_pressed(KeyCode::F4)
        || pointer.is_some_and(|p| (268. ..310.).contains(&p.x) && (20. ..60.).contains(&p.y))
    {
        game.open_journal();
        return;
    }
    if (keys.just_pressed(KeyCode::F3)
        || pointer.is_some_and(|p| (227. ..267.).contains(&p.x) && (20. ..60.).contains(&p.y)))
        && game.menu.is_none()
        && game.pending.is_none()
        && !game.is_walking()
    {
        game.briefing = true;
        return;
    }
    if let Some(menu) = game.menu {
        if keys.just_pressed(KeyCode::Escape)
            || pointer.is_some_and(|p| (660. ..820.).contains(&p.x) && (575. ..625.).contains(&p.y))
        {
            game.close_menu();
            return;
        }
        if keys.just_pressed(KeyCode::Enter) {
            if let Some(choice) = game.menu_choice {
                game.choose_menu(choice);
            }
            return;
        }
        for (i, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
            .into_iter()
            .enumerate()
        {
            if keys.just_pressed(key) {
                game.choose_menu(i);
                return;
            }
        }
        if let Some(p) = pointer {
            if (180. ..780.).contains(&p.x) && (210. ..510.).contains(&p.y) {
                game.choose_menu(((p.y - 210.) / 100.) as usize);
            } else if (180. ..620.).contains(&p.x) && (575. ..625.).contains(&p.y) {
                if let Some(choice) = game.menu_choice {
                    game.choose_menu(choice);
                }
            }
        }
        let _ = menu;
        return;
    }
    if keys.just_pressed(KeyCode::F2)
        || pointer.is_some_and(|p| (185. ..227.).contains(&p.x) && (20. ..60.).contains(&p.y))
    {
        game.open_menu(Menu::Campaign);
        return;
    }
    if keys.just_pressed(KeyCode::Enter) && game.won == Some(0) {
        game.next_scenario();
        return;
    }
    if game.pending.is_some() {
        if keys.just_pressed(KeyCode::KeyA)
            || pointer.is_some_and(|p| (72. ..330.).contains(&p.x) && (600. ..656.).contains(&p.y))
        {
            game.attack_action();
        } else if keys.just_pressed(KeyCode::KeyD)
            || pointer.is_some_and(|p| (340. ..590.).contains(&p.x) && (600. ..656.).contains(&p.y))
        {
            game.duel_action();
        } else if keys.just_pressed(KeyCode::Escape)
            || pointer.is_some_and(|p| (600. ..888.).contains(&p.x) && (600. ..656.).contains(&p.y))
        {
            game.cancel_action();
        }
        return;
    }
    let header_button = pointer.filter(|p| (20. ..60.).contains(&p.y)).map(|p| p.x);
    if keys.just_pressed(KeyCode::KeyV) || header_button.is_some_and(|x| (320. ..400.).contains(&x))
    {
        game.open_menu(Menu::Save);
        return;
    }
    if keys.just_pressed(KeyCode::KeyO) || header_button.is_some_and(|x| (400. ..480.).contains(&x))
    {
        game.open_menu(Menu::Load);
        return;
    }
    if keys.just_pressed(KeyCode::KeyP) || header_button.is_some_and(|x| (480. ..560.).contains(&x))
    {
        game.replenish();
        return;
    }
    if pointer.is_some() {
        game.load_armed = false;
    }
    if game.tactics_actor.is_some() {
        if keys.just_pressed(KeyCode::Escape)
            || pointer.is_some_and(|p| (520. ..690.).contains(&p.x) && (670. ..700.).contains(&p.y))
        {
            game.cancel_action();
            return;
        }
        for (i, key) in [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ]
        .into_iter()
        .enumerate()
        {
            if keys.just_pressed(key) {
                game.choose_tactic(i);
                return;
            }
        }
        if let Some(p) = pointer {
            if (72. ..888.).contains(&p.x) && (600. ..656.).contains(&p.y) {
                let col = ((p.x - 72.) / 163.) as usize;
                let row = ((p.y - 600.) / 28.) as usize;
                game.choose_tactic(row * 5 + col);
                return;
            }
        }
    } else if keys.just_pressed(KeyCode::KeyM)
        || pointer.is_some_and(|p| (520. ..690.).contains(&p.x) && (670. ..700.).contains(&p.y))
    {
        game.open_tactics();
        return;
    }
    if let Some(p) = pointer {
        if (670. ..700.).contains(&p.y) && (700. ..888.).contains(&p.x) {
            let (dx, dy) = match ((p.x - 700.) / 47.) as usize {
                0 => (-1, 0),
                1 => (1, 0),
                2 => (0, -1),
                _ => (0, 1),
            };
            game.cursor_step(dx, dy);
            return;
        }
    }
    for (key, dx, dy) in [
        (KeyCode::ArrowLeft, -1, 0),
        (KeyCode::ArrowRight, 1, 0),
        (KeyCode::ArrowUp, 0, -1),
        (KeyCode::ArrowDown, 0, 1),
    ] {
        if keys.just_pressed(key) {
            game.cursor_step(dx, dy);
            return;
        }
    }
    if keys.just_pressed(KeyCode::Enter) && !game.is_walking() && game.won.is_none() && !game.drawn
    {
        let pos = game.cursor;
        game.focus_confirm(pos);
        return;
    }
    if keys.just_pressed(KeyCode::KeyB) {
        game.start_practice();
        return;
    }
    if keys.just_pressed(KeyCode::KeyR)
        || pointer.is_some_and(|pos| (756. ..888.).contains(&pos.x) && (20. ..60.).contains(&pos.y))
    {
        game.restart();
        return;
    }
    if game.is_walking() {
        return;
    }
    if keys.just_pressed(KeyCode::KeyC)
        || pointer.is_some_and(|pos| (570. ..750.).contains(&pos.x) && (20. ..60.).contains(&pos.y))
    {
        game.difficulty = (game.difficulty + 1) % game.data.commanders.len();
    }
    let over = game.won.is_some() || game.drawn;
    if !over && keys.just_pressed(KeyCode::Space) {
        game.end_turn();
        return;
    }
    let kinds = game.recruitable_kinds();
    for (slot, key) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
    ]
    .into_iter()
    .enumerate()
    {
        if !over && keys.just_pressed(key) {
            if let Some(&kind) = kinds.get(slot) {
                game.order(0, kind);
            }
        }
    }
    if let Some(pos) = pointer {
        if !over && (72. ..888.).contains(&pos.x) && (108. ..588.).contains(&pos.y) {
            let col = ((pos.x - 72.) / 68.) as usize;
            let row = ((pos.y - 108.) / 60.) as usize;
            let pos = (row + game.camera.1) * game.data.width + col + game.camera.0;
            game.focus_confirm(pos);
        } else if (600. ..656.).contains(&pos.y) && (72. ..888.).contains(&pos.x) {
            let button = ((pos.x - 72.) / 104.) as usize;
            if pos.x >= 712. {
                if over {
                    if game.won == Some(0) && game.scenario + 1 < campaign::scenarios().len() {
                        game.next_scenario();
                    } else {
                        game.restart();
                    }
                } else {
                    game.end_turn();
                }
            } else if !over {
                if let Some(&kind) = kinds.get(button) {
                    game.order(0, kind);
                }
            }
        }
    }
}

fn map_animation(mut game: ResMut<Game>, time: Res<Time<Fixed>>) {
    if game.map_fire.is_some() {
        game.tick_map_fire(time.delta_secs());
    }
    if game.skirmish.as_ref().is_some_and(|s| s.playing()) {
        game.tick_skirmish(time.delta_secs());
    }
    if game.arena.is_none() && game.is_walking() {
        game.animate_map(time.delta_secs());
    }
}

fn battle_input(
    mut game: ResMut<Game>,
    time: Res<Time<Fixed>>,
    keys: Res<ButtonInput<KeyCode>>,
    touches: Res<Touches>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
) {
    if game.arena.is_none() {
        return;
    }
    let Ok(window) = windows.get_single() else {
        return;
    };
    if !window.focused {
        return;
    }
    let mut controls = Controls {
        direction: Vec2::new(
            (keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight)) as i8 as f32
                - (keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft)) as i8 as f32,
            (keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown)) as i8 as f32
                - (keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp)) as i8 as f32,
        ),
        fire: [keys.pressed(KeyCode::KeyJ), keys.pressed(KeyCode::KeyK)],
        charge: keys.pressed(KeyCode::KeyL),
    };
    let mouse_position = mouse
        .pressed(MouseButton::Left)
        .then(|| window.cursor_position())
        .flatten();
    for position in touches
        .iter()
        .map(|touch| touch.position())
        .chain(mouse_position)
    {
        let x = position.x * 960. / window.width();
        let y = position.y * 720. / window.height();
        if !(570. ..680.).contains(&y) {
            continue;
        }
        if (72. ..360.).contains(&x) {
            let axis = Vec2::new((x - 216.) / 144., (y - 625.) / 55.);
            if axis.x.abs() > 0.25 {
                controls.direction.x = axis.x.signum();
            }
            if axis.y.abs() > 0.25 {
                controls.direction.y = axis.y.signum();
            }
        }
        controls.fire[0] |= (620. ..680.).contains(&x);
        controls.charge |= (680. ..744.).contains(&x);
        controls.fire[1] |= (764. ..888.).contains(&x);
    }
    game.tick_battle(time.delta_secs(), controls);
}

fn label(commands: &mut Commands, value: String, x: f32, y: f32, size: f32) -> Entity {
    commands
        .spawn((
            Board,
            BaseFontSize(size),
            GlobalZIndex(20),
            Text::new(value),
            TextFont {
                font_size: size,
                ..default()
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Vw(x / 9.6),
                top: Val::Vh(y / 7.2),
                ..default()
            },
        ))
        .id()
}

fn scale_text(windows: Query<&Window>, mut labels: Query<(&BaseFontSize, &mut TextFont)>) {
    if let Ok(window) = windows.get_single() {
        let scale = (window.width() / 960.).min(window.height() / 720.);
        for (base, mut font) in &mut labels {
            let size = base.0 * scale;
            if font.font_size != size {
                font.font_size = size;
            }
        }
    }
}

fn battle_portrait(commands: &mut Commands, assets: &AssetServer, path: &str) {
    let mut image = ImageNode::new(assets.load(path.to_string()));
    image.rect = Some(Rect::new(96., 0., 416., 320.));
    commands.spawn((
        Board,
        GlobalZIndex(5),
        image,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Vw(75. / 9.6),
            top: Val::Vh(493. / 7.2),
            width: Val::Vw(225. / 9.6),
            height: Val::Vh(165. / 7.2),
            ..default()
        },
    ));
}

fn draw_formation(commands: &mut Commands, game: &Game, assets: &AssetServer) {
    let Some(selected) = &game.formation else {
        return;
    };
    let available = game.formation_available();
    let preview = available
        .get(game.formation_cursor)
        .copied()
        .unwrap_or(game.formation_leader());
    let bg = panel(commands, 0., 0., 960., 720., "#142b29");
    commands.entity(bg).insert(GlobalZIndex(-1));
    label(
        commands,
        format!("第 {} 關｜出戰編隊", game.scenario + 1),
        75.,
        35.,
        30.,
    );
    label(
        commands,
        format!("已選 {}／{} 人", selected.len(), game.formation_limit()),
        660.,
        42.,
        21.,
    );
    panel(commands, 72., 105., 345., 455., "#263d43");
    panel(commands, 428., 105., 205., 455., "#263d43");
    panel(commands, 644., 105., 244., 455., "#263d43");
    label(commands, "可選武將".into(), 90., 115., 21.);
    label(commands, "出戰名單".into(), 444., 115., 21.);
    label(commands, "武將資料".into(), 660., 115., 21.);
    for (i, &kind) in available.iter().enumerate() {
        let y = 150. + i as f32 * 72.;
        if i == game.formation_cursor {
            let row = panel(commands, 80., y + 3., 329., 64., "#42654d");
            commands.entity(row).insert(GlobalZIndex(1));
        }
        character(
            commands,
            assets,
            &game.data.animations[0][kind],
            0,
            false,
            88.,
            y + 3.,
            62.,
            Color::WHITE,
        );
        label(
            commands,
            format!("[{}] {}", i + 1, game.character_name(0, kind)),
            157.,
            y + 8.,
            20.,
        );
        let status = if kind == game.formation_leader() {
            "必出"
        } else if selected.contains(&kind) {
            "已選"
        } else {
            "候選"
        };
        label(commands, status.into(), 158., y + 36., 15.);
    }
    for (i, &kind) in selected.iter().enumerate() {
        label(
            commands,
            format!("{}　{}", i + 1, game.character_name(0, kind)),
            444.,
            160. + i as f32 * 59.,
            19.,
        );
    }
    let progress = game.formation_progress(preview);
    let a = game.attributes(0, preview, progress.level);
    character(
        commands,
        assets,
        &game.data.animations[0][preview],
        0,
        false,
        681.,
        151.,
        164.,
        Color::WHITE,
    );
    label(
        commands,
        format!("{}　LV {}", game.character_name(0, preview), progress.level),
        660.,
        319.,
        20.,
    );
    for (i, line) in [
        format!("兵力 {}", a.capacity),
        format!("武力 {}　智力 {}", a.martial, a.intelligence),
        format!("攻擊 {}　防禦 {}", a.attack, a.defense),
        format!("體力 {}　MP {}", a.hp, a.mp),
        format!("武器 {}", game.data.units[preview].weapon),
    ]
    .into_iter()
    .enumerate()
    {
        label(commands, line, 660., 354. + i as f32 * 32., 16.);
    }
    let button = panel(commands, 535., 590., 355., 70., "#42654d");
    if game.formation_cursor == available.len() {
        commands.entity(button).insert(GlobalZIndex(1));
    }
    label(commands, "[C] 確認出戰".into(), 560., 609., 22.);
    label(
        commands,
        "↑↓ 選擇　Enter 加入／取消　數字鍵亦可選擇".into(),
        75.,
        607.,
        17.,
    );
    label(
        commands,
        "選至上限後，先取消已選武將再更換。".into(),
        75.,
        648.,
        15.,
    );
}

fn draw_skirmish(commands: &mut Commands, game: &Game, assets: &AssetServer) {
    let Some(s) = &game.skirmish else {
        return;
    };
    let bg = panel(commands, 0., 0., 960., 720., "#08090b");
    commands.entity(bg).insert(GlobalZIndex(-1));
    label(
        commands,
        format!("普通交戰　第 {}／{} 回合", s.round, s.limit),
        72.,
        18.,
        22.,
    );
    label(commands, "蜀軍".into(), 395., 22., 18.);
    label(commands, "魏軍".into(), 705., 22., 18.);
    let event = s.current_event();
    let phase = (s.playback_time / Skirmish::EVENT_SECONDS).fract();
    for side in 0..2 {
        for (slot, &id) in s.teams[side].iter().enumerate() {
            let u = &game.units[id];
            let stats = game.attributes(side, u.kind, u.progress.level);
            let y = 70. + slot as f32 * 79.;
            let soldiers = s.visible_soldiers(id, u.soldiers);
            let alive = soldiers > 0 && (s.playing() || u.hp > 0);
            let active = side == 0 && slot == s.active && !s.finished && !s.playing();
            let targeted = !s.playing()
                && !s.finished
                && slot == s.cursor
                && match s.menu {
                    BattleMenu::Target(action) => side == if action.friendly() { 0 } else { 1 },
                    BattleMenu::Enemy => side == 1,
                    BattleMenu::General => side == 0,
                    _ => false,
                };
            let x = if side == 0 { 72. } else { 515. };
            if active || targeted {
                panel(commands, x, y, 373., 73., "#263d43");
            }
            let name_x = if side == 0 { 80. } else { 700. };
            label(
                commands,
                format!(
                    "{}[{}] {}",
                    if side == 0 && game.battle_ordered(slot) {
                        "✓"
                    } else {
                        ""
                    },
                    slot + 1,
                    game.character_name(side, u.kind)
                ),
                name_x,
                y + 2.,
                19.,
            );
            label(
                commands,
                if alive {
                    format!("{}", soldiers)
                } else {
                    "敗退".into()
                },
                name_x,
                y + 32.,
                16.,
            );
            let mut sprite_x = if side == 0 { 202. } else { 530. };
            let mut frame = 0;
            let mut tint = if alive {
                Color::WHITE
            } else {
                Color::srgb(0.35, 0.35, 0.35)
            };
            if let Some(e) = event {
                if e.actor == id && !e.action.friendly() {
                    let lunge =
                        ((phase - 0.15) / 0.35).clamp(0., 1.) * ((1. - phase) / 0.35).clamp(0., 1.);
                    sprite_x += if side == 0 {
                        145. * lunge
                    } else {
                        -145. * lunge
                    };
                    frame = if phase < 0.25 { 3 } else { 4 };
                }
                if e.target == id && e.hit && (0.45..0.75).contains(&phase) {
                    frame = 5;
                    tint = Color::srgb(1., 0.65, 0.5);
                    sprite_x += if side == 0 { -8. } else { 8. };
                }
            }
            character(
                commands,
                assets,
                &game.data.animations[side][u.kind],
                frame,
                side == 1,
                sprite_x,
                y + 1.,
                70.,
                tint,
            );
            let bar_x = if side == 0 { 275. } else { 700. };
            let track = panel(commands, bar_x, y + 55., 180., 12., "#344345");
            commands.entity(track).insert(GlobalZIndex(1));
            let ratio = (soldiers as f32 / stats.capacity.max(1) as f32).clamp(0., 1.);
            if ratio > 0. {
                let fill = panel(
                    commands,
                    bar_x,
                    y + 55.,
                    180. * ratio,
                    12.,
                    if ratio > 0.6 {
                        "#56c83f"
                    } else if ratio > 0.3 {
                        "#e7bc42"
                    } else {
                        "#df5847"
                    },
                );
                commands.entity(fill).insert(GlobalZIndex(2));
            }
            for tick in 1..18 {
                let mark = panel(
                    commands,
                    bar_x + tick as f32 * 10.,
                    y + 57.,
                    2.,
                    9.,
                    "#d5e8c6",
                );
                commands.entity(mark).insert(GlobalZIndex(3));
            }
        }
    }
    if let Some(e) = event {
        if e.hit && (0.4..0.75).contains(&phase) {
            let side = game.units[e.target].side;
            let slot = s.teams[side]
                .iter()
                .position(|&id| id == e.target)
                .unwrap_or(0);
            let center = Vec2::new(
                if side == 0 { 240. } else { 565. },
                105. + slot as f32 * 79.,
            );
            for i in 0..8 {
                let p = center
                    + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 8.) * (14. + phase * 22.);
                effect(commands, p.x, p.y, 6., 4., "#ffdc88");
            }
        }
        if e.hit && e.action == SkirmishAction::Fire && phase >= 0.4 {
            let side = game.units[e.target].side;
            let slot = s.teams[side]
                .iter()
                .position(|&id| id == e.target)
                .unwrap_or(0);
            flame_effect(
                commands,
                if side == 0 { 237. } else { 565. },
                131. + slot as f32 * 79.,
                phase * 8.,
                1.0,
                12,
            );
        }
    }
    if s.auto_battle && s.playing() {
        label(commands, "[Esc] 本輪後停止自動攻擊".into(), 365., 665., 14.);
    }
    panel(commands, 70., 488., 235., 173., "#e3dfd1");
    let (portrait_side, portrait_slot) = match s.menu {
        BattleMenu::Inspect(side, slot) => (side, slot),
        _ => (0, s.active),
    };
    let active = &game.units[s.teams[portrait_side][portrait_slot]];
    battle_portrait(
        commands,
        assets,
        &game.data.animations[portrait_side][active.kind],
    );
    label(
        commands,
        format!(
            "{}　體力 {}　MP {}",
            game.character_name(portrait_side, active.kind),
            active.hp,
            active.mp
        ),
        72.,
        665.,
        14.,
    );
    panel(commands, 348., 488., 544., 174., "#e0e0d9");
    panel(commands, 351., 491., 538., 168., "#101316");
    let options: Vec<String> = if event.is_some() {
        Vec::new()
    } else if s.finished {
        vec![
            if s.retreated {
                "已撤退".into()
            } else {
                match s.winner {
                    Some(0) => "蜀軍勝利".into(),
                    Some(_) => "魏軍勝利".into(),
                    None => "三回合結束".into(),
                }
            },
            "Enter 返回地圖".into(),
        ]
    } else {
        match s.menu {
            BattleMenu::Main => ["攻擊", "全軍攻擊", "策略", "武將", "道具", "撤退"]
                .map(String::from)
                .to_vec(),
            BattleMenu::Strategy => ["火計", "治療", "防禦"].map(String::from).to_vec(),
            BattleMenu::General => {
                let mut names: Vec<_> = (0..5)
                    .map(|i| {
                        s.teams[0]
                            .get(i)
                            .map(|&id| game.character_name(0, game.units[id].kind).to_string())
                            .unwrap_or_default()
                    })
                    .collect();
                names.push("查看敵軍".into());
                names
            }
            BattleMenu::Enemy => s.teams[1]
                .iter()
                .map(|&id| game.character_name(1, game.units[id].kind).to_string())
                .collect(),
            BattleMenu::Inspect(_, _) => Vec::new(),
            BattleMenu::Item => vec![format!("傷藥 ×{}", game.battle_items[0])],
            BattleMenu::Target(action) => {
                let side = if action.friendly() { 0 } else { 1 };
                s.teams[side]
                    .iter()
                    .map(|&id| game.character_name(side, game.units[id].kind).to_string())
                    .collect()
            }
        }
    };
    if let Some(e) = event {
        label(commands, format!("第 {} 回合", e.round), 365., 504., 20.);
        label(commands, e.message.clone(), 365., 547., 19.);
    }
    for (i, text) in options.into_iter().enumerate() {
        if text.is_empty() {
            continue;
        }
        let x = 365. + (i % 2) as f32 * 265.;
        let y = 498. + (i / 2) as f32 * 52.;
        if !s.playing() && !s.finished && i == s.cursor {
            panel(commands, x - 5., y + 3., 250., 43., "#263d43");
        }
        label(commands, format!("[{}] {}", i + 1, text), x, y + 9., 20.);
    }
    if let BattleMenu::Inspect(side, slot) = s.menu {
        let u = &game.units[s.teams[side][slot]];
        let a = game.attributes(side, u.kind, u.progress.level);
        label(
            commands,
            format!(
                "{}　LV {}",
                game.character_name(side, u.kind),
                u.progress.level
            ),
            365.,
            498.,
            20.,
        );
        label(
            commands,
            format!(
                "武力 {}　智力 {}　攻擊 {}　防禦 {}",
                a.martial, a.intelligence, a.attack, a.defense
            ),
            365.,
            531.,
            17.,
        );
        label(
            commands,
            format!(
                "兵力 {}／{}　體力 {}　MP {}",
                u.soldiers, a.capacity, u.hp, u.mp
            ),
            365.,
            560.,
            17.,
        );
        if side == 0 {
            label(commands, "[1] 設為下令武將".into(), 365., 600., 18.);
        }
        label(commands, "[2] 返回".into(), 630., 600., 18.);
    }
    if !s.playing() && !s.finished && s.menu != BattleMenu::Main {
        label(commands, "[Esc] 返回".into(), 365., 665., 14.);
    }
    if let Some(line) = s.log.last().filter(|_| !s.playing()) {
        label(commands, line.clone(), 350., 688., 14.);
    }
}

fn draw_review(commands: &mut Commands, game: &Game) {
    panel(commands, 0., 0., 960., 720., "#142b29");
    let (stages, ending) = if game.review_index == 0 {
        (&game.run_records, game.current_ending())
    } else {
        let record = &game.ending_history[game.review_index - 1];
        (&record.stages, Some(record.ending))
    };
    let title = if game.review_index == 0 {
        "本次戰役回顧".into()
    } else {
        format!("已保存結局 {}　回顧", game.review_index)
    };
    label(commands, title, 180., 75., 30.);
    if let Some(id) = ending {
        let e = &campaign::endings()[id];
        label(commands, e.name.clone(), 180., 130., 25.);
        for (i, line) in e.text.iter().enumerate() {
            label(commands, line.clone(), 180., 165. + i as f32 * 23., 16.);
        }
    } else {
        label(commands, "完成各關後可查看結局。".into(), 180., 130., 19.);
    }
    for (i, stage) in stages.iter().enumerate() {
        let y = 240. + i as f32 * 112.;
        panel(commands, 180., y, 600., 102., "#263d43");
        let scenario = &campaign::scenarios()[i];
        if let Some(record) = stage {
            label(
                commands,
                format!(
                    "{}　{}　第 {} 回合",
                    scenario.name,
                    campaign::grade_name(record.grade),
                    record.round
                ),
                195.,
                y + 8.,
                20.,
            );
            label(
                commands,
                format!("退場 {} 次　完成任務 {} 項", record.losses, record.missions),
                195.,
                y + 37.,
                16.,
            );
            let choices: Vec<_> = record
                .choices
                .iter()
                .enumerate()
                .filter_map(|(id, &c)| {
                    if c < 0 {
                        return None;
                    }
                    scenario
                        .decisions
                        .get(id)?
                        .choices
                        .get(c as usize)
                        .map(|v| v.name.as_str())
                })
                .collect();
            label(
                commands,
                format!(
                    "請示　{}",
                    if choices.is_empty() {
                        "無".into()
                    } else {
                        choices.join("、")
                    }
                ),
                195.,
                y + 62.,
                15.,
            );
        } else {
            label(
                commands,
                format!("{}　尚未記錄", scenario.name),
                195.,
                y + 20.,
                20.,
            );
        }
    }
    for (x, text) in [
        (180., "[←] 上一份"),
        (390., "[Esc] 返回"),
        (580., "[→] 下一份"),
    ] {
        panel(commands, x, 610., 200., 60., "#42654d");
        label(commands, text.into(), x + 14., 625., 20.);
    }
    label(
        commands,
        format!(
            "回顧 {}/{}",
            game.review_index + 1,
            game.ending_history.len() + 1
        ),
        72.,
        680.,
        14.,
    );
}

fn draw_decision(commands: &mut Commands, game: &Game) {
    let id = game.decision_queue[0];
    let decision = &campaign::scenarios()[game.scenario].decisions[id];
    panel(commands, 0., 0., 960., 720., "#142b29");
    label(
        commands,
        format!("戰役請示　{}", decision.name),
        180.,
        95.,
        32.,
    );
    label(commands, decision.text.clone(), 180., 155., 21.);
    label(
        commands,
        "選擇後重按或按 Enter 確認。選擇將影響後續事件。".into(),
        180.,
        210.,
        17.,
    );
    for (i, choice) in decision.choices.iter().enumerate() {
        let y = 280. + i as f32 * 90.;
        let available = game.can_choose_decision(i);
        panel(
            commands,
            180.,
            y,
            600.,
            82.,
            if game.decision_selection == Some(i) {
                "#42654d"
            } else {
                "#263d43"
            },
        );
        label(
            commands,
            format!(
                "[{}] {}{}",
                i + 1,
                choice.name,
                if available { "" } else { "　資源不足" }
            ),
            195.,
            y + 5.,
            20.,
        );
        label(commands, choice.text.clone(), 195., y + 32., 15.);
        label(
            commands,
            format!(
                "消耗軍費 {}／糧草 {}　獲軍費 {}／糧草 {}　回復體力 {}%／兵力 {}%",
                choice.cost.funds,
                choice.cost.food,
                choice.reward.funds,
                choice.reward.food,
                choice.heal,
                choice.supply
            ),
            195.,
            y + 52.,
            13.,
        );
    }
    panel(commands, 180., 600., 600., 60., "#42654d");
    label(commands, "[Enter] 確認選擇".into(), 195., 615., 20.);
}

fn draw_journal(commands: &mut Commands, game: &Game) {
    let scenario = &campaign::scenarios()[game.scenario];
    panel(commands, 0., 0., 960., 720., "#142b29");
    label(
        commands,
        format!("{}　戰報與任務", scenario.name),
        180.,
        70.,
        30.,
    );
    label(commands, "戰役事件".into(), 180., 125., 20.);
    let mut y = 158.;
    for (i, event) in scenario.events.iter().enumerate() {
        let round = game.event_rounds[i];
        let detail = if round > 0 {
            format!(
                "第 {round} 回合　{}　軍費 +{}／糧草 +{}",
                event.text, event.reward.funds, event.reward.food
            )
        } else {
            format!("未觸發　{}", event.trigger.hint(game.data.width))
        };
        label(commands, event.name.clone(), 180., y, 18.);
        label(commands, detail, 200., y + 25., 15.);
        y += 62.;
    }
    label(commands, "可選任務".into(), 180., y + 8., 20.);
    y += 40.;
    for (i, mission) in scenario.missions.iter().enumerate() {
        let state = game.mission_state[i];
        let status = if state > 0 {
            format!("第 {state} 回合完成")
        } else if state == -2 {
            "未完成".into()
        } else if state < 0 {
            "已逾期".into()
        } else {
            "進行中".into()
        };
        label(
            commands,
            format!("{}　{}", mission.name, status),
            180.,
            y,
            18.,
        );
        label(commands, mission.text.clone(), 200., y + 25., 15.);
        label(
            commands,
            format!(
                "{}　期限 {} 回合　軍費 +{}／糧草 +{}",
                mission.condition.hint(game.data.width),
                mission.deadline,
                mission.reward.funds,
                mission.reward.food
            ),
            200.,
            y + 44.,
            15.,
        );
        y += 80.;
    }
    let decisions = &scenario.decisions;
    let history: Vec<_> = game
        .decision_choices
        .iter()
        .enumerate()
        .filter(|(_, &choice)| choice >= 0)
        .collect();
    if !history.is_empty() {
        label(commands, "請示紀錄".into(), 180., 505., 18.);
        for (line, (id, &choice)) in history.into_iter().rev().take(3).enumerate() {
            let decision = &decisions[id];
            label(
                commands,
                format!(
                    "{}　{}",
                    decision.name, decision.choices[choice as usize].name
                ),
                200.,
                530. + line as f32 * 24.,
                15.,
            );
        }
    }
    panel(commands, 180., 625., 600., 55., "#42654d");
    label(commands, "[Esc] 返回戰場".into(), 200., 640., 20.);
}

fn draw_briefing(commands: &mut Commands, game: &Game) {
    let scenario = &campaign::scenarios()[game.scenario];
    panel(commands, 0., 0., 960., 720., "#142b29");
    label(
        commands,
        format!("第 {} 關　{}", game.scenario + 1, scenario.name),
        180.,
        110.,
        32.,
    );
    for (i, line) in scenario.story.iter().enumerate() {
        label(commands, line.clone(), 180., 210. + i as f32 * 40., 21.);
    }
    label(commands, "勝利條件".into(), 180., 365., 22.);
    label(commands, scenario.objective_text(), 180., 405., 19.);
    label(
        commands,
        format!(
            "評級 S：{} 回合內、退場不超過 {} 次",
            scenario.rank.turns, scenario.rank.losses
        ),
        180.,
        455.,
        18.,
    );
    panel(commands, 180., 550., 600., 80., "#42654d");
    label(commands, "[Enter] 開始／返回戰場".into(), 200., 572., 22.);
}

fn draw_result(commands: &mut Commands, game: &Game) {
    let scenario = &campaign::scenarios()[game.scenario];
    panel(commands, 0., 0., 960., 720., "#142b29");
    let title = if game.won == Some(0) {
        "戰役勝利"
    } else if game.drawn {
        "戰役平手"
    } else {
        "戰役失利"
    };
    label(
        commands,
        format!("{}　{}", scenario.name, title),
        180.,
        110.,
        32.,
    );
    label(
        commands,
        campaign::grade_name(game.grade()).into(),
        180.,
        190.,
        27.,
    );
    label(
        commands,
        format!(
            "回合 {}　蜀軍退場 {} 次　可選任務 {}/{}",
            game.round,
            game.losses[0],
            game.mission_state.iter().filter(|&&s| s > 0).count(),
            game.mission_state.len()
        ),
        180.,
        245.,
        21.,
    );
    if game.won == Some(0) {
        label(commands, scenario.epilogue.clone(), 180., 325., 21.);
        if let Some(id) = game.current_ending() {
            let ending = &campaign::endings()[id];
            label(commands, format!("結局　{}", ending.name), 180., 375., 24.);
            for (i, line) in ending.text.iter().enumerate() {
                label(commands, line.clone(), 180., 415. + i as f32 * 25., 18.);
            }
        }
    }
    let action = if game.current_ending().is_some() {
        "[Enter] 結局回顧"
    } else if game.won == Some(0) && game.scenario + 1 < campaign::scenarios().len() {
        "[Enter] 下一關"
    } else {
        "[Enter] 重玩本關"
    };
    panel(commands, 180., 575., 460., 60., "#42654d");
    label(commands, action.into(), 200., 590., 22.);
    panel(commands, 660., 575., 160., 60., "#263d43");
    label(commands, "[Esc] 返回".into(), 675., 590., 19.);
}

fn draw_menu(commands: &mut Commands, game: &Game) {
    let Some(menu) = game.menu else {
        return;
    };
    panel(commands, 0., 0., 960., 720., "#142b29");
    let title = match menu {
        Menu::Campaign => "戰役選關",
        Menu::Save => "選擇存檔欄位",
        Menu::Load => "選擇讀檔欄位",
    };
    label(commands, title.into(), 180., 105., 32.);
    label(
        commands,
        "選擇後再按一次或按 Enter 確認".into(),
        180.,
        158.,
        18.,
    );
    for i in 0..3 {
        let y = 210. + i as f32 * 100.;
        let chosen = game.menu_choice == Some(i);
        panel(
            commands,
            180.,
            y,
            600.,
            90.,
            if chosen { "#42654d" } else { "#263d43" },
        );
        let (name, detail) = match menu {
            Menu::Campaign => {
                let scenario = &campaign::scenarios()[i];
                (
                    scenario.name.clone(),
                    if i <= game.unlocked {
                        format!(
                            "{}　最佳 {}",
                            scenario.description,
                            if game.best_ranks[i] == 0 {
                                "未完成"
                            } else {
                                campaign::grade_name(game.best_ranks[i])
                            }
                        )
                    } else {
                        "尚未解鎖".into()
                    },
                )
            }
            _ => (format!("欄位 {}", i + 1), Game::slot_summary(i)),
        };
        label(
            commands,
            format!("[{}] {}", i + 1, name),
            198.,
            y + 10.,
            23.,
        );
        label(commands, detail, 198., y + 48., 17.);
    }
    panel(commands, 180., 575., 440., 50., "#42654d");
    label(commands, "[Enter] 確認".into(), 198., 586., 20.);
    panel(commands, 660., 575., 160., 50., "#263d43");
    label(commands, "[Esc] 返回".into(), 675., 586., 20.);
}

fn draw(
    mut commands: Commands,
    game: Res<Game>,
    audio: Res<AudioOptions>,
    assets: Res<AssetServer>,
    previous: Query<Entity, With<Board>>,
) {
    if !game.is_changed() && !audio.is_changed() {
        return;
    }
    for entity in &previous {
        commands.entity(entity).despawn();
    }
    let mute_label = if audio.muted {
        "[Q] 音效已關"
    } else {
        "[Q] 音效已開"
    };
    label(
        &mut commands,
        mute_label.into(),
        755.,
        if game.skirmish.is_some() { 22. } else { 72. },
        16.,
    );
    if game.skirmish.is_some() {
        draw_skirmish(&mut commands, &game, &assets);
        return;
    }
    if let Some(arena) = &game.arena {
        draw_arena(&mut commands, arena, &assets);
        return;
    }
    if game.review_open {
        draw_review(&mut commands, &game);
        return;
    }
    if !game.decision_queue.is_empty() {
        draw_decision(&mut commands, &game);
        return;
    }
    if game.journal_open {
        draw_journal(&mut commands, &game);
        return;
    }
    if game.briefing {
        draw_briefing(&mut commands, &game);
        return;
    }
    if game.formation.is_some() {
        draw_formation(&mut commands, &game, &assets);
        return;
    }
    if (game.won.is_some() || game.drawn) && !game.result_dismissed {
        draw_result(&mut commands, &game);
        return;
    }
    if game.menu.is_some() {
        draw_menu(&mut commands, &game);
        return;
    }
    panel(&mut commands, 630., 70., 116., 30., "#263d43");
    label(&mut commands, "[F5] 回顧".into(), 640., 74., 16.);
    label(&mut commands, "三國爭鋒".into(), 72., 20., 26.);
    panel(&mut commands, 185., 20., 125., 40., "#263d43");
    label(&mut commands, "[F2]戰役".into(), 186., 31., 9.);
    label(&mut commands, "[F3]戰況".into(), 228., 31., 9.);
    label(
        &mut commands,
        if game.journal_unread {
            "[F4]戰報*"
        } else {
            "[F4]戰報"
        }
        .into(),
        269.,
        31.,
        9.,
    );
    for (x, title) in [(320., "[V] 存檔"), (400., "[O] 讀檔"), (480., "[P] 補兵")] {
        panel(&mut commands, x, 20., 76., 40., "#263d43");
        label(&mut commands, title.into(), x + 4., 28., 15.);
    }
    label(
        &mut commands,
        format!("[C] {}", game.data.commanders[game.difficulty].name),
        580.,
        28.,
        17.,
    );
    label(&mut commands, "[R] 重新開始".into(), 766., 28., 17.);
    let (income, harvest) = game.income(0);
    label(
        &mut commands,
        format!(
            "{}　第 {} 回合　軍費 {}　糧草 {}　下回合 ＋{}／＋{}",
            campaign::scenarios()[game.scenario].name,
            game.round,
            game.funds[0],
            game.food[0],
            income,
            harvest
        ),
        72.,
        68.,
        16.,
    );
    label(&mut commands, game.production_status(), 72., 90., 12.);
    let board = panel(&mut commands, 70., 106., 820., 484., "#142b29");
    commands.entity(board).insert(GlobalZIndex(-2));
    let reachable = if game.command_mode == Some(CommandMode::Move) || game.command_mode.is_none() {
        game.selected.map(|id| game.reachable(id))
    } else {
        None
    };
    for row in 0..8 {
        for col in 0..12 {
            let pos = (row + game.camera.1) * game.data.width + col + game.camera.0;
            let x = 72. + col as f32 * 68.;
            let y = 108. + row as f32 * 60.;
            let (frame, site) = if game.data.bases.contains(&pos) {
                (4, "主城")
            } else if game.data.cities.contains(&pos) {
                (2, "城池")
            } else if game.data.barracks.contains(&pos) {
                (3, "兵營")
            } else if game.data.forest.contains(&pos) {
                (1, "")
            } else if game.data.water.contains(&pos) {
                (5, "")
            } else {
                (0, "")
            };
            terrain_tile(&mut commands, &assets, frame, x, y);
            let tint = if game.selected.is_some_and(|id| game.units[id].pos == pos) {
                Some(("#61c9ff", 0.35))
            } else if reachable
                .as_ref()
                .is_some_and(|cells| cells[pos] != u16::MAX)
            {
                let enemy = game
                    .units
                    .iter()
                    .any(|unit| unit.pos == pos && unit.side == 1);
                Some((if enemy { "#ef713f" } else { "#66e0ad" }, 0.28))
            } else if game.selected_barracks == Some(pos) {
                Some(("#ffcf64", 0.20))
            } else {
                None
            };
            if let Some((color, alpha)) = tint {
                let tile = panel(&mut commands, x, y, 66., 58., color);
                commands.entity(tile).insert(BackgroundColor(
                    Srgba::hex(color).unwrap().with_alpha(alpha).into(),
                ));
            }
            if pos == game.cursor {
                for (dx, dy, w, h) in [
                    (0., 0., 66., 2.),
                    (0., 56., 66., 2.),
                    (0., 0., 2., 58.),
                    (64., 0., 2., 58.),
                ] {
                    panel(&mut commands, x + dx, y + dy, w, h, "#ffe38a");
                }
            }
            if !site.is_empty() {
                let (owner, color) = match game.owner[pos] {
                    Some(0) => ("蜀", "#164d32"),
                    Some(_) => ("魏", "#193d6c"),
                    None => ("中立", "#69532d"),
                };
                panel(&mut commands, x + 1., y + 1., 64., 14., color);
                label(
                    &mut commands,
                    if matches!(&campaign::scenarios()[game.scenario].objective, campaign::Objective::Hold { sites, .. } | campaign::Objective::Control { sites } if sites.contains(&pos))
                    {
                        format!("目標・{owner}")
                    } else if campaign::scenarios()[game.scenario].missions.iter().enumerate().any(|(i, m)| {
                        game.mission_state[i] == 0 && matches!(&m.condition, campaign::Condition::Control { sites } if sites.contains(&pos))
                    }) {
                        format!("任務・{owner}")
                    } else {
                        format!("{owner}・{site}")
                    },
                    x + 4.,
                    y + 1.,
                    10.,
                );
            }
        }
    }
    for unit in &game.units {
        let vx = unit.visual_pos.x - game.camera.0 as f32;
        let vy = unit.visual_pos.y - game.camera.1 as f32;
        if !(0.0..12.0).contains(&vx) || !(0.0..8.0).contains(&vy) {
            continue;
        }
        let x = 72. + vx * 68.;
        let y = 108. + vy * 60.;
        let frame = if unit.route.is_empty() {
            0
        } else {
            1 + ((unit.walk_clock * 8.) as usize % 2)
        };
        let flip = unit
            .route
            .first()
            .map(|next| next.x < unit.visual_pos.x)
            .unwrap_or(unit.side == 1);
        let gray = unit.moved && unit.route.is_empty();
        let sprite = &game.data.animations[unit.side][unit.kind];
        let gray_sprite;
        let sprite = if gray {
            gray_sprite = gray_sprite_path(sprite);
            &gray_sprite
        } else {
            sprite
        };
        let figure = character(
            &mut commands,
            &assets,
            sprite,
            frame,
            flip,
            x + 3.,
            y - 8.,
            60.,
            Color::WHITE,
        );
        commands.entity(figure).insert(GlobalZIndex(25));
        let badge = panel(
            &mut commands,
            x + 1.,
            y + 47.,
            64.,
            11.,
            if gray {
                "#41464a"
            } else if unit.side == 0 {
                "#163d2c"
            } else {
                "#193348"
            },
        );
        commands.entity(badge).insert(GlobalZIndex(12));
        let name_label = label(
            &mut commands,
            format!(
                "{} {} LV{}",
                if unit.side == 0 { "蜀" } else { "魏" },
                game.character_name(unit.side, unit.kind),
                unit.progress.level
            ),
            x + 3.,
            y + 47.,
            9.,
        );
        commands.entity(name_label).insert(GlobalZIndex(30));
        if unit.side == 1
            && reachable
                .as_ref()
                .is_some_and(|cells| cells[unit.pos] != u16::MAX)
        {
            label(&mut commands, "俯".into(), x + 53., y + 16., 12.);
        }
    }
    if let Some(fire) = &game.map_fire {
        let vx = (fire.pos % game.data.width) as f32 - game.camera.0 as f32;
        let vy = (fire.pos / game.data.width) as f32 - game.camera.1 as f32;
        if (0.0..12.0).contains(&vx) && (0.0..8.0).contains(&vy) {
            flame_effect(
                &mut commands,
                105. + vx * 68.,
                151. + vy * 60.,
                fire.elapsed * 12.,
                1.1,
                35,
            );
        }
    }
    if game.command_mode == Some(CommandMode::Menu) {
        for (i, command) in game.map_commands().into_iter().enumerate() {
            let x = 72. + (i % 3) as f32 * 272.;
            let y = 600. + (i / 3) as f32 * 28.;
            panel(
                &mut commands,
                x,
                y,
                266.,
                26.,
                if i == game.command_index {
                    "#42654d"
                } else {
                    "#263d43"
                },
            );
            label(
                &mut commands,
                format!("[{}] {}", i + 1, command_label(command)),
                x + 8.,
                y + 2.,
                17.,
            );
        }
    } else if matches!(
        game.command_mode,
        Some(
            CommandMode::Move | CommandMode::Attack | CommandMode::Duel | CommandMode::TacticTarget
        )
    ) {
        panel(&mut commands, 72., 600., 816., 56., "#263d43");
        let hint = match game.command_mode {
            Some(CommandMode::Move) => "選擇高亮地格",
            Some(CommandMode::Attack | CommandMode::Duel) => "選擇相鄰敵軍",
            _ => "選擇計謀目標",
        };
        label(
            &mut commands,
            format!("{}　[Enter] 確認　[Esc] 取消", hint),
            82.,
            614.,
            18.,
        );
    } else if game.pending.is_some() {
        for (x, title) in [
            (72., "[A] 普通攻擊"),
            (340., "[D] 單挑"),
            (600., "[Esc] 取消"),
        ] {
            panel(&mut commands, x, 600., 250., 56., "#263d43");
            label(&mut commands, title.into(), x + 8., 614., 18.);
        }
    } else if game.tactics_actor.is_some() {
        for (i, index) in game.available_tactics().into_iter().enumerate() {
            let tactic = &game.data.tactics[index];
            let x = 72. + (i % 5) as f32 * 163.;
            let y = 600. + (i / 5) as f32 * 28.;
            panel(
                &mut commands,
                x,
                y,
                158.,
                26.,
                if game.tactic_choice == Some(index)
                    || (game.command_mode == Some(CommandMode::Tactics) && game.command_index == i)
                {
                    "#42654d"
                } else {
                    "#263d43"
                },
            );
            label(
                &mut commands,
                format!(
                    "[{}] {} MP{} 距離{}",
                    i + 1,
                    tactic.name,
                    tactic.mp,
                    tactic.range
                ),
                x + 4.,
                y + 2.,
                14.,
            );
        }
    } else {
        for (slot, kind) in game.recruitable_kinds().into_iter().enumerate() {
            let unit = &game.data.units[kind];
            panel(
                &mut commands,
                72. + 104. * slot as f32,
                600.,
                100.,
                56.,
                "#263d43",
            );
            label(
                &mut commands,
                format!("[{}] {}", slot + 1, unit.name),
                76. + 104. * slot as f32,
                602.,
                16.,
            );
            label(
                &mut commands,
                format!("軍費 {}／糧草 {}", unit.cost.unwrap_or(0), unit.food_cost),
                76. + 104. * slot as f32,
                628.,
                11.,
            );
        }
        panel(&mut commands, 712., 600., 176., 56., "#3e4e5a");
        label(
            &mut commands,
            if game.won.is_some() || game.drawn {
                if game.won == Some(0) && game.scenario + 1 < campaign::scenarios().len() {
                    "[Enter] 下一關".into()
                } else {
                    "重新開始".into()
                }
            } else {
                "[空白鍵] 結束回合".into()
            },
            720.,
            616.,
            16.,
        );
    }
    for (i, title) in ["←", "→", "↑", "↓"].into_iter().enumerate() {
        let x = 700. + i as f32 * 47.;
        panel(&mut commands, x, 670., 44., 29., "#263d43");
        label(&mut commands, title.into(), x + 12., 670., 18.);
    }
    if game.tactics_actor.is_none() && game.command_mode.is_none() {
        panel(&mut commands, 520., 670., 165., 29., "#263d43");
        label(&mut commands, "[M] 計謀".into(), 530., 670., 16.);
    } else {
        panel(&mut commands, 520., 670., 165., 29., "#263d43");
        label(&mut commands, "[Esc] 取消".into(), 530., 670., 16.);
    }
    let message = if game.tactics_actor.is_some() {
        if game.tactic_choice.is_some() {
            "點選目標部隊　[Esc] 取消".into()
        } else {
            "選擇計謀　[Esc] 取消".into()
        }
    } else if let Some((a, b)) = game.pending {
        format!(
            "[A] 攻擊（預計敵損 {}）　[D] 單挑　[Esc] 取消",
            game.damage(a, b, false)
        )
    } else if game.is_walking() {
        "部隊行軍中".to_string()
    } else if game.message == "蜀軍行動" {
        game.selected
            .map(|id| {
                format!(
                    "{} LV{} EXP {}/100　HP {}　兵力 {}　移動 {}　{}",
                    game.character_name(0, game.units[id].kind),
                    game.units[id].progress.level,
                    game.units[id].progress.exp,
                    game.units[id].hp,
                    game.units[id].soldiers,
                    game.data.units[game.units[id].kind].movement,
                    if game.units[id].moved {
                        "本回合已行動"
                    } else {
                        "點高亮格移動或接敵"
                    }
                )
            })
            .unwrap_or_else(|| {
                let scenario = &campaign::scenarios()[game.scenario];
                let progress = match &scenario.objective {
                    campaign::Objective::Base => String::new(),
                    campaign::Objective::Hold { rounds, .. } => {
                        format!("　維持 {}/{} 回合", game.hold[0], rounds)
                    }
                    campaign::Objective::Control { sites } => {
                        let count = sites.iter().filter(|&&p| game.owner[p] == Some(0)).count();
                        format!("　控制 {}/{}", count, sites.len())
                    }
                };
                format!("[F3] 戰況　{}{}", scenario.objective_text(), progress)
            })
    } else {
        game.message.clone()
    };
    label(&mut commands, message, 72., 662., 14.);
    label(
        &mut commands,
        game.selected
            .map(|id| {
                let u = &game.units[id];
                let a = game.attributes(u.side, u.kind, u.progress.level);
                format!(
                    "武力 {}　智力 {}　攻擊 {}　防禦 {}　謀略 {}/{}　兵力 {}/{}",
                    a.martial,
                    a.intelligence,
                    a.attack,
                    a.defense,
                    u.mp,
                    a.mp,
                    u.soldiers,
                    a.capacity
                )
            })
            .or_else(|| {
                game.inspected
                    .map(|pos| format!("{}　[B] 地形試戰", game.tile_description(pos)))
            })
            .unwrap_or_else(|| "點地格查看效果　[B] 地形試戰".into()),
        72.,
        689.,
        12.,
    );
}

fn panel(commands: &mut Commands, x: f32, y: f32, w: f32, h: f32, color: &str) -> Entity {
    commands
        .spawn((
            Board,
            GlobalZIndex(0),
            BackgroundColor(
                Srgba::hex(color)
                    .unwrap()
                    .with_alpha(if color == "#192d41" { 0.35 } else { 1.0 })
                    .into(),
            ),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Vw(x / 9.6),
                top: Val::Vh(y / 7.2),
                width: Val::Vw(w / 9.6),
                height: Val::Vh(h / 7.2),
                ..default()
            },
        ))
        .id()
}

fn terrain_tile(commands: &mut Commands, assets: &AssetServer, frame: usize, x: f32, y: f32) {
    let mut image = ImageNode::new(assets.load("art/terrain.png"));
    let origin = Vec2::new((frame % 3) as f32 * 512., (frame / 3) as f32 * 512.);
    image.rect = Some(Rect::from_corners(origin, origin + Vec2::splat(512.)));
    commands.spawn((
        Board,
        GlobalZIndex(-1),
        image,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Vw(x / 9.6),
            top: Val::Vh(y / 7.2),
            width: Val::Vw(66. / 9.6),
            height: Val::Vh(58. / 7.2),
            ..default()
        },
    ));
}

fn scenery(
    commands: &mut Commands,
    assets: &AssetServer,
    path: &str,
    crop: Rect,
    bounds: Rect,
    z: i32,
) {
    let mut image = ImageNode::new(assets.load(path.to_string()));
    image.rect = Some(crop);
    commands.spawn((
        Board,
        GlobalZIndex(z),
        image,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Vw((72. + bounds.min.x) / 9.6),
            top: Val::Vh((104. + bounds.min.y) / 7.2),
            width: Val::Vw(bounds.width() / 9.6),
            height: Val::Vh(bounds.height() / 7.2),
            ..default()
        },
    ));
}

fn battlefield_scenery(commands: &mut Commands, assets: &AssetServer, arena: &battle::Arena) {
    let frame = arena.layout.background;
    let atlas_frame = if frame >= 4 { frame - 4 } else { frame };
    let origin = Vec2::new(
        (atlas_frame % 2) as f32 * 768.,
        (atlas_frame / 2) as f32 * 512.,
    );
    scenery(
        commands,
        assets,
        if frame >= 4 {
            "art/battlefields-expanded.png"
        } else {
            "art/battlefields.png"
        },
        Rect::from_corners(origin, origin + Vec2::new(768., 512.)),
        Rect::new(0., 0., battle::WIDTH, battle::HEIGHT),
        -2,
    );
    let crops = [
        Rect::new(0., 130., 512., 405.),
        Rect::new(512., 0., 1024., 490.),
        Rect::new(1024., 190., 1536., 360.),
        Rect::new(0., 650., 512., 875.),
        Rect::new(512., 660., 1024., 860.),
        Rect::new(1050., 545., 1515., 955.),
        Rect::new(12., 190., 512., 410.),
        Rect::new(580., 80., 960., 450.),
        Rect::new(1060., 70., 1500., 455.),
        Rect::new(10., 650., 510., 875.),
        Rect::new(520., 665., 1020., 865.),
        Rect::new(1040., 630., 1530., 900.),
    ];
    for decoration in &arena.layout.decorations {
        scenery(
            commands,
            assets,
            "art/battle-props-expanded.png",
            crops[decoration.sprite],
            decoration.bounds(),
            -1,
        );
    }
    for obstacle in &arena.layout.obstacles {
        let mut bounds = obstacle.bounds();
        if obstacle.sprite == 1 {
            // Canopy rises above the solid trunk; fighters always render above it.
            bounds.min.y -= 62.;
            bounds.min.x -= 10.;
            bounds.max.x += 10.;
        }
        scenery(
            commands,
            assets,
            if obstacle.sprite >= 6 {
                "art/battle-props-expanded.png"
            } else {
                "art/battle-obstacles.png"
            },
            crops[obstacle.sprite],
            bounds,
            1,
        );
        if obstacle.breakable {
            let remaining = arena
                .combat
                .obstacle_ultimate_hits
                .saturating_sub(obstacle.hits);
            let solid = obstacle.bounds();
            let width = 32. * remaining as f32 / arena.combat.obstacle_ultimate_hits as f32;
            effect(
                commands,
                72. + solid.center().x - 16.,
                104. + solid.max.y + 3.,
                32.,
                3.,
                "#4d4031",
            );
            effect(
                commands,
                72. + solid.center().x - 16.,
                104. + solid.max.y + 3.,
                width,
                3.,
                "#e5bb69",
            );
            label(
                commands,
                format!("{}／{}", remaining, arena.combat.obstacle_ultimate_hits),
                72. + solid.center().x - 12.,
                104. + solid.max.y + 6.,
                9.,
            );
        }
    }
}

fn character(
    commands: &mut Commands,
    assets: &AssetServer,
    path: &str,
    frame: usize,
    flip: bool,
    x: f32,
    y: f32,
    size: f32,
    tint: Color,
) -> Entity {
    let mut image = ImageNode::new(assets.load(path.to_string()));
    let cell = Vec2::new((frame % 3) as f32 * 512., (frame / 3) as f32 * 512.);
    image.rect = Some(Rect::from_corners(cell, cell + Vec2::splat(512.)));
    image.flip_x = flip;
    image.color = tint;
    commands
        .spawn((
            Board,
            GlobalZIndex(5),
            image,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Vw(x / 9.6),
                top: Val::Vh(y / 7.2),
                width: Val::Vw(size / 9.6),
                height: Val::Vh(size / 7.2),
                ..default()
            },
        ))
        .id()
}

fn effect(commands: &mut Commands, x: f32, y: f32, w: f32, h: f32, color: &str) {
    let entity = panel(commands, x, y, w, h, color);
    commands.entity(entity).insert(GlobalZIndex(10));
}

fn flame_effect(commands: &mut Commands, x: f32, bottom: f32, time: f32, scale: f32, z: i32) {
    let mut flame = |dx: f32, dy: f32, w: f32, h: f32, color: &str| {
        let tile = panel(
            commands,
            x + dx * scale,
            bottom + dy * scale,
            w * scale,
            h * scale,
            color,
        );
        commands.entity(tile).insert(GlobalZIndex(z));
    };
    for i in 0..5 {
        let dx = (i as f32 - 2.) * 8.;
        let flicker = (time * 1.7 + i as f32 * 2.1).sin();
        let height = 23. + 9. * flicker + if i == 2 { 9. } else { 0. };
        flame(dx - 5., -8., 11., 8., "#c34b20");
        flame(dx - 4., -height * 0.65, 8., height * 0.65 - 6., "#f07722");
        flame(dx + flicker * 3. - 2., -height, 4., height * 0.4, "#ff9c31");
        flame(dx - 2., -15., 5., 13., "#ffe18a");
    }
    for i in 0..5 {
        let rise = (time * 0.12 + i as f32 * 0.19).fract();
        flame(
            (i as f32 - 2.) * 8. + (time + i as f32).sin() * 4.,
            -28. - rise * 28.,
            3.,
            3.,
            "#ffb34f",
        );
    }
}

fn draw_arena(commands: &mut Commands, arena: &battle::Arena, assets: &AssetServer) {
    let blue = &arena.fighters[0];
    let red = &arena.fighters[1];
    label(
        commands,
        format!("{}・{}單挑", arena.scene.title(), arena.mode.title()),
        72.,
        20.,
        25.,
    );
    label(
        commands,
        format!("蜀・{}　體力 {}/{}", blue.name, blue.hp, blue.max_hp),
        72.,
        58.,
        17.,
    );
    label(
        commands,
        format!("光波／{}", blue.weapon_name),
        72.,
        82.,
        13.,
    );
    label(
        commands,
        format!("{:02} 秒", arena.seconds.ceil() as u32),
        445.,
        58.,
        24.,
    );
    label(
        commands,
        format!("魏・{}　體力 {}/{}", red.name, red.hp, red.max_hp),
        608.,
        28.,
        17.,
    );
    label(commands, red.weapon_name.clone(), 608., 53., 13.);
    if let Some(fighter) = arena
        .fighters
        .iter()
        .find(|fighter| fighter.defense_percent > 0)
    {
        label(
            commands,
            format!("{}守森林，減傷 {}％", fighter.name, fighter.defense_percent),
            475.,
            82.,
            12.,
        );
    }
    battlefield_scenery(commands, assets, arena);
    label(
        commands,
        if arena.scene == battle::Scene::River {
            "淺灘減速・木橋正常移動・炸藥爆三格，雙方扣半血"
        } else {
            "光波受掩體阻擋・滿氣五次破障・炸藥爆三格，雙方扣半血"
        }
        .into(),
        72.,
        554.,
        10.,
    );
    label(
        commands,
        format!("{}｜CPU：{}", arena.ai_profile.name, arena.cpu_status()),
        300.,
        82.,
        9.,
    );
    for barrel in arena.barrels.iter().filter(|barrel| barrel.active) {
        scenery(
            commands,
            assets,
            "art/powder-barrel.png",
            Rect::new(0., 0., 1254., 1254.),
            Rect::new(
                barrel.pos.x - 25.,
                barrel.pos.y - 48.,
                barrel.pos.x + 25.,
                barrel.pos.y + 16.,
            ),
            3,
        );
        label(
            commands,
            "炸藥".into(),
            72. + barrel.pos.x - 12.,
            104. + barrel.pos.y + 15.,
            10.,
        );
        if arena.fighters[0].pos.distance(barrel.pos) <= arena.explosion_radius() {
            for i in 0..28 {
                let point = Vec2::new(72., 104.)
                    + barrel.pos
                    + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 28.)
                        * arena.explosion_radius();
                let entity = panel(commands, point.x, point.y, 3., 3., "#e99463");
                commands
                    .entity(entity)
                    .insert((GlobalZIndex(2), BorderRadius::MAX));
            }
        }
    }
    for pickup in &arena.pickups {
        let x = 72. + pickup.pos.x;
        let y = 104. + pickup.pos.y;
        panel(commands, x - 12., y - 12., 24., 24., "#805e2f");
        label(commands, pickup.kind.marker().into(), x - 8., y - 12., 17.);
    }
    for (side, fighter) in arena.fighters.iter().enumerate() {
        let x = 72. + fighter.pos.x;
        let y = 104. + fighter.pos.y;
        let flash = fighter.flash > 0.;
        character(
            commands,
            assets,
            &fighter.sprite,
            fighter.animation_frame(),
            fighter.facing.x < 0.,
            x - 50.,
            y - 85.,
            100.,
            if flash {
                Color::srgba(1., 0.65, 0.6, 1.)
            } else {
                Color::WHITE
            },
        );
        let team_color = if side == 0 { "#67d5a0" } else { "#7aa7ff" };
        effect(commands, x - 18., y + 16., 36., 3., team_color);
        if fighter.attack_left > 0. && fighter.attack_left <= 0.22 {
            let progress = (0.22 - fighter.attack_left) / 0.22;
            let facing_angle = fighter.facing.y.atan2(fighter.facing.x);
            for index in 0..11 {
                let theta = facing_angle - 1.2 + progress * 1.4 + index as f32 * 0.12;
                let ray = Vec2::from_angle(theta);
                let edge = Vec2::new(x, y - 8.) + ray * 47.;
                effect(commands, edge.x, edge.y, 6., 5., "#fff0bb");
                let inside = Vec2::new(x, y - 8.) + ray * 39.;
                effect(commands, inside.x, inside.y, 4., 3., "#d6a563");
            }
        }
        if fighter.charge > 0. {
            panel(commands, x - 30., y - 104., 60., 5., "#26364a");
            effect(
                commands,
                x - 30.,
                y - 104.,
                60. * fighter.charge / arena.combat.charge_seconds,
                5.,
                "#67efd5",
            );
            for i in 0..10 {
                let point = Vec2::new(x, y - 8.)
                    + Vec2::from_angle(i as f32 * 0.628 + arena.seconds * 5.)
                        * (20. + fighter.charge * 16.);
                effect(commands, point.x, point.y, 4., 4., "#bffff0");
            }
        }
        if flash {
            let radius = 9. + (0.28 - fighter.flash) * 100.;
            for angle in 0..6 {
                let point = Vec2::new(x, y - 12.) + Vec2::from_angle(angle as f32 * 1.047) * radius;
                effect(commands, point.x, point.y, 7., 3., "#ffdc8f");
            }
            label(commands, "受擊".into(), x - 18., y - 100., 14.);
        }
        if fighter.bow_left > 0. {
            let tip = Vec2::new(x, y - 6.) + fighter.facing * 27.;
            effect(commands, tip.x - 4., tip.y - 4., 8., 8., "#f7df94");
        }
    }
    for shot in &arena.shots {
        if shot.melee {
            continue;
        }
        let direction = shot.direction();
        let perpendicular = Vec2::new(-direction.y, direction.x);
        let origin = Vec2::new(72., 104.) + shot.pos;
        for i in -12i32..=12 {
            let t = i as f32 / 12.;
            let (forward, sideways) = match shot.shape {
                5 => (20. * (1. - t.abs() * 0.5), t * 23.),
                6 => (28. * (1. - t.abs()), t * 5.),
                1 => (12. * (1. - t * t), t * 23.),
                3 => (16. * (1. - t * t).sqrt(), t * 17.),
                4 => (t * 28., (t * 7.).sin() * 10.),
                2 => (
                    if i.abs() < 4 {
                        24. - t.abs() * 20.
                    } else {
                        8. - t.abs() * 10.
                    },
                    t * 17.,
                ),
                _ => (28. * (1. - t.abs()), t * 10.),
            };
            let point = origin + (direction * forward + perpendicular * sideways) * shot.scale;
            effect(
                commands,
                point.x,
                point.y,
                5. * shot.scale,
                5. * shot.scale,
                if i.abs() < 4 {
                    "#fff6d9"
                } else if shot.side == 0 {
                    "#67efd5"
                } else {
                    "#92bbff"
                },
            );
        }
    }
    for impact in &arena.impacts {
        let radius = (1. - impact.left / 0.28) * 36. * impact.scale;
        for i in 0..12 {
            let point = Vec2::new(72., 104.)
                + impact.pos
                + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.) * radius;
            effect(commands, point.x, point.y, 6., 4., "#fff0a0");
        }
    }
    for blast in &arena.blasts {
        let progress = 1. - blast.left / 0.65;
        let center = Vec2::new(72., 104.) + blast.pos;
        let radius = blast.radius * (0.2 + progress * 0.8);
        for i in 0..40 {
            let point = center + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 40.) * radius;
            let size = 5. + (1. - progress) * 13.;
            let entity = panel(
                commands,
                point.x - size / 2.,
                point.y - size / 2.,
                size,
                size,
                "#ffb245",
            );
            commands.entity(entity).insert((
                GlobalZIndex(12),
                BorderRadius::MAX,
                BackgroundColor(Color::srgba(1., 0.35 + progress * 0.5, 0.08, 1. - progress)),
            ));
        }
        let core = (1. - progress) * 70.;
        let entity = panel(
            commands,
            center.x - core / 2.,
            center.y - core / 2.,
            core,
            core,
            "#fff2b0",
        );
        commands
            .entity(entity)
            .insert((GlobalZIndex(13), BorderRadius::MAX));
        label(
            commands,
            "爆炸・三格範圍".into(),
            center.x - 45.,
            center.y - blast.radius - 15.,
            13.,
        );
    }
    if arena.practice {
        panel(commands, 375., 570., 215., 110., "#304c47");
        label(commands, "[Esc] 返回地圖".into(), 395., 608., 18.);
    }
    for (x, width) in [(72., 288.), (620., 124.), (764., 124.)] {
        panel(commands, x, 570., width, 110., "#2b4358");
    }
    label(commands, "八方向移動與瞄準".into(), 96., 608., 20.);
    label(commands, "J 光波｜L 儲氣".into(), 625., 608., 13.);
    label(commands, "[K] 揮砍".into(), 779., 590., 19.);
    label(commands, blue.weapon_name.clone(), 772., 625., 12.);
    label(
        commands,
        if let Some(hp) = arena.result {
            if hp.contains(&0) {
                "單挑結束，正帶著剩餘體力返回戰棋地圖".into()
            } else {
                "時間到，雙方保留體力返回原位".into()
            }
        } else {
            "WASD 八方向移動與瞄準　J 光波　K 揮砍　按住 L 儲氣，放開發射".into()
        },
        72.,
        688.,
        16.,
    );
}

fn sound_effects(
    mut commands: Commands,
    game: Res<Game>,
    audio: Res<AudioOptions>,
    assets: Res<AssetServer>,
    mut previous: Local<[u64; 4]>,
    mut battle_sound: Local<(Option<usize>, bool)>,
) {
    if let Some(s) = &game.skirmish {
        if let Some(event) = s.current_event() {
            let index = s.event_index();
            let hit = s.playback_time % Skirmish::EVENT_SECONDS >= 0.4;
            if battle_sound.0 != Some(index) {
                *battle_sound = (Some(index), false);
                if !audio.muted && !event.action.friendly() {
                    let path = if event.action.name() == "火計" {
                        "audio/shot.wav"
                    } else {
                        "audio/slash.wav"
                    };
                    commands.spawn((
                        AudioPlayer::new(assets.load(path)),
                        PlaybackSettings::DESPAWN,
                    ));
                }
            }
            if hit && !battle_sound.1 {
                battle_sound.1 = true;
                if !audio.muted && !event.action.friendly() {
                    commands.spawn((
                        AudioPlayer::new(assets.load("audio/hit.wav")),
                        PlaybackSettings::DESPAWN,
                    ));
                }
            }
        } else {
            *battle_sound = (None, false);
        }
    } else {
        *battle_sound = (None, false);
    }
    if let Some(arena) = &game.arena {
        if !audio.muted {
            for (index, path) in [
                "audio/shot.wav",
                "audio/slash.wav",
                "audio/hit.wav",
                "audio/explosion.wav",
            ]
            .into_iter()
            .enumerate()
            {
                if arena.sound_events[index] > previous[index] {
                    commands.spawn((
                        AudioPlayer::new(assets.load(path)),
                        PlaybackSettings::DESPAWN,
                    ));
                }
            }
        }
        *previous = arena.sound_events;
    } else {
        *previous = [0; 4];
    }
}
