use bevy::prelude::*;
use serde::Deserialize;
#[path = "battle_ai.rs"]
mod ai;

pub const WIDTH: f32 = 816.;
pub const HEIGHT: f32 = 450.;
const RADIUS: f32 = 15.;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Overhead,
}
impl Mode {
    pub fn title(self) -> &'static str {
        "俯視八方向"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scene {
    Plains,
    Forest,
    City,
    Barracks,
    Capital,
    River,
}
impl Scene {
    pub fn title(self) -> &'static str {
        match self {
            Self::Plains => "平地",
            Self::Forest => "森林",
            Self::City => "城池",
            Self::Barracks => "兵營",
            Self::Capital => "主城",
            Self::River => "河川",
        }
    }
}

#[derive(Clone, Deserialize)]
pub struct Obstacle {
    pub rect: [f32; 4],
    pub sprite: usize,
    #[serde(default)]
    pub breakable: bool,
    #[serde(skip)]
    pub hits: u8,
}
impl Obstacle {
    pub fn bounds(&self) -> Rect {
        Rect::new(self.rect[0], self.rect[1], self.rect[2], self.rect[3])
    }
}
#[derive(Clone, Deserialize)]
pub struct SlowZone {
    pub rect: [f32; 4],
    pub factor: f32,
}
#[derive(Clone, Deserialize)]
pub struct Layout {
    pub background: usize,
    pub obstacles: Vec<Obstacle>,
    #[serde(default)]
    pub decorations: Vec<Obstacle>,
    #[serde(default)]
    pub slow_zones: Vec<SlowZone>,
    #[serde(default)]
    barrels: Vec<[f32; 2]>,
    pickups: [[f32; 2]; 4],
    spawns: [[f32; 2]; 2],
}
impl Layout {
    fn load(scene: Scene, _mode: Mode) -> Self {
        let mut data: std::collections::HashMap<Scene, Layout> =
            serde_json::from_str(include_str!("../assets/battlefields.json"))
                .expect("Invalid battlefields.json");
        data.remove(&scene).expect("Missing battlefield")
    }
}

#[derive(Clone, Copy, Deserialize)]
pub struct Weapon {
    damage: u32,
    cooldown: f32,
    speed: f32,
    range: f32,
}

#[derive(Deserialize)]
pub struct Rules {
    ai_difficulties: Vec<AiProfile>,
    combat: CombatRules,
    seconds: f32,
    pub weapons: Vec<[Weapon; 2]>,
    items: [ItemKind; 4],
}

impl Rules {
    pub fn load() -> Self {
        serde_json::from_str(include_str!("../assets/weapons.json")).expect("Invalid weapons.json")
    }
}

#[derive(Clone, Deserialize)]
pub struct AiProfile {
    pub name: String,
    speed: f32,
    reaction: f32,
    horizon: f32,
    dodge_interval: f32,
    fire_delay: f32,
    aim_lead: f32,
    charge_duty: f32,
    barrel_caution: f32,
    replan_seconds: f32,
    use_cover: bool,
    use_barrels: bool,
    proactive_barrels: bool,
    attack_while_dodging: bool,
}

#[derive(Clone, Copy, Deserialize)]
pub struct CombatRules {
    pub charge_seconds: f32,
    pub ultimate_scale: f32,
    melee_stun: f32,
    wave_stun: f32,
    melee_knockback: f32,
    wave_knockback: f32,
    pub obstacle_ultimate_hits: u8,
    pub battle_grid: f32,
    pub explosion_tiles: f32,
    explosion_damage_percent: u32,
    barrel_radius: f32,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ItemKind {
    Repair { hp: u32 },
    Boost { seconds: f32 },
    Clock { seconds: f32 },
    Stun { seconds: f32 },
}

impl ItemKind {
    pub fn marker(self) -> &'static str {
        match self {
            Self::Repair { .. } => "藥",
            Self::Boost { .. } => "速",
            Self::Clock { .. } => "時",
            Self::Stun { .. } => "麻",
        }
    }
}

pub struct Pickup {
    pub pos: Vec2,
    pub kind: ItemKind,
}

#[derive(Default, Clone, Copy)]
pub struct Controls {
    pub direction: Vec2,
    pub fire: [bool; 2],
    pub charge: bool,
}

pub struct Fighter {
    pub name: String,
    pub weapon_name: String,
    pub sprite: String,
    pub defense_percent: u32,
    pub pos: Vec2,
    pub hp: u32,
    pub max_hp: u32,
    pub kind: usize,
    pub moving: bool,
    pub flash: f32,
    pub facing: Vec2,
    pub walk_clock: f32,
    pub attack_left: f32,
    pub bow_left: f32,
    pending_strike: bool,
    pub charge: f32,
    knockback: Vec2,
    weapons: [Weapon; 2],
    cooldown: [f32; 2],
    boost: f32,
    stun: f32,
}

pub struct Shot {
    pub pos: Vec2,
    pub side: usize,
    pub melee: bool,
    pub scale: f32,
    pub ultimate: bool,
    pub shape: u8,
    velocity: Vec2,
    left: f32,
    damage: u32,
}

impl Fighter {
    pub fn animation_frame(&self) -> usize {
        if self.flash > 0. || self.hp == 0 {
            5
        } else if self.attack_left > 0.22 {
            3
        } else if self.attack_left > 0. {
            4
        } else if self.moving {
            1 + ((self.walk_clock * 8.) as usize % 2)
        } else {
            0
        }
    }

    pub fn wave_shape(&self) -> u8 {
        if self.weapon_name.contains("扇") {
            5
        } else if self.weapon_name.contains("劍") {
            6
        } else if self.weapon_name.contains("錘") {
            3
        } else if self.weapon_name.contains("蛇") {
            4
        } else if self.weapon_name.contains("戟") {
            2
        } else if self.weapon_name.contains("刀") || self.weapon_name.contains("斧") {
            1
        } else {
            0
        }
    }

    fn projectile(&self, side: usize, index: usize) -> Shot {
        let weapon = self.weapons[index];
        Shot {
            pos: self.pos + self.facing * RADIUS,
            side,
            melee: index == 1,
            scale: 1.,
            ultimate: false,
            shape: self.wave_shape(),
            velocity: self.facing * weapon.speed,
            left: weapon.range,
            damage: weapon.damage,
        }
    }
}

impl Shot {
    pub fn direction(&self) -> Vec2 {
        self.velocity.normalize_or_zero()
    }
}

pub struct Impact {
    pub pos: Vec2,
    pub left: f32,
    pub scale: f32,
}

pub struct Barrel {
    pub pos: Vec2,
    pub active: bool,
}
pub struct Blast {
    pub pos: Vec2,
    pub left: f32,
    pub radius: f32,
}

pub struct Arena {
    pub barrels: Vec<Barrel>,
    pub blasts: Vec<Blast>,
    brain: ai::Brain,
    pub impacts: Vec<Impact>,
    pub combat: CombatRules,
    pub ai_profile: AiProfile,
    pub mode: Mode,
    pub scene: Scene,
    pub practice: bool,
    pub layout: Layout,
    pub fighters: [Fighter; 2],
    pub shots: Vec<Shot>,
    pub seconds: f32,
    pub terrain: Vec<Rect>,
    pub pickups: Vec<Pickup>,
    pub result: Option<[u32; 2]>,
    pub sound_events: [u64; 4],
    finish_delay: f32,
}

impl Arena {
    pub fn new(
        scene: Scene,
        mode: Mode,
        health: [(u32, u32); 2],
        weapons: [[Weapon; 2]; 2],
        rules: &Rules,
    ) -> Self {
        let layout = Layout::load(scene, mode);
        let terrain = layout.obstacles.iter().map(Obstacle::bounds).collect();
        Self {
            mode,
            scene,
            barrels: layout
                .barrels
                .iter()
                .map(|p| Barrel {
                    pos: Vec2::from_array(*p),
                    active: true,
                })
                .collect(),
            blasts: Vec::new(),
            brain: ai::Brain::default(),
            practice: false,
            layout: layout.clone(),
            combat: rules.combat,
            ai_profile: rules.ai_difficulties[2].clone(),
            terrain,
            pickups: rules
                .items
                .into_iter()
                .zip(layout.pickups.map(Vec2::from_array))
                .map(|(kind, pos)| Pickup { kind, pos })
                .collect(),
            seconds: rules.seconds,
            shots: Vec::new(),
            impacts: Vec::new(),
            result: None,
            sound_events: [0; 4],
            finish_delay: 0.8,
            fighters: std::array::from_fn(|side| Fighter {
                name: String::new(),
                weapon_name: String::new(),
                sprite: String::new(),
                defense_percent: 0,
                pos: Vec2::from_array(layout.spawns[side]),
                hp: health[side].0,
                kind: 0,
                max_hp: health[side].1,
                moving: false,
                flash: 0.,
                walk_clock: 0.,
                attack_left: 0.,
                bow_left: 0.,
                pending_strike: false,
                charge: 0.,
                knockback: Vec2::ZERO,
                facing: Vec2::new(if side == 0 { 1. } else { -1. }, 0.),
                weapons: weapons[side],
                cooldown: [0.; 2],
                boost: 0.,
                stun: 0.,
            }),
        }
    }

    pub fn set_difficulty(&mut self, level: usize, rules: &Rules) {
        self.ai_profile = rules.ai_difficulties[level.min(rules.ai_difficulties.len() - 1)].clone();
        self.brain = ai::Brain::default();
    }

    pub fn explosion_radius(&self) -> f32 {
        self.combat.battle_grid * self.combat.explosion_tiles
    }
    fn detonate(&mut self, index: usize) {
        let mut pending = vec![index];
        while let Some(index) = pending.pop() {
            if !self.barrels[index].active {
                continue;
            }
            self.barrels[index].active = false;
            let center = self.barrels[index].pos;
            let radius = self.explosion_radius();
            self.blasts.push(Blast {
                pos: center,
                left: 0.65,
                radius,
            });
            for (other, barrel) in self.barrels.iter().enumerate() {
                if barrel.active && barrel.pos.distance(center) <= radius {
                    pending.push(other);
                }
            }
            for fighter in &mut self.fighters {
                if fighter.hp > 0 && fighter.pos.distance(center) <= radius {
                    let damage = fighter
                        .max_hp
                        .saturating_mul(self.combat.explosion_damage_percent)
                        .div_ceil(100);
                    fighter.hp = fighter.hp.saturating_sub(damage);
                    fighter.flash = 0.28;
                    fighter.stun = 0.45;
                    fighter.charge = 0.;
                    fighter.attack_left = 0.;
                    fighter.pending_strike = false;
                    fighter.knockback = (fighter.pos - center).normalize_or_zero() * 400.;
                }
            }
            self.sound_events[3] += 1;
            self.brain.timer = 0.;
        }
    }

    pub fn tick(&mut self, dt: f32, player: Controls) -> Option<[u32; 2]> {
        for impact in &mut self.impacts {
            impact.left -= dt;
        }
        self.impacts.retain(|impact| impact.left > 0.);
        for blast in &mut self.blasts {
            blast.left -= dt;
        }
        self.blasts.retain(|blast| blast.left > 0.);
        if let Some(result) = self.result {
            self.finish_delay -= dt;
            return (self.finish_delay <= 0.).then_some(result);
        }
        self.seconds = (self.seconds - dt).max(0.);
        let cpu = self.cpu_controls(dt);
        let cpu_aim = self.brain.aim;
        for (side, controls) in [player, cpu].into_iter().enumerate() {
            let f = &mut self.fighters[side];
            let previous_pos = f.pos;
            f.flash = (f.flash - dt).max(0.);
            f.attack_left = (f.attack_left - dt).max(0.);
            f.bow_left = (f.bow_left - dt).max(0.);
            f.boost = (f.boost - dt).max(0.);
            f.stun = (f.stun - dt).max(0.);
            if f.stun > 0. {
                f.pending_strike = false;
                f.attack_left = 0.;
                f.charge = 0.;
            }
            let controls = if f.stun > 0. {
                Controls::default()
            } else {
                controls
            };
            let water_factor = self
                .layout
                .slow_zones
                .iter()
                .filter(|zone| {
                    Rect::new(zone.rect[0], zone.rect[1], zone.rect[2], zone.rect[3])
                        .contains(f.pos)
                })
                .map(|zone| zone.factor)
                .fold(1.0_f32, f32::min);
            let speed_factor = (if f.boost > 0. { 1.4 } else { 1.0 }) * water_factor;
            for cooldown in &mut f.cooldown {
                *cooldown = (*cooldown - dt).max(0.);
            }
            {
                let movement = if side == 0 {
                    controls.direction.normalize_or_zero()
                } else {
                    controls.direction.clamp_length_max(1.)
                };
                if movement != Vec2::ZERO {
                    f.facing = movement;
                }
                let step = (movement
                    * (if side == 0 {
                        220.
                    } else {
                        self.ai_profile.speed
                    })
                    * speed_factor
                    + f.knockback)
                    * dt;
                for axis in [Vec2::new(step.x, 0.), Vec2::new(0., step.y)] {
                    let next = (f.pos + axis).clamp(
                        Vec2::splat(RADIUS),
                        Vec2::new(WIDTH, HEIGHT) - Vec2::splat(RADIUS),
                    );
                    if !self
                        .terrain
                        .iter()
                        .any(|wall| wall.inflate(RADIUS).contains(next))
                        && !self.barrels.iter().any(|barrel| {
                            barrel.active
                                && barrel.pos.distance(next) < RADIUS + self.combat.barrel_radius
                        })
                    {
                        f.pos = next;
                    }
                }
                if side == 1 && cpu_aim != Vec2::ZERO {
                    f.facing = cpu_aim;
                }
            }
            f.knockback *= (-10. * dt).exp();
            if controls.charge && f.cooldown[0] <= 0. {
                f.charge = (f.charge + dt).min(self.combat.charge_seconds);
            } else if f.charge > 0. {
                let mut wave = f.projectile(side, 0);
                wave.ultimate = f.charge >= self.combat.charge_seconds - 0.001;
                wave.scale = if wave.ultimate {
                    self.combat.ultimate_scale
                } else {
                    1. + f.charge / self.combat.charge_seconds
                };
                wave.damage = (wave.damage as f32 * wave.scale).round() as u32;
                self.shots.push(wave);
                self.sound_events[0] += 1;
                f.cooldown[0] = f.weapons[0].cooldown * 2.
                    + if side == 1 {
                        self.ai_profile.fire_delay
                    } else {
                        0.
                    };
                f.charge = 0.;
            }
            f.moving = f.pos.distance_squared(previous_pos) > 0.001;
            if f.moving {
                f.walk_clock += dt * speed_factor;
            }
            if f.pending_strike && f.attack_left <= 0.22 {
                self.shots.push(f.projectile(side, 1));
                f.pending_strike = false;
            }
            for (index, pressed) in controls.fire.into_iter().enumerate() {
                if !pressed || f.cooldown[index] > 0. || controls.charge {
                    continue;
                }
                let weapon = f.weapons[index];
                f.cooldown[index] = weapon.cooldown
                    + if side == 1 {
                        self.ai_profile.fire_delay
                    } else {
                        0.
                    };
                self.sound_events[index] += 1;
                if index == 1 {
                    f.attack_left = 0.34;
                    f.pending_strike = true;
                } else {
                    f.bow_left = 0.18;
                    self.shots.push(f.projectile(side, 0));
                }
            }
        }
        let mut detonations = Vec::new();
        for shot in &mut self.shots {
            if shot.melee {
                let origin = self.fighters[shot.side].pos;
                if let Some(index) = self.barrels.iter().position(|barrel| {
                    barrel.active
                        && barrel.pos.distance(origin) <= shot.left + self.combat.barrel_radius
                        && (barrel.pos - origin)
                            .normalize_or_zero()
                            .dot(shot.direction())
                            >= 0.35
                        && !self
                            .terrain
                            .iter()
                            .any(|wall| ai::segment_rect(origin, barrel.pos, *wall).is_some())
                }) {
                    detonations.push(index);
                    shot.left = 0.;
                    continue;
                }
                let target = &mut self.fighters[1 - shot.side];
                let offset = target.pos - origin;
                let facing = shot.direction();
                if offset.length() <= shot.left + RADIUS
                    && offset.normalize_or_zero().dot(facing) >= 0.35
                    && !(1..=12).any(|step| {
                        self.terrain
                            .iter()
                            .any(|wall| wall.contains(origin + offset * (step as f32 / 12.)))
                    })
                {
                    target.hp = target.hp.saturating_sub(
                        shot.damage
                            .saturating_mul(100 - target.defense_percent)
                            .div_ceil(100),
                    );
                    target.flash = 0.28;
                    target.stun = self.combat.melee_stun;
                    target.knockback = facing * self.combat.melee_knockback;
                    self.impacts.push(Impact {
                        pos: target.pos,
                        left: 0.28,
                        scale: 1.3,
                    });
                    self.sound_events[2] += 1;
                }
                shot.left = 0.;
                continue;
            }
            let travel = (shot.velocity.length() * dt).min(shot.left);
            let steps = (travel / 6.).ceil().max(1.) as u32;
            for _ in 0..steps {
                shot.pos += shot.velocity.normalize() * travel / steps as f32;
                if shot.pos.x < 0. || shot.pos.y < 0. || shot.pos.x > WIDTH || shot.pos.y > HEIGHT {
                    shot.left = 0.;
                    break;
                }
                if let Some(index) = self
                    .terrain
                    .iter()
                    .position(|wall| wall.inflate(9. * shot.scale).contains(shot.pos))
                {
                    let obstacle = &mut self.layout.obstacles[index];
                    if shot.ultimate && obstacle.breakable {
                        obstacle.hits += 1;
                        if obstacle.hits >= self.combat.obstacle_ultimate_hits {
                            let center = self.terrain[index].center();
                            self.layout.obstacles.remove(index);
                            self.terrain.remove(index);
                            self.brain.timer = 0.;
                            self.impacts.push(Impact {
                                pos: center,
                                left: 0.28,
                                scale: 2.5,
                            });
                        }
                    }
                    self.impacts.push(Impact {
                        pos: shot.pos,
                        left: 0.28,
                        scale: shot.scale,
                    });
                    self.sound_events[2] += 1;
                    shot.left = 0.;
                    break;
                }
                if let Some(index) = self.barrels.iter().position(|barrel| {
                    barrel.active
                        && barrel.pos.distance(shot.pos)
                            <= self.combat.barrel_radius + 9. * shot.scale
                }) {
                    detonations.push(index);
                    shot.left = 0.;
                    break;
                }
                let target = &mut self.fighters[1 - shot.side];
                if target.pos.distance_squared(shot.pos) <= (RADIUS + 9. * shot.scale).powi(2) {
                    let damage = shot
                        .damage
                        .saturating_mul(100 - target.defense_percent)
                        .div_ceil(100);
                    target.hp = target.hp.saturating_sub(damage);
                    target.flash = 0.28;
                    target.stun = self.combat.wave_stun * shot.scale;
                    target.knockback = shot.direction() * self.combat.wave_knockback * shot.scale;
                    self.impacts.push(Impact {
                        pos: target.pos,
                        left: 0.28,
                        scale: shot.scale,
                    });
                    self.sound_events[2] += 1;
                    shot.left = 0.;
                    break;
                }
            }
            shot.left -= travel;
        }
        self.shots.retain(|shot| shot.left > 0.);
        for index in detonations {
            self.detonate(index);
        }
        self.pickups.retain(|pickup| {
            let Some(fighter) = self.fighters.iter_mut().find(|fighter| {
                fighter.hp > 0 && fighter.pos.distance_squared(pickup.pos) < 24.0_f32.powi(2)
            }) else {
                return true;
            };
            match pickup.kind {
                ItemKind::Repair { hp } => {
                    fighter.hp = fighter.hp.saturating_add(hp).min(fighter.max_hp)
                }
                ItemKind::Boost { seconds } => fighter.boost = seconds,
                ItemKind::Clock { seconds } => self.seconds = (self.seconds - seconds).max(0.),
                ItemKind::Stun { seconds } => fighter.stun = seconds,
            }
            false
        });
        let hp = [self.fighters[0].hp, self.fighters[1].hp];
        if hp.contains(&0) || self.seconds == 0. {
            self.result = Some(hp);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arena(mode: Mode) -> Arena {
        let rules = Rules::load();
        let mut arena = Arena::new(
            Scene::Plains,
            mode,
            [(45, 45); 2],
            [rules.weapons[0]; 2],
            &rules,
        );
        arena.barrels.clear();
        arena.fighters[1].stun = 100.;
        arena
    }

    #[test]
    fn barrel_shot_damages_both_sides_by_half_max_hp_inside_three_tiles() {
        let mut a = arena(Mode::Overhead);
        a.terrain.clear();
        a.layout.obstacles.clear();
        a.pickups.clear();
        a.barrels = vec![Barrel {
            pos: Vec2::new(400., 218.),
            active: true,
        }];
        a.fighters[0].pos = Vec2::new(256., 218.);
        a.fighters[0].stun = 100.;
        a.fighters[0].defense_percent = 25;
        a.fighters[1].pos = Vec2::new(544.1, 218.);
        let mut shot = a.fighters[0].projectile(0, 0);
        shot.pos = Vec2::new(395., 218.);
        a.shots.push(shot);
        a.tick(1. / 60., Controls::default());
        assert_eq!(a.explosion_radius(), 144.);
        assert_eq!(a.fighters[0].hp, 22);
        assert_eq!(a.fighters[1].hp, 45);
        assert!(!a.barrels[0].active);
        assert_eq!(a.blasts.len(), 1);
        assert_eq!(a.sound_events[3], 1);
        a.detonate(0);
        assert_eq!(a.fighters[0].hp, 22);
    }
    #[test]
    fn barrels_chain_once_and_blast_does_not_stop_at_cover() {
        let mut a = arena(Mode::Overhead);
        a.terrain = vec![Rect::new(420., 0., 430., 450.)];
        a.fighters[0].pos = Vec2::new(450., 218.);
        a.fighters[1].pos = Vec2::new(700., 218.);
        a.barrels = vec![
            Barrel {
                pos: Vec2::new(400., 218.),
                active: true,
            },
            Barrel {
                pos: Vec2::new(500., 218.),
                active: true,
            },
        ];
        a.detonate(0);
        assert_eq!(a.fighters[0].hp, 0);
        assert_eq!(a.fighters[1].hp, 45);
        assert_eq!(a.blasts.len(), 2);
        assert!(a.barrels.iter().all(|b| !b.active));
        a.result = Some([0, 45]);
        a.tick(0.1, Controls::default());
        assert!(a.blasts.iter().all(|b| b.left < 0.65));
    }
    #[test]
    fn melee_can_detonate_and_barrel_collision_clears_after_explosion() {
        let mut a = arena(Mode::Overhead);
        a.terrain.clear();
        a.layout.obstacles.clear();
        a.pickups.clear();
        a.barrels = vec![Barrel {
            pos: Vec2::new(165., 218.),
            active: true,
        }];
        a.fighters[0].pos = Vec2::new(135., 218.);
        a.tick(
            1. / 60.,
            Controls {
                direction: Vec2::X,
                ..default()
            },
        );
        assert_eq!(a.fighters[0].pos.x, 135.);
        a.shots.push(a.fighters[0].projectile(0, 1));
        a.tick(1. / 60., Controls::default());
        assert!(!a.barrels[0].active);
        assert_eq!(a.fighters[0].hp, 22);
    }
    #[test]
    fn all_barrel_spawns_are_clear_and_outside_initial_blast_range() {
        let rules = Rules::load();
        for scene in [
            Scene::Plains,
            Scene::Forest,
            Scene::City,
            Scene::Barracks,
            Scene::Capital,
            Scene::River,
        ] {
            let a = Arena::new(
                scene,
                Mode::Overhead,
                [(45, 45); 2],
                [rules.weapons[0]; 2],
                &rules,
            );
            for barrel in &a.barrels {
                assert!(!a
                    .terrain
                    .iter()
                    .any(|wall| wall.inflate(a.combat.barrel_radius).contains(barrel.pos)));
                assert!(a
                    .fighters
                    .iter()
                    .all(|f| f.pos.distance(barrel.pos) > a.explosion_radius()));
            }
        }
    }

    #[test]
    fn city_barricades_match_horizontal_artwork() {
        let layout = Layout::load(Scene::City, Mode::Overhead);
        for obstacle in layout
            .obstacles
            .iter()
            .filter(|obstacle| obstacle.sprite == 6)
        {
            assert!(obstacle.bounds().width() > obstacle.bounds().height() * 2.);
        }
    }

    #[test]
    fn only_five_full_ultimates_destroy_each_breakable_and_open_the_path() {
        for sprite in [0, 1, 5, 9] {
            let mut duel = arena(Mode::Overhead);
            let obstacle = Obstacle {
                rect: [250., 190., 280., 250.],
                sprite,
                breakable: true,
                hits: 0,
            };
            duel.terrain = vec![obstacle.bounds()];
            duel.layout.obstacles = vec![obstacle];
            let shoot = |duel: &mut Arena, ultimate: bool, scale: f32| {
                let mut shot = duel.fighters[0].projectile(0, 0);
                shot.pos = Vec2::new(225., 218.);
                shot.ultimate = ultimate;
                shot.scale = scale;
                duel.shots.push(shot);
                for _ in 0..4 {
                    duel.tick(1. / 60., Controls::default());
                }
                assert!(!duel.shots.iter().any(|shot| shot.side == 0));
            };
            shoot(&mut duel, false, 1.);
            shoot(&mut duel, false, 2.);
            assert_eq!(duel.layout.obstacles[0].hits, 0);
            for hit in 1..5 {
                shoot(&mut duel, true, 2.5);
                assert_eq!(duel.layout.obstacles[0].hits, hit);
                assert_eq!(duel.terrain.len(), 1);
            }
            duel.fighters[0].pos = Vec2::new(232., 218.);
            duel.tick(
                1. / 60.,
                Controls {
                    direction: Vec2::X,
                    ..default()
                },
            );
            assert_eq!(duel.fighters[0].pos.x, 232.);
            shoot(&mut duel, true, 2.5);
            assert!(duel.layout.obstacles.is_empty());
            assert!(duel.terrain.is_empty());
            let before = duel.fighters[0].pos.x;
            duel.tick(
                1. / 60.,
                Controls {
                    direction: Vec2::X,
                    ..default()
                },
            );
            assert!(duel.fighters[0].pos.x > before);
        }
    }

    #[test]
    fn permanent_cover_blocks_ultimates_and_protects_fighter_behind_it() {
        let mut duel = arena(Mode::Overhead);
        let obstacle = Obstacle {
            rect: [200., 180., 225., 250.],
            sprite: 11,
            breakable: false,
            hits: 0,
        };
        duel.terrain = vec![obstacle.bounds()];
        duel.layout.obstacles = vec![obstacle];
        duel.fighters[1].pos = Vec2::new(250., 218.);
        for _ in 0..7 {
            let mut shot = duel.fighters[0].projectile(0, 0);
            shot.ultimate = true;
            shot.scale = 2.5;
            duel.shots.push(shot);
            for _ in 0..10 {
                duel.tick(1. / 60., Controls::default());
            }
        }
        assert_eq!(duel.terrain.len(), 1);
        assert_eq!(duel.layout.obstacles[0].hits, 0);
        assert_eq!(duel.fighters[1].hp, 45);
    }

    #[test]
    fn shallow_water_slows_movement_but_bridge_does_not() {
        let rules = Rules::load();
        let mut duel = Arena::new(
            Scene::River,
            Mode::Overhead,
            [(45, 45); 2],
            [rules.weapons[0]; 2],
            &rules,
        );
        for (y, factor) in [(218., 1.), (170., 0.6)] {
            duel.fighters[0].pos = Vec2::new(130., y);
            duel.tick(
                1. / 60.,
                Controls {
                    direction: Vec2::X,
                    ..default()
                },
            );
            assert!((duel.fighters[0].pos.x - 130. - 220. / 60. * factor).abs() < 0.01);
        }
    }

    #[test]
    fn all_six_layouts_have_safe_spawns_and_accessible_pickups() {
        let rules = Rules::load();
        for scene in [
            Scene::Plains,
            Scene::Forest,
            Scene::City,
            Scene::Barracks,
            Scene::Capital,
            Scene::River,
        ] {
            for mode in [Mode::Overhead] {
                let duel = Arena::new(scene, mode, [(45, 45); 2], [rules.weapons[0]; 2], &rules);
                assert_eq!(duel.layout.obstacles.len(), duel.terrain.len());
                for point in duel
                    .fighters
                    .iter()
                    .map(|f| f.pos)
                    .chain(duel.pickups.iter().map(|p| p.pos))
                {
                    assert!(
                        !duel
                            .terrain
                            .iter()
                            .any(|wall| wall.inflate(RADIUS - 0.1).contains(point)),
                        "blocked spawn or item"
                    );
                }
                if mode == Mode::Overhead {
                    // Every spawn and item must join the central clearing via an unobstructed route.
                    let starts = duel
                        .fighters
                        .iter()
                        .map(|f| f.pos)
                        .chain(duel.pickups.iter().map(|p| p.pos));
                    for start in starts {
                        let mut queue = std::collections::VecDeque::from([start]);
                        let mut visited = std::collections::HashSet::new();
                        let mut reached = false;
                        while let Some(point) = queue.pop_front() {
                            if point.distance(Vec2::new(405., 218.)) < 15. {
                                reached = true;
                                break;
                            }
                            if !visited.insert(((point.x / 8.) as i32, (point.y / 8.) as i32)) {
                                continue;
                            }
                            for offset in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                                let next = point + offset * 8.;
                                if next.x > RADIUS
                                    && next.x < WIDTH - RADIUS
                                    && next.y > RADIUS
                                    && next.y < HEIGHT - RADIUS
                                    && !duel
                                        .terrain
                                        .iter()
                                        .any(|wall| wall.inflate(RADIUS).contains(next))
                                    && !duel.barrels.iter().any(|barrel| {
                                        barrel.active
                                            && barrel.pos.distance(next)
                                                < RADIUS + duel.combat.barrel_radius
                                    })
                                {
                                    queue.push_back(next);
                                }
                            }
                        }
                        assert!(reached, "isolated spawn or pickup");
                    }
                }
            }
        }
    }

    #[test]
    fn stun_cancels_charge_and_melee_cannot_cross_wall() {
        let mut duel = arena(Mode::Overhead);
        duel.fighters[0].charge = 1.;
        duel.fighters[0].stun = 0.5;
        duel.tick(
            1. / 60.,
            Controls {
                charge: true,
                fire: [true, true],
                ..default()
            },
        );
        assert_eq!(duel.fighters[0].charge, 0.);
        assert!(!duel.shots.iter().any(|shot| shot.side == 0));
        duel.fighters[0].pos = Vec2::new(330., 110.);
        duel.fighters[1].pos = Vec2::new(380., 110.);
        duel.shots.push(duel.fighters[0].projectile(0, 1));
        duel.tick(1. / 60., Controls::default());
        assert_eq!(duel.fighters[1].hp, 45);
    }

    #[test]
    fn charge_release_and_directional_melee_work_overhead() {
        for mode in [Mode::Overhead] {
            let mut duel = arena(mode);
            for _ in 0..73 {
                duel.tick(
                    1. / 60.,
                    Controls {
                        charge: true,
                        ..default()
                    },
                );
            }
            assert!(duel.shots.iter().all(|shot| shot.side != 0));
            duel.tick(1. / 60., Controls::default());
            let wave = duel.shots.iter().find(|shot| shot.side == 0).unwrap();
            assert_eq!(wave.scale, 2.5);
            assert_eq!(wave.damage, 23);
            let mut duel = arena(mode);
            duel.fighters[1].pos = duel.fighters[0].pos - Vec2::X * 35.;
            duel.shots.push(duel.fighters[0].projectile(0, 1));
            duel.tick(1. / 60., Controls::default());
            assert_eq!(duel.fighters[1].hp, 45);
            duel.fighters[1].pos = duel.fighters[0].pos + Vec2::X * 35.;
            duel.shots.push(duel.fighters[0].projectile(0, 1));
            duel.tick(1. / 60., Controls::default());
            assert_eq!(duel.fighters[1].hp, 29);
            assert!(duel.fighters[1].stun > 0.);
            assert!(duel.fighters[1].knockback.x > 0.);
            assert!(!duel.impacts.is_empty());
        }
    }

    #[test]
    fn diagonal_movement_is_normalized_and_walls_block() {
        let mut duel = arena(Mode::Overhead);
        let start = duel.fighters[0].pos;
        duel.tick(
            1. / 60.,
            Controls {
                direction: Vec2::ONE,
                ..default()
            },
        );
        assert!((duel.fighters[0].pos.distance(start) - 220. / 60.).abs() < 0.01);
        duel.fighters[0].pos = Vec2::new(336., 110.);
        duel.tick(
            1. / 60.,
            Controls {
                direction: Vec2::X,
                ..default()
            },
        );
        assert_eq!(duel.fighters[0].pos, Vec2::new(336., 110.));
    }

    #[test]
    fn shots_and_repair_change_real_health() {
        let mut duel = arena(Mode::Overhead);
        duel.fighters[1].pos = Vec2::new(215., 218.);
        for _ in 0..16 {
            duel.tick(
                1. / 60.,
                Controls {
                    fire: [true, false],
                    ..default()
                },
            );
        }
        assert_eq!(duel.fighters[1].hp, 36);
        duel.fighters[0].hp = 20;
        duel.fighters[0].pos = duel.pickups[0].pos;
        duel.tick(1. / 60., Controls::default());
        assert_eq!(duel.fighters[0].hp, 32);
        assert_eq!(duel.pickups.len(), 3);
    }

    #[test]
    fn forest_reduces_wave_and_melee_damage() {
        for mode in [Mode::Overhead] {
            for (weapon, distance, remaining) in [(0, 85., 38), (1, 35., 33)] {
                let mut duel = arena(mode);
                duel.fighters[1].pos = duel.fighters[0].pos + Vec2::new(distance, 0.);
                duel.fighters[1].defense_percent = 25;
                duel.shots.push(duel.fighters[0].projectile(0, weapon));
                for _ in 0..20 {
                    duel.tick(1. / 60., Controls::default());
                }
                assert_eq!(duel.fighters[1].hp, remaining);
            }
        }
    }

    #[test]
    fn animation_tracks_walking_windup_swing_and_damage() {
        let mut duel = arena(Mode::Overhead);
        assert_eq!(duel.fighters[0].animation_frame(), 0);
        duel.tick(
            1. / 60.,
            Controls {
                direction: Vec2::X,
                ..default()
            },
        );
        assert_eq!(duel.fighters[0].animation_frame(), 1);
        for _ in 0..8 {
            duel.tick(
                1. / 60.,
                Controls {
                    direction: Vec2::X,
                    ..default()
                },
            );
        }
        assert_eq!(duel.fighters[0].animation_frame(), 2);
        duel.tick(
            1. / 60.,
            Controls {
                fire: [false, true],
                ..default()
            },
        );
        assert_eq!(duel.fighters[0].animation_frame(), 3);
        assert!(!duel.shots.iter().any(|shot| shot.melee && shot.side == 0));
        for _ in 0..9 {
            duel.tick(1. / 60., Controls::default());
        }
        assert_eq!(duel.fighters[0].animation_frame(), 4);
        assert_eq!(duel.sound_events[1], 1);
        duel.fighters[1].pos = duel.fighters[0].pos + Vec2::new(65., 0.);
        duel.fighters[1].facing = -Vec2::X;
        duel.shots.push(duel.fighters[1].projectile(1, 0));
        for _ in 0..8 {
            duel.tick(1. / 60., Controls::default());
        }
        assert!(duel.fighters[0].hp < 45);
        assert_eq!(duel.fighters[0].animation_frame(), 5);
    }
}
