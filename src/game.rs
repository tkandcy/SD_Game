use crate::battle::{Arena, Controls, Mode, Rules, Scene};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::BinaryHeap};
#[path = "strategy.rs"]
mod strategy;

#[path = "skirmish.rs"]
mod skirmish;
pub use skirmish::{BattleMenu, Skirmish, SkirmishAction};

#[derive(Deserialize)]
pub struct Model {
    pub name: String,
    pub weapon: String,
    pub cost: Option<u32>,
    pub food_cost: u32,
    #[serde(default)]
    pub infantry: bool,
    turns: u32,
    pub movement: u16,
}

#[derive(Deserialize)]
pub struct Commander {
    pub name: String,
    max_model: usize,
}

#[derive(Deserialize)]
pub struct Map {
    pub width: usize,
    height: usize,
    starting_funds: u32,
    starting_food: u32,
    income: u32,
    city_food_income: u32,
    base_food_income: u32,
    pub forest_defense_percent: u32,
    limit: usize,
    pub bases: [usize; 2],
    pub cities: Vec<usize>,
    pub barracks: Vec<usize>,
    starting_cities: [usize; 2],
    starting_barracks: [usize; 2],
    pub forest: Vec<usize>,
    pub water: Vec<usize>,
    pub units: Vec<Model>,
    pub enemy_names: Vec<String>,
    pub enemy_weapons: Vec<String>,
    pub animations: [Vec<String>; 2],
    pub commanders: Vec<Commander>,
    pub attributes: Vec<Vec<Attributes>>,
    growth: Growth,
    pub tactics: Vec<Tactic>,
    supply: SupplyRules,
    strategy: Vec<StrategyProfile>,
}

#[derive(Deserialize)]
struct StrategyProfile {
    risk: f32,
    retreat: f32,
    city: f32,
    barracks: f32,
    enemy: f32,
    base: f32,
}

#[derive(Deserialize)]
struct SupplyRules {
    rest_turns: u32,
    soldier_block: u32,
    funds_per_block: u32,
    food_per_block: u32,
    city_percent: u32,
    barracks_percent: u32,
    base_percent: u32,
    city_heal: u32,
    barracks_heal: u32,
    base_heal: u32,
    base_mp: u32,
    city_mp: u32,
}

#[derive(Deserialize)]
pub struct Tactic {
    pub name: String,
    pub mp: u32,
    pub range: usize,
    pub effect: String,
    #[serde(default)]
    pub side: Option<usize>,
    #[serde(default)]
    pub kind: Option<usize>,
}

#[derive(Clone, Copy, Deserialize)]
pub struct Attributes {
    pub martial: u32,
    pub intelligence: u32,
    pub hp: u32,
    pub mp: u32,
    pub attack: u32,
    pub defense: u32,
    pub capacity: u32,
}

#[derive(Deserialize)]
struct Growth {
    hp: f32,
    mp: f32,
    attack: f32,
    defense: f32,
    capacity: f32,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Progress {
    pub level: u32,
    pub exp: u32,
}

#[derive(Deserialize)]
struct FormationRules {
    limits: Vec<usize>,
    leader: usize,
    available: Vec<Vec<usize>>,
    default_order: Vec<usize>,
}

fn formation_rules() -> &'static FormationRules {
    static RULES: std::sync::OnceLock<FormationRules> = std::sync::OnceLock::new();
    RULES.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/formation.json"))
            .expect("Invalid formation rules")
    })
}
impl Default for Progress {
    fn default() -> Self {
        Self { level: 1, exp: 0 }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Unit {
    pub side: usize,
    pub pos: usize,
    pub kind: usize,
    pub hp: u32,
    pub moved: bool,
    #[serde(skip)]
    pub visual_pos: Vec2,
    #[serde(skip)]
    pub walk_clock: f32,
    #[serde(skip)]
    pub route: Vec<Vec2>,
    pub progress: Progress,
    pub soldiers: u32,
    pub mp: u32,
    pub guard_penalty: u32,
    pub stunned_until: u32,
    pub buff_until: u32,
    pub attack_buff: bool,
    pub move_buff: bool,
    pub defense_buff: bool,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Order {
    side: usize,
    site: usize,
    kind: usize,
    remaining: u32,
}

#[derive(Resource)]
pub struct Game {
    pub data: Map,
    pub units: Vec<Unit>,
    pub owner: Vec<Option<usize>>,
    pub selected: Option<usize>,
    pub funds: [u32; 2],
    pub food: [u32; 2],
    queue: Vec<Order>,
    pub selected_barracks: Option<usize>,
    pub inspected: Option<usize>,
    pub round: u32,
    pub won: Option<usize>,
    pub drawn: bool,
    pub difficulty: usize,
    pub message: String,
    pub mode: Mode,
    pub arena: Option<Arena>,
    pub skirmish: Option<Skirmish>,
    pub map_fire: Option<MapFire>,
    pub battle_items: [u32; 2],
    encounter: Option<(usize, usize)>,
    rules: Rules,
    pub camera: (usize, usize),
    pub pending: Option<(usize, usize)>,
    roster: Vec<Vec<Progress>>,
    pub tactics_actor: Option<usize>,
    pub tactic_choice: Option<usize>,
    rng: u32,
    rest_until: Vec<Vec<u32>>,
    pub load_armed: bool,
    pub scenario: usize,
    pub unlocked: usize,
    pub menu: Option<Menu>,
    pub menu_choice: Option<usize>,
    profile_saved: usize,
    pub briefing: bool,
    pub formation: Option<Vec<usize>>,
    pub formation_cursor: usize,
    pub result_dismissed: bool,
    pub hold: [u32; 2],
    pub losses: [u32; 2],
    pub best_ranks: Vec<u8>,
    result_recorded: bool,
    pub event_rounds: Vec<u32>,
    pub mission_state: Vec<i32>,
    pub journal_open: bool,
    pub journal_unread: bool,
    pub decision_choices: Vec<i32>,
    pub decision_queue: Vec<usize>,
    pub decision_selection: Option<usize>,
    pub run_records: Vec<Option<crate::campaign::StageRecord>>,
    pub ending_history: Vec<crate::campaign::EndingRecord>,
    pub review_open: bool,
    pub review_index: usize,
    entry_roster: Vec<Progress>,
    entry_formation: Vec<usize>,
    pub cursor: usize,
    pub command_mode: Option<CommandMode>,
    pub command_index: usize,
    preview_origin: Option<(usize, usize, usize)>,
}

pub struct MapFire {
    pub pos: usize,
    pub elapsed: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MapCommand {
    Move,
    Capture,
    Attack,
    Duel,
    Tactics,
    Supply,
    Wait,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommandMode {
    Menu,
    Move,
    Attack,
    Duel,
    Tactics,
    TacticTarget,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Campaign,
    Save,
    Load,
}

fn starting_battle_items() -> [u32; 2] {
    [2, 2]
}

#[derive(Serialize, Deserialize)]
struct SaveData {
    #[serde(default)]
    scenario: usize,
    #[serde(default)]
    unlocked: usize,
    #[serde(default)]
    hold: [u32; 2],
    #[serde(default)]
    losses: [u32; 2],
    #[serde(default)]
    event_rounds: Vec<u32>,
    #[serde(default)]
    mission_state: Vec<i32>,
    #[serde(default)]
    decision_choices: Vec<i32>,
    #[serde(default)]
    decision_queue: Vec<usize>,
    #[serde(default)]
    run_records: Vec<Option<crate::campaign::StageRecord>>,
    #[serde(default)]
    entry_roster: Vec<Progress>,
    #[serde(default)]
    entry_formation: Vec<usize>,
    #[serde(default = "starting_battle_items")]
    battle_items: [u32; 2],
    version: u32,
    units: Vec<Unit>,
    owner: Vec<Option<usize>>,
    funds: [u32; 2],
    food: [u32; 2],
    queue: Vec<Order>,
    roster: Vec<Vec<Progress>>,
    rest_until: Vec<Vec<u32>>,
    round: u32,
    difficulty: usize,
    won: Option<usize>,
    drawn: bool,
    rng: u32,
}

impl Default for Game {
    fn default() -> Self {
        Self::for_scenario(0)
    }
}

#[cfg(test)]
mod formation_tests {
    use super::*;

    #[test]
    fn first_stage_requires_liu_and_limits_unique_choices() {
        let mut game = Game::default();
        assert_eq!(game.formation_limit(), 3);
        game.formation_toggle(5);
        game.formation_toggle(0);
        assert_eq!(game.formation.as_ref().unwrap(), &[5, 1, 2]);
        game.formation_toggle(2);
        game.formation_toggle(0);
        game.formation_toggle(6);
        assert_eq!(game.formation.as_ref().unwrap(), &[5, 1, 0]);
        assert!(game.formation_confirm());
        assert!(game.formation.is_none());
        assert_eq!(
            game.units
                .iter()
                .filter(|u| u.side == 0 && u.kind != 3)
                .count(),
            3
        );
        assert!(game.units.iter().any(|u| u.side == 0 && u.kind == 5));
        let positions: std::collections::HashSet<_> = game.units.iter().map(|u| u.pos).collect();
        assert_eq!(positions.len(), game.units.len());
    }

    #[test]
    fn formation_survives_save_and_restart() {
        let mut game = Game::default();
        game.formation_toggle(2);
        game.formation_toggle(0);
        assert!(game.formation_confirm());
        let saved = serde_json::to_string(&game.snapshot()).unwrap();
        let mut restored = Game::default();
        restored.restore_game(&saved).unwrap();
        assert!(restored.formation.is_none());
        restored.restart();
        assert_eq!(restored.formation.as_ref().unwrap(), &[5, 1, 0]);
        assert!(restored.formation_confirm());
    }

    #[test]
    fn later_stages_unlock_more_slots_and_first_stage_recruitment_is_capped() {
        let mut game = Game::default();
        assert!(game.formation_confirm());
        game.funds[0] = 9999;
        game.food[0] = 9999;
        assert!(!game.order_at(0, game.data.starting_barracks[0], 0));
        assert!(!game.order_at(0, game.data.starting_barracks[0], 6));
        let next = Game::for_scenario(1);
        assert_eq!(next.formation_limit(), 4);
        assert!(next.formation_available().contains(&6));
        assert_eq!(Game::for_scenario(2).formation_limit(), 5);
    }
}

impl Game {
    pub fn formation_limit(&self) -> usize {
        formation_rules().limits[self.scenario]
    }

    pub fn formation_available(&self) -> Vec<usize> {
        formation_rules().available[self.scenario].clone()
    }

    pub fn formation_leader(&self) -> usize {
        formation_rules().leader
    }

    pub fn formation_progress(&self, kind: usize) -> Progress {
        self.roster[0][kind]
    }

    pub fn formation_toggle(&mut self, kind: usize) {
        if kind == self.formation_leader() || !self.formation_available().contains(&kind) {
            return;
        }
        let limit = self.formation_limit();
        if let Some(selected) = &mut self.formation {
            if let Some(index) = selected.iter().position(|&id| id == kind) {
                selected.remove(index);
            } else if selected.len() < limit {
                selected.push(kind);
            }
        }
    }

    pub fn formation_confirm(&mut self) -> bool {
        let Some(selected) = self.formation.clone() else {
            return false;
        };
        let available = self.formation_available();
        if selected.first() != Some(&self.formation_leader())
            || selected.len() > self.formation_limit()
            || selected.iter().any(|id| !available.contains(id))
            || selected
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != selected.len()
        {
            return false;
        }
        let base = self.data.bases[0];
        let mut spots: Vec<_> = (0..self.owner.len())
            .filter(|&pos| {
                pos != base
                    && !self.data.water.contains(&pos)
                    && !self
                        .units
                        .iter()
                        .any(|u| u.pos == pos && (u.side != 0 || u.kind == 3))
            })
            .collect();
        spots.sort_by_key(|&pos| (self.distance(base, pos), pos));
        if spots.len() < selected.len() {
            return false;
        }
        self.units.retain(|u| u.side != 0 || u.kind == 3);
        for (&kind, &pos) in selected.iter().zip(&spots) {
            self.spawn(0, pos, kind, false);
        }
        self.entry_formation = selected;
        self.formation = None;
        self.selected = None;
        self.cursor = self
            .units
            .iter()
            .find(|u| u.side == 0 && u.kind == self.formation_leader())
            .map_or(base, |u| u.pos);
        self.message = "出戰編隊已確認".into();
        true
    }

    pub fn for_scenario(scenario: usize) -> Self {
        let data: Map = serde_json::from_str(&crate::campaign::map_data(scenario))
            .expect("Invalid assets/frontier.json");
        let size = data.width * data.height;
        assert_eq!((data.width, data.height), (24, 16));
        assert!(
            data.attributes.len() == 2
                && data.attributes.iter().all(|a| a.len() == data.units.len())
        );
        assert!(data
            .bases
            .iter()
            .chain(&data.cities)
            .chain(&data.barracks)
            .chain(&data.water)
            .chain(&data.forest)
            .all(|&pos| pos < size));
        assert!(data.units.len() >= 5);
        let roster_size = data.units.len();
        let formation = formation_rules();
        assert_eq!(formation.limits.len(), crate::campaign::scenarios().len());
        assert_eq!(formation.available.len(), formation.limits.len());
        assert!(formation
            .available
            .iter()
            .all(|list| list.contains(&formation.leader)
                && list
                    .iter()
                    .all(|&id| id < roster_size && id != 3 && !data.units[id].infantry)));
        assert!(data.forest_defense_percent <= 90);
        assert!(data
            .starting_cities
            .iter()
            .all(|pos| data.cities.contains(pos)));
        assert!(data
            .starting_barracks
            .iter()
            .all(|pos| data.barracks.contains(pos)));
        assert_eq!(data.units.len(), data.enemy_names.len());
        assert_eq!(data.units.len(), data.enemy_weapons.len());
        assert!(data
            .animations
            .iter()
            .all(|paths| paths.len() == data.units.len()));
        assert_eq!(data.commanders.len(), 4);
        assert_eq!(data.strategy.len(), data.commanders.len());
        assert!(data
            .commanders
            .iter()
            .all(|commander| commander.max_model < 3));
        let mut game = Self {
            owner: vec![None; size],
            funds: [data.starting_funds; 2],
            food: [data.starting_food; 2],
            selected_barracks: Some(data.starting_barracks[0]),
            inspected: None,
            data,
            units: Vec::new(),
            selected: None,
            queue: Vec::new(),
            round: 1,
            won: None,
            drawn: false,
            difficulty: 0,
            message: "蜀軍行動".into(),
            mode: Mode::Overhead,
            arena: None,
            skirmish: None,
            map_fire: None,
            battle_items: starting_battle_items(),
            encounter: None,
            rules: Rules::load(),
            camera: (0, 4),
            pending: None,
            roster: vec![vec![Progress::default(); roster_size]; 2],
            tactics_actor: None,
            tactic_choice: None,
            rng: 1234567,
            rest_until: vec![vec![0; roster_size]; 2],
            load_armed: false,
            scenario,
            unlocked: scenario,
            menu: None,
            menu_choice: None,
            profile_saved: scenario,
            briefing: true,
            formation: Some(
                formation_rules()
                    .default_order
                    .iter()
                    .copied()
                    .filter(|id| formation_rules().available[scenario].contains(id))
                    .take(formation_rules().limits[scenario])
                    .collect(),
            ),
            formation_cursor: 0,
            entry_formation: Vec::new(),
            result_dismissed: false,
            hold: [0; 2],
            losses: [0; 2],
            best_ranks: vec![0; crate::campaign::scenarios().len()],
            result_recorded: false,
            event_rounds: vec![0; crate::campaign::scenarios()[scenario].events.len()],
            mission_state: vec![0; crate::campaign::scenarios()[scenario].missions.len()],
            journal_open: false,
            journal_unread: false,
            decision_choices: vec![-1; crate::campaign::scenarios()[scenario].decisions.len()],
            decision_queue: Vec::new(),
            decision_selection: None,
            run_records: vec![None; crate::campaign::scenarios().len()],
            ending_history: Vec::new(),
            review_open: false,
            review_index: 0,
            entry_roster: vec![Progress::default(); roster_size],
            cursor: 0,
            command_mode: None,
            command_index: 0,
            preview_origin: None,
        };
        game.cursor = game.data.bases[0] + 1;
        for side in 0..2 {
            let base = game.data.bases[side];
            game.owner[base] = Some(side);
            game.owner[game.data.starting_cities[side]] = Some(side);
            game.owner[game.data.starting_barracks[side]] = Some(side);
            game.spawn(side, base, 3, false);
            game.spawn(side, if side == 0 { base + 1 } else { base - 1 }, 0, false);
        }
        game
    }
}

impl Game {
    pub fn load_profile(&mut self) {
        if let Ok(raw) = crate::save::read_profile() {
            if let Ok(n) = serde_json::from_str::<usize>(&raw) {
                self.unlocked = n.min(crate::campaign::scenarios().len() - 1);
            } else if let Ok(profile) = serde_json::from_str::<serde_json::Value>(&raw) {
                self.unlocked = profile["unlocked"].as_u64().unwrap_or(0) as usize;
                self.unlocked = self.unlocked.min(crate::campaign::scenarios().len() - 1);
                if let Ok(history) = serde_json::from_value::<Vec<crate::campaign::EndingRecord>>(
                    profile["endings"].clone(),
                ) {
                    self.ending_history = history
                        .into_iter()
                        .filter(|r| {
                            r.ending < crate::campaign::endings().len()
                                && Self::valid_records(&r.stages)
                        })
                        .take(crate::campaign::endings().len())
                        .collect();
                }
                if let Ok(ranks) = serde_json::from_value::<Vec<u8>>(profile["ranks"].clone()) {
                    for (dest, rank) in self.best_ranks.iter_mut().zip(ranks) {
                        *dest = rank.min(3);
                    }
                }
            }
            self.profile_saved = self.unlocked;
        }
    }

    fn valid_records(records: &[Option<crate::campaign::StageRecord>]) -> bool {
        records.len() == crate::campaign::scenarios().len()
            && records.iter().enumerate().all(|(i, record)| {
                record.as_ref().is_none_or(|r| {
                    let scenario = &crate::campaign::scenarios()[i];
                    (1..=3).contains(&r.grade)
                        && (1..=30).contains(&r.round)
                        && r.missions <= scenario.missions.len()
                        && r.choices.len() == scenario.decisions.len()
                        && r.choices
                            .iter()
                            .zip(&scenario.decisions)
                            .all(|(&c, d)| c >= -1 && c < d.choices.len() as i32)
                })
            })
    }

    fn record_current(&mut self) {
        if self.won != Some(0) {
            return;
        }
        self.run_records[self.scenario] = Some(crate::campaign::StageRecord {
            grade: self.grade(),
            round: self.round,
            losses: self.losses[0],
            missions: self.mission_state.iter().filter(|&&s| s > 0).count(),
            choices: self.decision_choices.clone(),
        });
        if self.scenario + 1 == crate::campaign::scenarios().len() {
            let ending = crate::campaign::ending_for(&self.run_records);
            let record = crate::campaign::EndingRecord {
                ending,
                stages: self.run_records.clone(),
            };
            if let Some(old) = self.ending_history.iter_mut().find(|r| r.ending == ending) {
                *old = record;
            } else {
                self.ending_history.push(record);
            }
        }
    }

    pub fn current_ending(&self) -> Option<usize> {
        if self.won == Some(0) && self.scenario + 1 == crate::campaign::scenarios().len() {
            Some(crate::campaign::ending_for(&self.run_records))
        } else {
            None
        }
    }

    pub fn open_review(&mut self) {
        if self.arena.is_none()
            && self.menu.is_none()
            && self.decision_queue.is_empty()
            && self.pending.is_none()
            && self.tactics_actor.is_none()
            && !self.is_walking()
        {
            self.review_index = 0;
            self.review_open = true;
        }
    }

    pub fn move_review(&mut self, forward: bool) {
        let count = self.ending_history.len() + 1;
        self.review_index = if forward {
            (self.review_index + 1) % count
        } else {
            (self.review_index + count - 1) % count
        };
    }

    pub fn grade(&self) -> u8 {
        crate::campaign::scenarios()[self.scenario].grade(
            self.won == Some(0),
            self.round,
            self.losses[0],
        )
    }

    pub fn needs_campaign_sync(&self) -> bool {
        ((self.won.is_some() || self.drawn) && !self.result_recorded)
            || self.unlocked > self.profile_saved
    }

    fn resolve_campaign_content(&mut self) {
        let scenario = &crate::campaign::scenarios()[self.scenario];
        for (i, event) in scenario.events.iter().enumerate() {
            if self.event_rounds[i] == 0
                && event.trigger.met(self.round, self.losses[0], &self.owner)
            {
                self.event_rounds[i] = self.round;
                self.funds[0] = self.funds[0].saturating_add(event.reward.funds);
                self.food[0] = self.food[0].saturating_add(event.reward.food);
                self.journal_unread = true;
            }
        }
        for (i, mission) in scenario.missions.iter().enumerate() {
            if self.mission_state[i] != 0 {
                continue;
            }
            if self.round <= mission.deadline
                && mission
                    .condition
                    .met(self.round, self.losses[0], &self.owner)
            {
                self.mission_state[i] = self.round as i32;
                self.funds[0] = self.funds[0].saturating_add(mission.reward.funds);
                self.food[0] = self.food[0].saturating_add(mission.reward.food);
                self.journal_unread = true;
            } else if self.round >= mission.deadline {
                self.mission_state[i] = -1;
                self.journal_unread = true;
            }
        }
    }

    fn queue_decisions(&mut self) {
        let decisions = &crate::campaign::scenarios()[self.scenario].decisions;
        for (i, decision) in decisions.iter().enumerate() {
            let unlocked = decision
                .requires
                .as_ref()
                .is_none_or(|r| self.decision_choices.get(r.decision) == Some(&(r.choice as i32)));
            if self.decision_choices[i] == -1
                && decision.round <= self.round
                && unlocked
                && !self.decision_queue.contains(&i)
            {
                self.decision_queue.push(i);
            }
        }
    }

    pub fn can_choose_decision(&self, choice: usize) -> bool {
        let Some(&id) = self.decision_queue.first() else {
            return false;
        };
        let Some(option) = crate::campaign::scenarios()[self.scenario].decisions[id]
            .choices
            .get(choice)
        else {
            return false;
        };
        self.funds[0] >= option.cost.funds && self.food[0] >= option.cost.food
    }

    pub fn select_decision(&mut self, choice: usize) {
        if !self.can_choose_decision(choice) {
            return;
        }
        if self.decision_selection != Some(choice) {
            self.decision_selection = Some(choice);
            return;
        }
        self.confirm_decision();
    }

    pub fn confirm_decision(&mut self) {
        let Some(choice) = self.decision_selection else {
            return;
        };
        if !self.can_choose_decision(choice) {
            self.decision_selection = None;
            return;
        }
        let id = self.decision_queue.remove(0);
        let option = &crate::campaign::scenarios()[self.scenario].decisions[id].choices[choice];
        self.funds[0] = (self.funds[0] - option.cost.funds).saturating_add(option.reward.funds);
        self.food[0] = (self.food[0] - option.cost.food).saturating_add(option.reward.food);
        let heal = option.heal.min(100);
        let supply = option.supply.min(100);
        let maxima: Vec<_> = self
            .units
            .iter()
            .map(|u| self.attributes(u.side, u.kind, u.progress.level))
            .collect();
        for (unit, stats) in self.units.iter_mut().zip(maxima) {
            if unit.side == 0 {
                unit.hp = unit.hp.saturating_add(stats.hp * heal / 100).min(stats.hp);
                unit.soldiers = unit
                    .soldiers
                    .saturating_add(stats.capacity * supply / 100)
                    .min(stats.capacity);
            }
        }
        self.decision_choices[id] = choice as i32;
        self.decision_selection = None;
        self.journal_unread = true;
    }

    pub fn open_journal(&mut self) {
        if self.arena.is_none()
            && self.menu.is_none()
            && self.pending.is_none()
            && !self.is_walking()
        {
            self.journal_open = true;
            self.journal_unread = false;
        }
    }

    pub fn sync_campaign(&mut self) {
        if self.won == Some(0) {
            self.unlocked = self
                .unlocked
                .max((self.scenario + 1).min(crate::campaign::scenarios().len() - 1));
        }
        if (self.won.is_some() || self.drawn) && !self.result_recorded {
            self.resolve_campaign_content();
            for state in &mut self.mission_state {
                if *state == 0 {
                    *state = -2;
                }
            }
            self.result_recorded = true;
            self.record_current();
            if self.won == Some(0) {
                self.best_ranks[self.scenario] = self.best_ranks[self.scenario].max(self.grade());
            }
            let profile = serde_json::json!({"unlocked": self.unlocked, "ranks": self.best_ranks, "endings": self.ending_history});
            match crate::save::write_profile(&profile.to_string()) {
                Ok(()) => self.profile_saved = self.unlocked,
                Err(e) => {
                    self.profile_saved = self.unlocked;
                    self.message = format!("戰役進度儲存失敗　{e}");
                }
            }
        } else if self.unlocked > self.profile_saved {
            let profile = serde_json::json!({"unlocked": self.unlocked, "ranks": self.best_ranks, "endings": self.ending_history});
            if let Err(e) = crate::save::write_profile(&profile.to_string()) {
                self.message = format!("戰役進度儲存失敗　{e}");
            }
            self.profile_saved = self.unlocked;
        }
    }

    fn evaluate_objectives(&mut self) {
        if self.won.is_some() || self.drawn {
            return;
        }
        let objective = &crate::campaign::scenarios()[self.scenario].objective;
        let (sites, rounds) = match objective {
            crate::campaign::Objective::Base => return,
            crate::campaign::Objective::Hold { sites, rounds } => (sites, *rounds),
            crate::campaign::Objective::Control { sites } => (sites, 1),
        };
        for side in 0..2 {
            if !sites.is_empty()
                && sites
                    .iter()
                    .all(|&p| self.owner.get(p) == Some(&Some(side)))
            {
                self.hold[side] = self.hold[side].saturating_add(1);
            } else {
                self.hold[side] = 0;
            }
            if self.hold[side] >= rounds {
                self.won = Some(side);
                self.message = format!("{}達成據點目標", if side == 0 { "蜀軍" } else { "魏軍" });
                break;
            }
        }
    }

    pub fn open_menu(&mut self, menu: Menu) {
        if self.arena.is_none()
            && self.skirmish.is_none()
            && !self.is_walking()
            && self.pending.is_none()
            && self.tactics_actor.is_none()
        {
            self.menu = Some(menu);
            self.menu_choice = None;
            self.load_armed = false;
        }
    }

    pub fn close_menu(&mut self) {
        self.menu = None;
        self.menu_choice = None;
    }

    pub fn choose_menu(&mut self, choice: usize) {
        let Some(menu) = self.menu else {
            return;
        };
        let count = if menu == Menu::Campaign {
            crate::campaign::scenarios().len()
        } else {
            3
        };
        if choice >= count {
            return;
        }
        if menu == Menu::Campaign && choice > self.unlocked {
            self.message = "關卡尚未解鎖".into();
            return;
        }
        if self.menu_choice != Some(choice) {
            self.menu_choice = Some(choice);
            return;
        }
        self.close_menu();
        match menu {
            Menu::Campaign => self.start_scenario(choice, false),
            Menu::Save => self.save_game(choice),
            Menu::Load => self.load_game(choice),
        }
    }

    pub fn slot_summary(slot: usize) -> String {
        let Ok(raw) = crate::save::read(slot) else {
            return "空欄位".into();
        };
        let Ok(s) = serde_json::from_str::<SaveData>(&raw) else {
            return "存檔格式無效".into();
        };
        let name = crate::campaign::scenarios()
            .get(s.scenario)
            .map(|s| s.name.as_str())
            .unwrap_or("未知關卡");
        format!("{name}　第 {} 回合", s.round)
    }

    pub fn start_scenario(&mut self, scenario: usize, carry: bool) {
        if scenario >= crate::campaign::scenarios().len() || scenario > self.unlocked {
            return;
        }
        let mut next = Self::for_scenario(scenario);
        next.unlocked = self.unlocked;
        next.profile_saved = self.profile_saved;
        next.best_ranks = self.best_ranks.clone();
        next.ending_history = self.ending_history.clone();
        if carry {
            next.run_records = self.run_records.clone();
        }
        next.difficulty = self.difficulty;
        if carry {
            for kind in 0..self.roster[0].len() {
                if kind != 3 && !self.data.units[kind].infantry {
                    next.roster[0][kind] = self.roster[0][kind];
                }
            }
            for id in 0..next.units.len() {
                if next.units[id].side == 0 {
                    let kind = next.units[id].kind;
                    let progress = next.roster[0][kind];
                    let stats = next.attributes(0, kind, progress.level);
                    next.units[id].progress = progress;
                    next.units[id].hp = stats.hp;
                    next.units[id].mp = stats.mp;
                    next.units[id].soldiers = stats.capacity;
                }
            }
        }
        next.entry_roster = next.roster[0].clone();
        if carry {
            let available = next.formation_available();
            let mut selected: Vec<_> = self
                .entry_formation
                .iter()
                .copied()
                .filter(|id| available.contains(id))
                .take(next.formation_limit())
                .collect();
            if !selected.contains(&formation_rules().leader) {
                selected.insert(0, formation_rules().leader);
            }
            if !selected.is_empty() {
                next.formation = Some(selected);
            }
        }
        next.message = format!("進入 {}", crate::campaign::scenarios()[scenario].name);
        *self = next;
    }

    pub fn next_scenario(&mut self) {
        if self.won == Some(0) {
            self.unlocked = self
                .unlocked
                .max((self.scenario + 1).min(crate::campaign::scenarios().len() - 1));
        }
        if self.won == Some(0) && self.scenario + 1 < crate::campaign::scenarios().len() {
            self.record_current();
            self.start_scenario(self.scenario + 1, true);
        }
    }

    pub fn restart(&mut self) {
        let mut records = self.run_records.clone();
        for record in records.iter_mut().skip(self.scenario) {
            *record = None;
        }
        let entry = self.entry_roster.clone();
        let formation = self.entry_formation.clone();
        self.start_scenario(self.scenario, false);
        if !formation.is_empty() {
            self.formation = Some(formation);
        }
        self.run_records = records;
        self.roster[0] = entry.clone();
        self.entry_roster = entry;
        for id in 0..self.units.len() {
            if self.units[id].side == 0 {
                let kind = self.units[id].kind;
                let progress = self.roster[0][kind];
                let stats = self.attributes(0, kind, progress.level);
                self.units[id].progress = progress;
                self.units[id].hp = stats.hp;
                self.units[id].mp = stats.mp;
                self.units[id].soldiers = stats.capacity;
            }
        }
    }

    fn snapshot(&self) -> SaveData {
        SaveData {
            version: 1,
            scenario: self.scenario,
            unlocked: self.unlocked,
            hold: self.hold,
            losses: self.losses,
            event_rounds: self.event_rounds.clone(),
            mission_state: self.mission_state.clone(),
            decision_choices: self.decision_choices.clone(),
            decision_queue: self.decision_queue.clone(),
            run_records: self.run_records.clone(),
            entry_roster: self.entry_roster.clone(),
            entry_formation: self.entry_formation.clone(),
            battle_items: self.battle_items,
            units: self.units.clone(),
            owner: self.owner.clone(),
            funds: self.funds,
            food: self.food,
            queue: self.queue.clone(),
            roster: self.roster.clone(),
            rest_until: self.rest_until.clone(),
            round: self.round,
            difficulty: self.difficulty,
            won: self.won,
            drawn: self.drawn,
            rng: self.rng,
        }
    }

    pub fn save_game(&mut self, slot: usize) {
        if self.arena.is_some()
            || self.skirmish.is_some()
            || self.is_walking()
            || self.pending.is_some()
            || self.tactics_actor.is_some()
            || !self.decision_queue.is_empty()
            || self.command_mode.is_some()
        {
            self.message = "請返回地圖並完成目前操作後存檔".into();
            return;
        }
        let data = self.snapshot();
        let result = serde_json::to_string(&data)
            .map_err(|e| e.to_string())
            .and_then(|json| crate::save::write(slot, &json));
        self.message = match result {
            Ok(()) => "存檔成功".into(),
            Err(e) => format!("存檔失敗　{e}"),
        };
    }

    pub fn load_game(&mut self, slot: usize) {
        if self.arena.is_some() || self.skirmish.is_some() || self.is_walking() {
            return;
        }
        self.load_armed = false;
        let result = crate::save::read(slot).and_then(|json| self.restore_game(&json));
        self.message = match result {
            Ok(()) => "讀檔成功".into(),
            Err(e) => format!("讀檔失敗　{e}"),
        };
    }

    fn restore_game(&mut self, json: &str) -> Result<(), String> {
        let mut s: SaveData = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if s.scenario >= crate::campaign::scenarios().len()
            || s.unlocked >= crate::campaign::scenarios().len()
        {
            return Err("戰役進度無效".into());
        }
        if s.scenario != self.scenario {
            let mut replacement = Self::for_scenario(s.scenario);
            replacement.unlocked = self.unlocked.max(s.unlocked);
            replacement.profile_saved = self.profile_saved;
            replacement.best_ranks = self.best_ranks.clone();
            replacement.ending_history = self.ending_history.clone();
            replacement.restore_game(json)?;
            *self = replacement;
            return Ok(());
        }
        let scenario = &crate::campaign::scenarios()[self.scenario];
        if !s.entry_formation.is_empty()
            && (s.entry_formation.first() != Some(&self.formation_leader())
                || s.entry_formation.len() > self.formation_limit()
                || s.entry_formation
                    .iter()
                    .any(|id| !self.formation_available().contains(id))
                || s.entry_formation
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len()
                    != s.entry_formation.len())
        {
            return Err("出戰編隊資料無效".into());
        }
        if s.run_records.is_empty() {
            s.run_records = vec![None; crate::campaign::scenarios().len()];
        }
        if !Self::valid_records(&s.run_records) {
            return Err("戰役回顧資料無效".into());
        }
        if s.event_rounds.is_empty() {
            s.event_rounds = vec![0; scenario.events.len()];
        }
        if s.mission_state.is_empty() {
            s.mission_state = vec![0; scenario.missions.len()];
        }
        if s.event_rounds.len() != scenario.events.len()
            || s.mission_state.len() != scenario.missions.len()
            || s.event_rounds.iter().any(|&r| r > s.round)
            || s.mission_state
                .iter()
                .any(|&r| r < -2 || r as i64 > s.round as i64)
        {
            return Err("戰報資料無效".into());
        }
        if s.decision_choices.is_empty() {
            s.decision_choices = vec![-1; scenario.decisions.len()];
        }
        if s.decision_choices.len() != scenario.decisions.len()
            || s.decision_choices
                .iter()
                .zip(&scenario.decisions)
                .any(|(&c, d)| c < -1 || c >= d.choices.len() as i32)
            || s.decision_queue
                .iter()
                .any(|&id| id >= scenario.decisions.len() || s.decision_choices[id] != -1)
            || s.decision_queue
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != s.decision_queue.len()
        {
            return Err("戰役抉擇資料無效".into());
        }
        let size = self.data.width * self.data.height;
        // Version 1 saves made before the roster expansion contain five entries.
        if s.roster.len() == 2 && s.rest_until.len() == 2 {
            for side in 0..2 {
                if s.roster[side].len() == 5 && s.rest_until[side].len() == 5 {
                    s.roster[side].resize(self.data.units.len(), Progress::default());
                    s.rest_until[side].resize(self.data.units.len(), 0);
                }
            }
        }
        if s.entry_roster.is_empty() && s.roster.len() == 2 {
            s.entry_roster = s.roster[0].clone();
            if s.entry_roster.len() == 5 {
                s.entry_roster
                    .resize(self.data.units.len(), Progress::default());
            }
        }
        if s.entry_roster.len() != self.data.units.len()
            || s.entry_roster
                .iter()
                .any(|p| !(1..=99).contains(&p.level) || p.exp >= 100)
        {
            return Err("關卡初始名冊無效".into());
        }
        if s.roster.len() != 2
            || s.rest_until.len() != 2
            || s.roster.iter().any(|r| r.len() != self.data.units.len())
            || s.rest_until
                .iter()
                .any(|r| r.len() != self.data.units.len())
        {
            return Err("名冊格式無效".into());
        }
        if s.version != 1
            || s.owner.len() != size
            || s.round == 0
            || s.difficulty >= self.data.commanders.len()
            || s.won.is_some_and(|side| side > 1)
            || s.owner.iter().flatten().any(|&side| side > 1)
            || s.units.iter().any(|u| {
                u.side > 1
                    || u.kind >= self.data.units.len()
                    || u.pos >= size
                    || !(1..=99).contains(&u.progress.level)
                    || u.progress.exp >= 100
                    || u.hp == 0
                    || u.soldiers == 0
            })
            || s.queue.iter().any(|o| {
                o.side > 1
                    || o.kind >= self.data.units.len()
                    || !self.data.barracks.contains(&o.site)
            })
            || s.roster
                .iter()
                .flatten()
                .any(|p| !(1..=99).contains(&p.level) || p.exp >= 100)
        {
            return Err("存檔格式或資料無效".into());
        }
        let mut positions = std::collections::HashSet::new();
        if s.units.iter().any(|u| !positions.insert(u.pos)) {
            return Err("部隊位置重複".into());
        }
        for u in &mut s.units {
            u.visual_pos = Vec2::new(
                (u.pos % self.data.width) as f32,
                (u.pos / self.data.width) as f32,
            );
            u.route.clear();
        }
        self.unlocked = self.unlocked.max(s.unlocked).max(s.scenario);
        self.hold = s.hold;
        self.losses = s.losses;
        self.event_rounds = s.event_rounds;
        self.mission_state = s.mission_state;
        self.decision_choices = s.decision_choices;
        self.decision_queue = s.decision_queue;
        self.decision_selection = None;
        self.run_records = s.run_records;
        self.entry_roster = s.entry_roster;
        self.entry_formation = s.entry_formation;
        self.formation = None;
        self.review_open = false;
        self.review_index = 0;
        self.journal_open = false;
        self.journal_unread = false;
        self.briefing = false;
        self.result_dismissed = false;
        self.result_recorded = false;
        self.units = s.units;
        self.owner = s.owner;
        self.funds = s.funds;
        self.food = s.food;
        self.queue = s.queue;
        self.roster = s.roster;
        self.rest_until = s.rest_until;
        self.round = s.round;
        self.difficulty = s.difficulty;
        self.won = s.won;
        self.drawn = s.drawn;
        self.rng = s.rng;
        self.selected = None;
        self.command_mode = None;
        self.preview_origin = None;
        self.command_index = 0;
        self.cursor = self.data.bases[0] + 1;
        self.skirmish = None;
        self.map_fire = None;
        self.battle_items = s.battle_items;
        self.pending = None;
        self.tactics_actor = None;
        self.tactic_choice = None;
        self.inspected = None;
        self.selected_barracks = self
            .data
            .barracks
            .iter()
            .copied()
            .find(|&p| self.owner[p] == Some(0));
        self.camera = (0, 4);
        self.load_armed = false;
        Ok(())
    }
    pub fn character_name(&self, side: usize, kind: usize) -> &str {
        if side == 0 {
            &self.data.units[kind].name
        } else {
            &self.data.enemy_names[kind]
        }
    }

    pub fn weapon_name(&self, side: usize, kind: usize) -> &str {
        if side == 0 {
            &self.data.units[kind].weapon
        } else {
            &self.data.enemy_weapons[kind]
        }
    }

    pub fn is_walking(&self) -> bool {
        self.units.iter().any(|unit| !unit.route.is_empty())
    }

    pub fn animate_map(&mut self, dt: f32) {
        for unit in &mut self.units {
            let Some(&destination) = unit.route.first() else {
                continue;
            };
            let delta = destination - unit.visual_pos;
            let step = 8. * dt;
            if delta.length() <= step {
                unit.visual_pos = destination;
                unit.route.remove(0);
            } else {
                unit.visual_pos += delta.normalize() * step;
            }
            unit.walk_clock += dt;
        }
    }

    pub fn tick_map_fire(&mut self, dt: f32) {
        if let Some(fire) = &mut self.map_fire {
            fire.elapsed += dt;
            if fire.elapsed >= 1.2 {
                self.map_fire = None;
            }
        }
    }

    fn movement_path(&self, id: usize, target: usize) -> Vec<Vec2> {
        let costs = self.reachable(id);
        if costs[target] == u16::MAX {
            return Vec::new();
        }
        let start = self.units[id].pos;
        let mut current = target;
        let mut path = Vec::new();
        while current != start {
            path.push(Vec2::new(
                (current % self.data.width) as f32,
                (current / self.data.width) as f32,
            ));
            let step = if self.data.water.contains(&current) {
                3
            } else if self.data.forest.contains(&current) {
                2
            } else {
                1
            };
            let Some(previous) = self.neighbors(current).find(|&pos| {
                let cost = if pos == start { 0 } else { costs[pos] };
                cost != u16::MAX && cost + step == costs[current]
            }) else {
                return Vec::new();
            };
            current = previous;
        }
        path.reverse();
        path
    }

    pub fn recruitable_kinds(&self) -> Vec<usize> {
        self.data
            .units
            .iter()
            .enumerate()
            .filter_map(|(kind, model)| model.cost.map(|_| kind))
            .collect()
    }

    pub fn income(&self, side: usize) -> (u32, u32) {
        let cities = self
            .data
            .cities
            .iter()
            .filter(|&&pos| self.owner[pos] == Some(side))
            .count() as u32;
        (
            self.data.income * (1 + cities),
            self.data.base_food_income + self.data.city_food_income * cities,
        )
    }

    pub fn production_status(&self) -> String {
        let Some(site) = self
            .selected_barracks
            .filter(|&site| self.owner[site] == Some(0))
        else {
            return "尚無己方兵營，請先佔領兵營".into();
        };
        let location = format!(
            "兵營（{}，{}）",
            site % self.data.width + 1,
            site / self.data.width + 1
        );
        match self.queue.iter().find(|order| order.site == site) {
            Some(order) if order.remaining == 0 => format!("{location}・集結完成，等待空位"),
            Some(order) => format!(
                "{location}・{}集結中，尚需{}回合",
                self.data.units[order.kind].name, order.remaining
            ),
            None => format!("{location}・可招募武將或步兵"),
        }
    }

    pub fn tile_description(&self, pos: usize) -> String {
        let owner = match self.owner[pos] {
            Some(0) => "蜀軍",
            Some(_) => "魏軍",
            None => "中立",
        };
        if self.data.bases.contains(&pos) {
            format!("{owner}主城・呂布駐守・攻陷敵方主城即可獲勝")
        } else if self.data.barracks.contains(&pos) {
            format!("{owner}兵營・佔領後可招募武將或步兵，每座兵營各有一個集結佇列")
        } else if self.data.cities.contains(&pos) {
            format!(
                "{owner}城池・每個己方回合開始產出軍費 {}、糧草 {}",
                self.data.income, self.data.city_food_income
            )
        } else if self.data.forest.contains(&pos) {
            format!(
                "森林・移動消耗 2・守方減傷 {}％",
                self.data.forest_defense_percent
            )
        } else if self.data.water.contains(&pos) {
            "河川・移動消耗 3".into()
        } else {
            "平地・移動消耗 1".into()
        }
    }

    fn spawn(&mut self, side: usize, pos: usize, kind: usize, moved: bool) {
        let progress = self.roster[side][kind];
        let stats = self.attributes(side, kind, progress.level);
        self.units.push(Unit {
            side,
            pos,
            kind,
            hp: stats.hp,
            progress,
            soldiers: stats.capacity,
            mp: stats.mp,
            guard_penalty: 0,
            stunned_until: 0,
            buff_until: 0,
            attack_buff: false,
            move_buff: false,
            defense_buff: false,
            moved,
            visual_pos: Vec2::new(
                (pos % self.data.width) as f32,
                (pos / self.data.width) as f32,
            ),
            walk_clock: 0.,
            route: Vec::new(),
        });
    }

    fn neighbors(&self, pos: usize) -> impl Iterator<Item = usize> {
        let width = self.data.width;
        let x = pos % width;
        [
            (x > 0).then(|| pos - 1),
            (x + 1 < width).then_some(pos + 1),
            (pos >= width).then(|| pos - width),
            (pos + width < self.owner.len()).then_some(pos + width),
        ]
        .into_iter()
        .flatten()
    }

    pub fn reachable(&self, id: usize) -> Vec<u16> {
        let unit = &self.units[id];
        let mut costs = vec![u16::MAX; self.owner.len()];
        if unit.moved {
            return costs;
        }
        let mut pending = BinaryHeap::from([Reverse((0, unit.pos))]);
        while let Some(Reverse((cost, pos))) = pending.pop() {
            if costs[pos] <= cost {
                continue;
            }
            let occupant = self.units.iter().find(|other| other.pos == pos);
            if pos != unit.pos && occupant.is_some_and(|other| other.side == unit.side) {
                continue;
            }
            costs[pos] = cost;
            if pos != unit.pos && occupant.is_some() {
                continue;
            }
            for next in self.neighbors(pos) {
                let step = if self.data.water.contains(&next) {
                    3
                } else if self.data.forest.contains(&next) {
                    2
                } else {
                    1
                };
                if cost + step
                    <= self.data.units[unit.kind].movement + if unit.move_buff { 2 } else { 0 }
                {
                    pending.push(Reverse((cost + step, next)));
                }
            }
        }
        costs[unit.pos] = u16::MAX;
        costs
    }

    pub fn cursor_step(&mut self, dx: i32, dy: i32) {
        let w = self.data.width as i32;
        let h = self.data.height as i32;
        let x = ((self.cursor as i32 % w) + dx).clamp(0, w - 1) as usize;
        let y = ((self.cursor as i32 / w) + dy).clamp(0, h - 1) as usize;
        self.focus_cursor(y * w as usize + x);
    }

    pub fn focus_cursor(&mut self, pos: usize) {
        if pos >= self.owner.len() {
            return;
        }
        self.cursor = pos;
        let x = pos % self.data.width;
        let y = pos / self.data.width;
        if x < self.camera.0 {
            self.camera.0 = x;
        }
        if x >= self.camera.0 + 12 {
            self.camera.0 = (x + 1 - 12).min(12);
        }
        if y < self.camera.1 {
            self.camera.1 = y;
        }
        if y >= self.camera.1 + 8 {
            self.camera.1 = (y + 1 - 8).min(8);
        }
    }

    pub fn map_commands(&self) -> Vec<MapCommand> {
        let Some(id) = self.selected else {
            return Vec::new();
        };
        let u = &self.units[id];
        if u.moved || u.kind == 3 {
            return Vec::new();
        }
        let mut options = Vec::new();
        if self.preview_origin.is_none() {
            options.push(MapCommand::Move);
        }
        if self.can_capture_at(id) {
            options.push(MapCommand::Capture);
        }
        if self.has_adjacent_enemy(id) {
            options.push(MapCommand::Attack);
            options.push(MapCommand::Duel);
            options.push(MapCommand::Tactics);
        }
        if self.owner[u.pos] == Some(u.side) {
            options.push(MapCommand::Supply);
        }
        options.push(MapCommand::Wait);
        options
    }

    pub fn focus_confirm(&mut self, pos: usize) {
        if pos >= self.owner.len() {
            return;
        }
        self.focus_cursor(pos);
        match self.command_mode {
            None => {
                if self.data.barracks.contains(&pos) && self.owner[pos] == Some(0) {
                    self.selected_barracks = Some(pos);
                }
                if let Some(id) = self
                    .units
                    .iter()
                    .position(|u| u.pos == pos && u.side == 0 && !u.moved && u.kind != 3)
                {
                    self.selected = Some(id);
                    self.command_mode = Some(CommandMode::Menu);
                    self.command_index = 0;
                } else {
                    self.selected = None;
                    if !self.units.iter().any(|u| u.pos == pos && u.side == 0) {
                        self.click(pos);
                    }
                }
            }
            Some(CommandMode::Move) => {
                let Some(id) = self.selected else {
                    return;
                };
                if self.reachable(id)[pos] == u16::MAX
                    || self
                        .units
                        .iter()
                        .enumerate()
                        .any(|(i, u)| i != id && u.pos == pos)
                {
                    return;
                }
                if pos != self.units[id].pos {
                    self.preview_origin = Some((id, self.units[id].pos, pos));
                    self.units[id].pos = pos;
                    self.units[id].visual_pos = Vec2::new(
                        (pos % self.data.width) as f32,
                        (pos / self.data.width) as f32,
                    );
                }
                self.command_mode = Some(CommandMode::Menu);
                self.command_index = 0;
            }
            Some(CommandMode::Attack | CommandMode::Duel) => {
                let Some(id) = self.selected else {
                    return;
                };
                let Some(enemy) = self.units.iter().position(|u| {
                    u.pos == pos && u.side != 0 && self.distance(self.units[id].pos, pos) == 1
                }) else {
                    return;
                };
                let duel = self.command_mode == Some(CommandMode::Duel);
                self.finish_map_command();
                if self.won.is_some() {
                    return;
                }
                if duel {
                    self.pending = Some((id, enemy));
                    self.duel_action();
                } else {
                    self.start_skirmish(id, enemy);
                }
            }
            Some(CommandMode::TacticTarget) => {
                let (Some(actor), Some(choice), Some(target)) = (
                    self.tactics_actor,
                    self.tactic_choice,
                    self.units.iter().position(|u| u.pos == pos),
                ) else {
                    return;
                };
                if self.cast_tactic(actor, target, choice) {
                    self.finish_map_command();
                }
            }
            _ => {}
        }
    }

    fn finish_map_command(&mut self) {
        if let Some((_, _, pos)) = self.preview_origin.take() {
            if self.data.bases.contains(&pos) {
                self.capture(0, pos);
            }
        }
        self.command_mode = None;
        self.command_index = 0;
        self.selected = None;
        self.tactics_actor = None;
        self.tactic_choice = None;
    }

    pub fn execute_map_command(&mut self, index: usize) {
        let Some(id) = self.selected else {
            return;
        };
        let Some(command) = self.map_commands().get(index).copied() else {
            return;
        };
        self.command_index = 0;
        match command {
            MapCommand::Move => self.command_mode = Some(CommandMode::Move),
            MapCommand::Capture => {
                if self.can_capture_at(id) {
                    let side = self.units[id].side;
                    let pos = self.units[id].pos;
                    self.capture(side, pos);
                    self.units[id].moved = true;
                    self.finish_map_command();
                    self.message = if side == 0 {
                        "蜀軍已佔領據點"
                    } else {
                        "魏軍已佔領據點"
                    }
                    .into();
                }
            }
            MapCommand::Attack => self.command_mode = Some(CommandMode::Attack),
            MapCommand::Duel => self.command_mode = Some(CommandMode::Duel),
            MapCommand::Tactics => {
                self.open_tactics();
                self.command_mode = Some(CommandMode::Tactics);
            }
            MapCommand::Supply => {
                if self.replenish_unit(id) {
                    self.finish_map_command();
                }
            }
            MapCommand::Wait => {
                self.units[id].moved = true;
                self.finish_map_command();
                self.message = "部隊待機".into();
            }
        }
    }

    fn can_capture_at(&self, id: usize) -> bool {
        self.units.get(id).is_some_and(|u| {
            !u.moved
                && u.kind != 3
                && (self.data.cities.contains(&u.pos) || self.data.barracks.contains(&u.pos))
                && self.owner[u.pos] != Some(u.side)
                && !self
                    .units
                    .iter()
                    .enumerate()
                    .any(|(other, v)| other != id && v.pos == u.pos)
        })
    }

    pub fn command_cancel(&mut self) {
        match self.command_mode {
            Some(CommandMode::Menu) => {
                if let Some((id, pos, _)) = self.preview_origin.take() {
                    self.units[id].pos = pos;
                    self.units[id].visual_pos = Vec2::new(
                        (pos % self.data.width) as f32,
                        (pos / self.data.width) as f32,
                    );
                    self.focus_cursor(pos);
                } else {
                    self.command_mode = None;
                    self.selected = None;
                    return;
                }
                self.command_mode = Some(CommandMode::Menu);
            }
            Some(CommandMode::TacticTarget) => {
                self.tactic_choice = None;
                self.command_mode = Some(CommandMode::Tactics);
            }
            Some(_) => {
                self.tactics_actor = None;
                self.tactic_choice = None;
                self.command_mode = Some(CommandMode::Menu);
            }
            None => {}
        }
        self.command_index = 0;
    }

    pub fn select_map_tactic(&mut self, index: usize) {
        self.choose_tactic(index);
        if self.tactic_choice.is_some() {
            self.command_mode = Some(CommandMode::TacticTarget);
        }
    }

    pub fn click(&mut self, pos: usize) {
        if pos >= self.owner.len() {
            return;
        }
        if let (Some(actor), Some(choice)) = (self.tactics_actor, self.tactic_choice) {
            if let Some(target) = self.units.iter().position(|u| u.pos == pos) {
                self.cast_tactic(actor, target, choice);
            } else {
                self.message = "請選擇有部隊的地格".into();
            }
            return;
        }
        if self.tactics_actor.is_some() {
            return;
        }
        self.inspected = Some(pos);
        let own_barracks = self.data.barracks.contains(&pos) && self.owner[pos] == Some(0);
        if let Some(id) = self
            .units
            .iter()
            .position(|unit| unit.pos == pos && unit.side == 0)
        {
            self.selected = (self.selected != Some(id)).then_some(id);
            if own_barracks {
                self.selected_barracks = Some(pos);
            }
            return;
        }
        if let Some(id) = self.selected {
            if self.reachable(id)[pos] != u16::MAX {
                self.selected = None;
                if let Some(enemy) = self.units.iter().position(|u| u.pos == pos && u.side == 1) {
                    self.pending = Some((id, enemy));
                    self.message = "接敵　[A] 普通攻擊　[D] 單挑　[Esc] 取消".into();
                    return;
                }
                self.advance(id, pos);
                return;
            }
        }
        if own_barracks {
            self.selected_barracks = Some(pos);
            self.selected = None;
        }
    }

    pub fn attributes(&self, side: usize, kind: usize, level: u32) -> Attributes {
        let mut a = self.data.attributes[side][kind];
        let n = level.clamp(1, 99) as f32 - 1.;
        let g = &self.data.growth;
        let grow = |v: u32, rate: f32| (v as f32 * (1. + n * rate)).round() as u32;
        a.hp = grow(a.hp, g.hp);
        a.mp = grow(a.mp, g.mp);
        a.attack = grow(a.attack, g.attack);
        a.defense = grow(a.defense, g.defense);
        a.capacity = grow(a.capacity, g.capacity);
        a
    }

    fn award(&mut self, id: usize, exp: u32) {
        let side = self.units[id].side;
        let kind = self.units[id].kind;
        let old = self.attributes(side, kind, self.units[id].progress.level);
        let p = &mut self.units[id].progress;
        let total = p.exp.saturating_add(exp);
        p.level = (p.level + total / 100).min(99);
        p.exp = if p.level == 99 { 0 } else { total % 100 };
        let progress = *p;
        if !self.data.units[kind].infantry {
            self.roster[side][kind] = progress;
        }
        let new = self.attributes(side, kind, progress.level);
        self.units[id].hp += new.hp - old.hp;
        self.units[id].mp += new.mp - old.mp;
    }

    pub fn cancel_action(&mut self) {
        self.pending = None;
        self.tactics_actor = None;
        self.tactic_choice = None;
        self.message = "蜀軍行動".into();
    }

    pub fn open_tactics(&mut self) {
        if let Some(id) = self.selected {
            if !self.units[id].moved && self.units[id].kind != 3 && self.has_adjacent_enemy(id) {
                self.tactics_actor = Some(id);
                self.tactic_choice = None;
            }
        }
    }

    pub fn choose_tactic(&mut self, choice: usize) {
        if let Some(&index) = self.available_tactics().get(choice) {
            self.tactic_choice = Some(index);
        }
    }

    pub fn available_tactics(&self) -> Vec<usize> {
        let Some(id) = self.tactics_actor else {
            return Vec::new();
        };
        let u = &self.units[id];
        self.data
            .tactics
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.side.is_none_or(|s| s == u.side) && t.kind.is_none_or(|k| k == u.kind)
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn distance(&self, a: usize, b: usize) -> usize {
        let w = self.data.width;
        (a % w).abs_diff(b % w) + (a / w).abs_diff(b / w)
    }

    fn has_adjacent_enemy(&self, id: usize) -> bool {
        self.units.get(id).is_some_and(|u| {
            self.units
                .iter()
                .any(|e| e.side != u.side && self.distance(e.pos, u.pos) == 1)
        })
    }

    pub fn cast_tactic(&mut self, actor: usize, target: usize, choice: usize) -> bool {
        let (Some(a), Some(b), Some(t)) = (
            self.units.get(actor),
            self.units.get(target),
            self.data.tactics.get(choice),
        ) else {
            return false;
        };
        let friendly = matches!(
            t.effect.as_str(),
            "heal" | "defense" | "attack" | "move" | "benevolence" | "dominion"
        );
        if a.moved
            || a.kind == 3
            || !self.has_adjacent_enemy(actor)
            || t.side.is_some_and(|s| s != a.side)
            || t.kind.is_some_and(|k| k != a.kind)
            || a.mp < t.mp
            || self.distance(a.pos, b.pos) > t.range
            || (a.side == b.side) != friendly
            || (t.effect == "water" && !self.data.water.contains(&b.pos))
        {
            self.message = "目標、距離或謀略值不符合條件".into();
            return false;
        }
        let x = self.attributes(a.side, a.kind, a.progress.level);
        let y = self.attributes(b.side, b.kind, b.progress.level);
        let effect = t.effect.clone();
        let name = t.name.clone();
        let cost = t.mp;
        let chance =
            (70 + ((x.intelligence as i32 - y.intelligence as i32) * 8 / 10)).clamp(15, 95);
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        let success = friendly || (self.rng % 100) < chance as u32;
        if success && effect == "fire" {
            self.map_fire = Some(MapFire {
                pos: self.units[target].pos,
                elapsed: 0.,
            });
        }
        self.units[actor].mp -= cost;
        self.units[actor].moved = true;
        if success {
            match effect.as_str() {
                "fire" | "water" | "thunder" => {
                    let percent = match effect.as_str() {
                        "fire" => 20,
                        "water" => 30,
                        _ => 35,
                    };
                    let loss = (self.units[target].soldiers * percent / 100).max(1);
                    self.units[target].soldiers = self.units[target].soldiers.saturating_sub(loss);
                }
                "confuse" => {
                    self.units[target].stunned_until =
                        self.round + u32::from(self.units[target].side == 0)
                }
                "heal" => {
                    self.units[target].hp = (self.units[target].hp + y.hp * 30 / 100).min(y.hp)
                }
                "benevolence" => {
                    let u = &mut self.units[target];
                    u.hp = (u.hp + y.hp * 30 / 100).min(y.hp);
                    u.soldiers = (u.soldiers + y.capacity * 15 / 100).min(y.capacity);
                }
                "dominion" => {
                    let u = &mut self.units[target];
                    u.attack_buff = true;
                    u.defense_buff = true;
                    u.move_buff = false;
                    u.buff_until = self.round + 2;
                }
                "cunning" | "hawk" => {
                    let percent = if effect == "cunning" { 25 } else { 15 };
                    let u = &mut self.units[target];
                    u.soldiers = u
                        .soldiers
                        .saturating_sub((u.soldiers * percent / 100).max(1));
                    u.stunned_until = self.round + u32::from(u.side == 0);
                    if effect == "hawk" {
                        u.mp = u.mp.saturating_sub(15);
                    }
                }
                "defense" | "attack" | "move" => {
                    let u = &mut self.units[target];
                    u.buff_until = self.round + 2;
                    u.defense_buff = effect == "defense";
                    u.attack_buff = effect == "attack";
                    u.move_buff = effect == "move";
                }
                _ => {}
            }
            self.award(actor, 15);
        }
        self.message = format!("{name}　{}", if success { "成功" } else { "失敗" });
        if success && self.units[target].soldiers == 0 {
            self.award(actor, 50);
            self.retire(target);
        }
        self.tactics_actor = None;
        self.tactic_choice = None;
        self.selected = None;
        true
    }

    pub fn duel_action(&mut self) {
        if let Some((a, b)) = self.pending.take() {
            let x = self.attributes(
                self.units[a].side,
                self.units[a].kind,
                self.units[a].progress.level,
            );
            let y = self.attributes(
                self.units[b].side,
                self.units[b].kind,
                self.units[b].progress.level,
            );
            if self.units[b].kind != 3 && y.martial > x.martial + 5 {
                self.units[a].moved = true;
                self.units[b].guard_penalty = 1;
                self.message = "敵將拒絕單挑，本回合行動結束".into();
                return;
            }
            let pos = self.units[b].pos;
            self.advance(a, pos);
        }
    }

    pub fn attack_action(&mut self) {
        if let Some((a, b)) = self.pending.take() {
            self.start_skirmish(a, b);
        }
    }

    fn retire(&mut self, id: usize) {
        let unit = self.units.remove(id);
        self.losses[unit.side] = self.losses[unit.side].saturating_add(1);
        if unit.kind != 3 && !self.data.units[unit.kind].infantry {
            self.roster[unit.side][unit.kind] = unit.progress;
            self.rest_until[unit.side][unit.kind] = self.round + self.data.supply.rest_turns;
        }
        self.selected = None;
    }

    pub fn replenish(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        self.replenish_unit(id);
    }

    fn replenish_unit(&mut self, id: usize) -> bool {
        let u = &self.units[id];
        let side = u.side;
        if u.moved || u.kind == 3 || self.owner[u.pos] != Some(side) {
            if side == 0 {
                self.message = "請選擇己方據點內尚未行動的部隊".into();
            }
            return false;
        }
        let s = &self.data.supply;
        let percent = if self.data.bases.contains(&u.pos) {
            s.base_percent
        } else if self.data.barracks.contains(&u.pos) {
            s.barracks_percent
        } else if self.data.cities.contains(&u.pos) {
            s.city_percent
        } else {
            0
        };
        let cap = self.attributes(u.side, u.kind, u.progress.level).capacity;
        let amount = (cap * percent / 100).min(cap.saturating_sub(u.soldiers));
        let blocks = amount.div_ceil(s.soldier_block);
        let funds = blocks * s.funds_per_block;
        let food = blocks * s.food_per_block;
        if amount == 0 || self.funds[side] < funds || self.food[side] < food {
            if side == 0 {
                self.message = "無需補兵或軍費／糧草不足".into();
            }
            return false;
        }
        self.funds[side] -= funds;
        self.food[side] -= food;
        self.units[id].soldiers += amount;
        self.units[id].moved = true;
        if side == 0 {
            self.message = format!("補充 {amount} 兵力　軍費 −{funds}　糧草 −{food}");
        }
        true
    }

    pub fn damage(&self, a: usize, b: usize, retaliation: bool) -> u32 {
        let attacker = &self.units[a];
        let defender = &self.units[b];
        let x = self.attributes(attacker.side, attacker.kind, attacker.progress.level);
        let y = self.attributes(defender.side, defender.kind, defender.progress.level);
        let attack =
            x.attack as f64 * x.martial as f64 / 100. * if attacker.attack_buff { 1.3 } else { 1. };
        let terrain = if self.data.forest.contains(&defender.pos) {
            0.75
        } else {
            1.
        };
        let defense = y.defense as f64
            * if defender.guard_penalty > 0 { 0.85 } else { 1. }
            * if defender.defense_buff { 1.3 } else { 1. };
        let counter = if retaliation { 0.65 } else { 1. };
        ((attacker.soldiers as f64 * attack / (attack + defense).max(1.) * 0.4 * terrain * counter)
            .round() as u32)
            .max(1)
            .min(defender.soldiers)
    }

    fn advance(&mut self, id: usize, pos: usize) {
        let side = self.units[id].side;
        let route = self.movement_path(id, pos);
        self.units[id].moved = true;
        if let Some(defender) = self.units.iter().position(|unit| unit.pos == pos) {
            let sides = if side == 0 {
                [id, defender]
            } else {
                [defender, id]
            };
            let models = sides.map(|index| self.units[index].kind);
            let hp = std::array::from_fn(|side| {
                (
                    self.units[sides[side]].hp,
                    self.attributes(side, models[side], self.units[sides[side]].progress.level)
                        .hp,
                )
            });
            let weapons = models.map(|kind| self.rules.weapons[kind]);
            self.encounter = Some((id, defender));
            self.arena = Some(Arena::new(
                self.scene_at(pos),
                self.mode_at(pos),
                hp,
                weapons,
                &self.rules,
            ));
            let names = std::array::from_fn::<_, 2, _>(|side| {
                self.character_name(side, models[side]).to_string()
            });
            let weapon_names = std::array::from_fn::<_, 2, _>(|side| {
                self.weapon_name(side, models[side]).to_string()
            });
            if let Some(arena) = &mut self.arena {
                arena.set_difficulty(self.difficulty, &self.rules);
                for side in 0..2 {
                    let kind = models[side];
                    arena.fighters[side].kind = kind;
                    arena.fighters[side].name = names[side].clone();
                    arena.fighters[side].weapon_name = weapon_names[side].clone();
                    arena.fighters[side].sprite = self.data.animations[side][kind].clone();
                    if side == self.units[defender].side && self.data.forest.contains(&pos) {
                        arena.fighters[side].defense_percent = self.data.forest_defense_percent;
                    }
                }
            }
        } else {
            self.units[id].route = route;
            self.units[id].pos = pos;
            self.capture(side, pos);
        }
    }

    pub fn start_practice(&mut self) {
        if self.arena.is_some() || self.is_walking() {
            return;
        }
        let tile = self.inspected.unwrap_or(39);
        let kind = self
            .selected
            .and_then(|id| self.units.get(id))
            .map_or(0, |unit| unit.kind);
        let hp = self.attributes(0, kind, 1).hp;
        let mut arena = Arena::new(
            self.scene_at(tile),
            self.mode_at(tile),
            [(hp, hp); 2],
            [self.rules.weapons[kind]; 2],
            &self.rules,
        );
        arena.set_difficulty(self.difficulty, &self.rules);
        arena.practice = true;
        for side in 0..2 {
            arena.fighters[side].kind = kind;
            arena.fighters[side].name = self.character_name(side, kind).to_string();
            arena.fighters[side].weapon_name = self.weapon_name(side, kind).to_string();
            arena.fighters[side].sprite = self.data.animations[side][kind].clone();
        }
        self.arena = Some(arena);
    }

    pub fn leave_practice(&mut self) {
        if self.arena.as_ref().is_some_and(|arena| arena.practice) {
            self.arena = None;
        }
    }

    pub fn scene_at(&self, pos: usize) -> Scene {
        if self.data.bases.contains(&pos) {
            Scene::Capital
        } else if self.data.barracks.contains(&pos) {
            Scene::Barracks
        } else if self.data.cities.contains(&pos) {
            Scene::City
        } else if self.data.forest.contains(&pos) {
            Scene::Forest
        } else if self.data.water.contains(&pos) {
            Scene::River
        } else {
            Scene::Plains
        }
    }

    pub fn mode_at(&self, _pos: usize) -> Mode {
        self.mode
    }

    pub fn tick_battle(&mut self, dt: f32, controls: Controls) {
        let Some(hp) = self
            .arena
            .as_mut()
            .and_then(|arena| arena.tick(dt, controls))
        else {
            return;
        };
        self.finish_battle(hp);
    }

    fn finish_battle(&mut self, hp: [u32; 2]) {
        let Some((attacker, defender)) = self.encounter.take() else {
            self.arena = None;
            return;
        };
        self.arena = None;
        let side = self.units[attacker].side;
        let pos = self.units[defender].pos;
        self.units[attacker].hp = hp[side];
        self.units[defender].hp = hp[1 - side];
        if hp[side] > 0 && hp[1 - side] == 0 {
            self.award(attacker, 60);
        } else if hp[1 - side] > 0 && hp[side] == 0 {
            self.award(defender, 60);
        }
        let captured = hp[side] > 0 && hp[1 - side] == 0;
        if captured {
            self.units[attacker].pos = pos;
            self.units[attacker].visual_pos = Vec2::new(
                (pos % self.data.width) as f32,
                (pos / self.data.width) as f32,
            );
            self.units[attacker].route.clear();
            self.capture(side, pos);
        }
        for id in (0..self.units.len()).rev() {
            if self.units[id].hp == 0 {
                self.retire(id);
            }
        }
        if self.won.is_none() {
            self.message = if hp.contains(&0) {
                format!("單挑結束　蜀軍體力 {}／魏軍體力 {}", hp[0], hp[1])
            } else {
                format!("時間到　蜀軍體力 {}／魏軍體力 {}", hp[0], hp[1])
            };
            if side == 1 {
                let result = self.message.clone();
                self.continue_cpu();
                if self.won.is_none() && !self.drawn && self.arena.is_none() {
                    self.message = result;
                }
            }
        }
    }

    fn capture(&mut self, side: usize, pos: usize) {
        if self.data.cities.contains(&pos) || self.data.barracks.contains(&pos) {
            self.owner[pos] = Some(side);
        }
        if self.data.barracks.contains(&pos) {
            if let Some(index) = self
                .queue
                .iter()
                .position(|order| order.site == pos && order.side != side)
            {
                let cancelled = self.queue.remove(index);
                self.funds[cancelled.side] += self.data.units[cancelled.kind].cost.unwrap_or(0);
                self.food[cancelled.side] += self.data.units[cancelled.kind].food_cost;
            }
            if side == 0 {
                self.selected_barracks = Some(pos);
            } else if self.selected_barracks == Some(pos) {
                self.selected_barracks = self
                    .data
                    .barracks
                    .iter()
                    .copied()
                    .find(|&site| self.owner[site] == Some(0));
            }
        }
        if pos == self.data.bases[1 - side] {
            self.won = Some(side);
            self.message = format!("{}獲勝！", if side == 0 { "蜀軍" } else { "魏軍" });
        }
    }

    pub fn order(&mut self, side: usize, kind: usize) {
        let site = if side == 0 {
            self.selected_barracks
        } else {
            self.data.barracks.iter().copied().find(|&site| {
                self.owner[site] == Some(side) && !self.queue.iter().any(|order| order.site == site)
            })
        };
        let Some(site) = site else {
            if side == 0 {
                self.message = "尚無己方兵營，請先佔領兵營".into();
            }
            return;
        };
        self.order_at(side, site, kind);
    }

    fn order_at(&mut self, side: usize, site: usize, kind: usize) -> bool {
        if self.arena.is_some() || self.won.is_some() || self.drawn {
            return false;
        }
        let Some(model) = self.data.units.get(kind) else {
            return false;
        };
        if side == 0 && kind != 3 && !model.infantry {
            if !self.formation_available().contains(&kind) {
                self.message = "此武將尚未解鎖".into();
                return false;
            }
            let deployed = self
                .units
                .iter()
                .filter(|u| u.side == 0 && u.kind != 3 && !self.data.units[u.kind].infantry)
                .count();
            let queued = self
                .queue
                .iter()
                .filter(|o| o.side == 0 && o.kind != 3 && !self.data.units[o.kind].infantry)
                .count();
            let resting = self.rest_until[0]
                .iter()
                .enumerate()
                .filter(|&(id, &turn)| turn > 0 && id != 3 && !self.data.units[id].infantry)
                .count();
            if deployed + queued + resting >= self.formation_limit() {
                self.message = "本關武將名額已滿".into();
                return false;
            }
        }
        if self.rest_until[side][kind] > 0 {
            if side == 0 {
                self.message = "武將正在休養，完成後返回主城".into();
            }
            return false;
        }
        if kind != 4
            && (self.units.iter().any(|u| u.side == side && u.kind == kind)
                || self.queue.iter().any(|o| o.side == side && o.kind == kind))
        {
            if side == 0 {
                self.message = "此武將已出陣或集結中".into();
            }
            return false;
        }
        let Some(cost) = model.cost else { return false };
        if !self.data.barracks.contains(&site) || self.owner[site] != Some(side) {
            if side == 0 {
                self.message = "只能在己方兵營招募".into();
            }
            return false;
        }
        if self.queue.iter().any(|order| order.site == site) {
            if side == 0 {
                self.message = "此兵營正在集結，請選擇另一座己方兵營".into();
            }
            return false;
        }
        if self.funds[side] < cost || self.food[side] < model.food_cost {
            if side == 0 {
                self.message = "軍費或糧草不足，請佔領更多城池".into();
            }
            return false;
        }
        let reserved = self.queue.iter().filter(|order| order.side == side).count();
        if self.units.iter().filter(|unit| unit.side == side).count() + reserved >= self.data.limit
        {
            if side == 0 {
                self.message = "出陣名額已滿，集結中的部隊亦佔用名額".into();
            }
            return false;
        }
        self.funds[side] -= cost;
        self.food[side] -= model.food_cost;
        self.queue.push(Order {
            side,
            site,
            kind,
            remaining: model.turns,
        });
        if side == 0 {
            self.message = format!(
                "已招募{}，消耗軍費 {}、糧草 {}，集結需{}回合",
                model.name, cost, model.food_cost, model.turns
            );
        }
        true
    }

    fn deployment_slot(&self, site: usize) -> Option<usize> {
        std::iter::once(site)
            .chain(self.neighbors(site))
            .find(|&pos| {
                !self.units.iter().any(|unit| unit.pos == pos)
                    && !self.data.water.contains(&pos)
                    && (pos == site
                        || (!self.data.bases.contains(&pos)
                            && !self.data.cities.contains(&pos)
                            && !self.data.barracks.contains(&pos)))
            })
    }

    fn begin(&mut self, side: usize) {
        let (funds, food) = self.income(side);
        self.funds[side] += funds;
        self.food[side] += food;
        let maxima: Vec<Attributes> = self
            .units
            .iter()
            .map(|u| self.attributes(u.side, u.kind, u.progress.level))
            .collect();
        for (index, unit) in self.units.iter_mut().enumerate() {
            if unit.side == side {
                unit.moved = unit.stunned_until != 0 && self.round <= unit.stunned_until;
                let owned = self.owner[unit.pos] == Some(side);
                let (heal, mp) = if owned && self.data.bases.contains(&unit.pos) {
                    (self.data.supply.base_heal, self.data.supply.base_mp)
                } else if owned && self.data.cities.contains(&unit.pos) {
                    (self.data.supply.city_heal, self.data.supply.city_mp)
                } else if owned && self.data.barracks.contains(&unit.pos) {
                    (self.data.supply.barracks_heal, 5)
                } else {
                    (0, 5)
                };
                unit.hp = (unit.hp + maxima[index].hp * heal / 100).min(maxima[index].hp);
                unit.mp = (unit.mp + mp).min(maxima[index].mp);
                if self.round >= unit.buff_until {
                    unit.attack_buff = false;
                    unit.defense_buff = false;
                    unit.move_buff = false;
                }
                unit.guard_penalty = unit.guard_penalty.saturating_sub(1);
            }
        }
        let mut index = 0;
        while index < self.queue.len() {
            if self.queue[index].side != side {
                index += 1;
                continue;
            }
            self.queue[index].remaining = self.queue[index].remaining.saturating_sub(1);
            let order = self.queue[index];
            let slot = self.deployment_slot(order.site);
            if let (0, Some(pos)) = (order.remaining, slot) {
                self.spawn(side, pos, order.kind, true);
                self.queue.remove(index);
            } else {
                index += 1;
            }
        }
        for kind in 0..self.data.units.len() {
            let until = self.rest_until[side][kind];
            if until == 0 || self.round < until {
                continue;
            }
            let count = self.units.iter().filter(|u| u.side == side).count()
                + self.queue.iter().filter(|o| o.side == side).count();
            if count >= self.data.limit {
                continue;
            }
            if let Some(pos) = self.deployment_slot(self.data.bases[side]) {
                self.rest_until[side][kind] = 0;
                self.spawn(side, pos, kind, true);
            }
        }
    }

    pub fn end_turn(&mut self) {
        if self.arena.is_some()
            || self.skirmish.is_some()
            || self.won.is_some()
            || self.drawn
            || !self.decision_queue.is_empty()
            || self.command_mode.is_some()
        {
            return;
        }
        self.selected = None;
        self.begin(1);
        self.continue_cpu();
    }

    fn continue_cpu(&mut self) {
        let max_model = self.data.commanders[self.difficulty].max_model;
        while let Some(id) = self
            .units
            .iter()
            .position(|unit| unit.side == 1 && !unit.moved)
        {
            let u = &self.units[id];
            let capacity = self.attributes(u.side, u.kind, u.progress.level).capacity;
            if u.soldiers < capacity * 7 / 10 && self.replenish_unit(id) {
                continue;
            }
            let stats = self.attributes(1, self.units[id].kind, self.units[id].progress.level);
            let strength = (self.units[id].soldiers as f32 / stats.capacity as f32)
                .min(self.units[id].hp as f32 / stats.hp as f32);
            let retreating = strength < self.data.strategy[self.difficulty].retreat;
            if !retreating && self.difficulty >= 1 {
                let special = self
                    .data
                    .tactics
                    .iter()
                    .enumerate()
                    .find(|(_, t)| t.side == Some(1) && t.kind == Some(self.units[id].kind));
                if let Some((choice, tactic)) = special {
                    let target = if tactic.effect == "benevolence" || tactic.effect == "dominion" {
                        let u = &self.units[id];
                        let useful = if tactic.effect == "benevolence" {
                            strength < 0.9
                        } else {
                            !u.attack_buff
                        };
                        useful.then_some(id)
                    } else {
                        self.units
                            .iter()
                            .enumerate()
                            .filter(|(_, u)| u.side == 0)
                            .filter(|(_, u)| {
                                self.distance(self.units[id].pos, u.pos) <= tactic.range
                            })
                            .min_by_key(|(_, u)| u.soldiers)
                            .map(|(i, _)| i)
                    };
                    if let Some(target) = target {
                        if self.cast_tactic(id, target, choice) {
                            continue;
                        }
                    }
                }
            }
            let tactic_target = self
                .units
                .iter()
                .enumerate()
                .filter(|(_, u)| u.side == 0)
                .filter(|(_, u)| {
                    self.distance(self.units[id].pos, u.pos) <= self.data.tactics[0].range
                })
                .min_by_key(|(_, u)| u.soldiers)
                .map(|(i, _)| i);
            if let Some(target) = tactic_target.filter(|_| !retreating) {
                let choice = if self.difficulty >= 2
                    && self.units[id].mp >= self.data.tactics[2].mp
                    && self.units[target].soldiers > 700
                {
                    2
                } else {
                    0
                };
                if self.cast_tactic(id, target, choice) {
                    continue;
                }
            }
            let target = self.strategy_destination(id);
            if let Some(pos) = target {
                if let Some(enemy) = self.units.iter().position(|u| u.pos == pos && u.side == 0) {
                    self.start_skirmish(id, enemy);
                } else {
                    self.advance(id, pos);
                }
            } else {
                self.units[id].moved = true;
            }
            if self.won.is_some() || self.arena.is_some() || self.skirmish.is_some() {
                return;
            }
        }
        let sites: Vec<usize> = self
            .data
            .barracks
            .iter()
            .copied()
            .filter(|&site| self.owner[site] == Some(1))
            .collect();
        for site in sites {
            let kind = self
                .recruitable_kinds()
                .into_iter()
                .filter(|&kind| {
                    kind <= max_model
                        || self.data.units[kind].infantry
                        || (kind == 5 && self.difficulty >= 1)
                        || (kind == 6 && self.difficulty >= 2)
                })
                .filter(|&kind| {
                    self.data.units[kind].infantry
                        || (self.rest_until[1][kind] == 0
                            && !self.units.iter().any(|u| u.side == 1 && u.kind == kind)
                            && !self.queue.iter().any(|o| o.side == 1 && o.kind == kind))
                })
                .filter(|&kind| {
                    self.data.units[kind].cost.unwrap_or(u32::MAX) <= self.funds[1]
                        && self.data.units[kind].food_cost <= self.food[1]
                })
                .max_by_key(|&kind| self.data.units[kind].cost);
            if let Some(kind) = kind {
                self.order_at(1, site, kind);
            }
        }
        self.resolve_campaign_content();
        self.evaluate_objectives();
        if self.won.is_some() {
            return;
        }
        if self.round == 30 {
            let score = |side| {
                let count = self
                    .data
                    .cities
                    .iter()
                    .filter(|&&pos| self.owner[pos] == Some(side))
                    .count();
                let soldiers: u32 = self
                    .units
                    .iter()
                    .filter(|unit| unit.side == side)
                    .map(|unit| unit.soldiers)
                    .sum();
                (count, soldiers)
            };
            self.won = match score(0).cmp(&score(1)) {
                std::cmp::Ordering::Greater => Some(0),
                std::cmp::Ordering::Less => Some(1),
                std::cmp::Ordering::Equal => None,
            };
            self.drawn = self.won.is_none();
            self.message = match self.won {
                Some(0) => "蜀軍城池與兵力評分獲勝",
                Some(_) => "魏軍城池與兵力評分獲勝",
                None => "雙方平手",
            }
            .into();
            return;
        }
        self.queue_decisions();
        self.round += 1;
        self.begin(0);
        self.message = "蜀軍行動".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finish_test_skirmish(game: &mut Game, action: SkirmishAction) {
        for _ in 0..3 {
            if game.skirmish.as_ref().is_none_or(|s| s.finished) {
                break;
            }
            game.skirmish_act(action);
        }
        game.close_skirmish();
    }

    fn select_map_command(game: &mut Game, command: MapCommand) {
        let index = game
            .map_commands()
            .iter()
            .position(|&c| c == command)
            .unwrap();
        game.execute_map_command(index);
    }

    #[test]
    fn map_cursor_and_move_preview_can_be_cancelled_without_capture() {
        let mut game = Game::default();
        let start = game.units[1].pos;
        let dest = start + game.data.width;
        game.focus_confirm(start);
        assert_eq!(game.command_mode, Some(CommandMode::Menu));
        select_map_command(&mut game, MapCommand::Move);
        let owner = game.owner[dest];
        game.focus_confirm(dest);
        assert_eq!(game.units[1].pos, dest);
        assert_eq!(game.owner[dest], owner);
        assert!(!game.units[1].moved);
        game.command_cancel();
        assert_eq!(game.units[1].pos, start);
        assert_eq!(game.command_mode, Some(CommandMode::Menu));
        game.command_cancel();
        assert!(game.command_mode.is_none());
        game.focus_cursor(383);
        assert_eq!(game.camera, (12, 8));
        game.cursor_step(1, 1);
        assert_eq!(game.cursor, 383);
    }

    #[test]
    fn map_move_then_attack_or_wait_commits_once() {
        let mut game = Game::default();
        let start = game.units[1].pos;
        let dest = start + game.data.width;
        let enemy = dest + 1;
        game.units[3].pos = enemy;
        game.focus_confirm(start);
        select_map_command(&mut game, MapCommand::Move);
        game.focus_confirm(dest);
        select_map_command(&mut game, MapCommand::Attack);
        game.focus_confirm(enemy);
        finish_test_skirmish(&mut game, SkirmishAction::Attack);
        assert!(game.command_mode.is_none());
        assert!(game.units[1].moved);
        assert!(game.units[3].soldiers < game.attributes(1, game.units[3].kind, 1).capacity);
        let mut game = Game::default();
        let start = game.units[1].pos;
        let dest = start + game.data.width;
        game.focus_confirm(start);
        select_map_command(&mut game, MapCommand::Move);
        game.focus_confirm(dest);
        select_map_command(&mut game, MapCommand::Wait);
        assert!(game.units[1].moved);
        assert_eq!(game.units[1].pos, dest);
    }

    #[test]
    fn city_and_barracks_require_capture_and_change_owner() {
        for barracks in [false, true] {
            for previous_owner in [None, Some(1)] {
                let mut game = Game::default();
                let sites = if barracks {
                    &game.data.barracks
                } else {
                    &game.data.cities
                };
                let site = *sites.iter().find(|&&p| game.owner[p].is_none()).unwrap();
                game.owner[site] = previous_owner;
                let start = game
                    .neighbors(site)
                    .find(|&p| !game.units.iter().any(|u| u.pos == p))
                    .unwrap();
                game.units[1].pos = start;
                game.focus_confirm(start);
                select_map_command(&mut game, MapCommand::Move);
                game.focus_confirm(site);
                assert_eq!(game.owner[site], previous_owner);
                assert!(game.map_commands().contains(&MapCommand::Capture));
                select_map_command(&mut game, MapCommand::Capture);
                assert_eq!(game.owner[site], Some(0));
                assert!(game.units[1].moved);
                assert!(game.command_mode.is_none());
                game.units[1].moved = false;
                game.focus_confirm(site);
                assert!(!game.map_commands().contains(&MapCommand::Capture));
                if barracks {
                    assert_eq!(game.selected_barracks, Some(site));
                }
            }
        }
    }

    #[test]
    fn waiting_on_neutral_site_does_not_capture_it() {
        let mut game = Game::default();
        let site = *game
            .data
            .cities
            .iter()
            .find(|&&p| game.owner[p].is_none())
            .unwrap();
        let start = game
            .neighbors(site)
            .find(|&p| !game.units.iter().any(|u| u.pos == p))
            .unwrap();
        game.units[1].pos = start;
        game.focus_confirm(start);
        select_map_command(&mut game, MapCommand::Move);
        game.focus_confirm(site);
        select_map_command(&mut game, MapCommand::Wait);
        assert_eq!(game.owner[site], None);
        game.units[1].moved = false;
        game.focus_confirm(site);
        assert!(game.map_commands().contains(&MapCommand::Capture));
    }

    #[test]
    fn map_tactics_can_target_self_after_moving() {
        let mut game = Game::default();
        let start = game.units[1].pos;
        let dest = start + game.data.width;
        game.units[3].pos = dest + 1;
        game.units[1].hp = 1;
        game.focus_confirm(start);
        select_map_command(&mut game, MapCommand::Move);
        game.focus_confirm(dest);
        select_map_command(&mut game, MapCommand::Tactics);
        game.select_map_tactic(4);
        assert_eq!(game.command_mode, Some(CommandMode::TacticTarget));
        game.focus_confirm(dest);
        assert!(game.units[1].hp > 1 && game.units[1].moved);
        assert!(game.command_mode.is_none());
    }

    #[test]
    fn tactics_require_a_cardinal_enemy_and_fire_only_shows_on_hit() {
        let mut game = Game::default();
        let pos = game.units[1].pos;
        game.units[3].pos = pos + game.data.width + 1;
        game.selected = Some(1);
        assert!(!game.map_commands().contains(&MapCommand::Tactics));
        assert!(!game.cast_tactic(1, 1, 5));
        game.units[3].pos = pos + 1;
        assert!(game.map_commands().contains(&MapCommand::Tactics));
        let soldiers = game.units[3].soldiers;
        let mut hits = 0;
        let mut misses = 0;
        for seed in 0..100 {
            game.rng = seed;
            game.units[1].moved = false;
            game.units[1].mp = 100;
            game.units[3].soldiers = soldiers;
            game.map_fire = None;
            assert!(game.cast_tactic(1, 3, 0));
            if let Some(fire) = &game.map_fire {
                assert_eq!(fire.pos, pos + 1);
                hits += 1;
            } else {
                misses += 1;
            }
        }
        assert!(hits > 0 && misses > 0);
    }

    fn example_record(choice: i32, grade: u8, missions: usize) -> crate::campaign::StageRecord {
        crate::campaign::StageRecord {
            grade,
            round: 10,
            losses: 0,
            missions,
            choices: vec![choice, -1, -1],
        }
    }

    #[test]
    fn ending_rules_distinguish_branches_and_incomplete_runs() {
        use crate::campaign::ending_for;
        let stages = |choice, grade, missions| {
            (0..3)
                .map(|_| Some(example_record(choice, grade, missions)))
                .collect::<Vec<_>>()
        };
        assert_eq!(ending_for(&stages(0, 3, 2)), 0);
        assert_eq!(ending_for(&stages(0, 1, 0)), 1);
        assert_eq!(ending_for(&stages(1, 1, 0)), 2);
        let mut mixed = stages(2, 1, 0);
        assert_eq!(ending_for(&mixed), 3);
        mixed[0] = None;
        assert_eq!(ending_for(&mixed), 4);
    }

    #[test]
    fn campaign_records_carry_restart_and_restore() {
        let mut game = Game::default();
        game.won = Some(0);
        game.unlocked = 1;
        game.decision_choices[0] = 1;
        game.record_current();
        game.next_scenario();
        assert!(game.run_records[0].is_some());
        game.award(1, 120);
        game.restart();
        assert_eq!(game.units[1].progress.level, 1);
        assert!(game.run_records[0].is_some());
        assert!(game.run_records[1].is_none());
        let json = serde_json::to_string(&game.snapshot()).unwrap();
        let mut restored = Game::default();
        restored.restore_game(&json).unwrap();
        assert_eq!(restored.run_records[0].as_ref().unwrap().choices[0], 1);
        let mut invalid = serde_json::to_value(restored.snapshot()).unwrap();
        invalid["run_records"][0]["grade"] = serde_json::json!(99);
        assert!(restored.restore_game(&invalid.to_string()).is_err());
    }

    #[test]
    fn final_ending_history_is_deduplicated() {
        let mut game = Game::for_scenario(2);
        game.won = Some(0);
        game.run_records[0] = Some(example_record(1, 1, 0));
        game.run_records[1] = Some(example_record(1, 1, 0));
        game.decision_choices[0] = 1;
        game.record_current();
        assert_eq!(game.current_ending(), Some(2));
        assert_eq!(game.ending_history.len(), 1);
        game.record_current();
        assert_eq!(game.ending_history.len(), 1);
        game.move_review(true);
        assert_eq!(game.review_index, 1);
        game.move_review(true);
        assert_eq!(game.review_index, 0);
    }

    #[test]
    fn legacy_save_has_no_fabricated_campaign_history() {
        let mut game = Game::default();
        let mut save = serde_json::to_value(game.snapshot()).unwrap();
        save.as_object_mut().unwrap().remove("run_records");
        save.as_object_mut().unwrap().remove("entry_roster");
        for side in save["roster"].as_array_mut().unwrap() {
            side.as_array_mut().unwrap().truncate(5);
        }
        for side in save["rest_until"].as_array_mut().unwrap() {
            side.as_array_mut().unwrap().truncate(5);
        }
        game.restore_game(&save.to_string()).unwrap();
        assert!(game.run_records.iter().all(Option::is_none));
    }

    #[test]
    fn decisions_branch_and_apply_effects_once() {
        for (choice, followup) in [(0, 1), (1, 2)] {
            let mut game = Game::default();
            game.round = 3;
            game.queue_decisions();
            game.queue_decisions();
            assert_eq!(game.decision_queue, vec![0]);
            let funds = game.funds[0];
            let food = game.food[0];
            game.select_decision(choice);
            game.confirm_decision();
            assert!(game.decision_queue.is_empty());
            assert_eq!(game.decision_choices[0], choice as i32);
            assert_eq!(
                game.funds[0],
                if choice == 0 { funds - 30 } else { funds + 45 }
            );
            assert_eq!(game.food[0], if choice == 0 { food } else { food - 20 });
            game.confirm_decision();
            game.round = 7;
            game.queue_decisions();
            assert_eq!(game.decision_queue, vec![followup]);
        }
    }

    #[test]
    fn decision_recovery_only_affects_player_units_and_respects_caps() {
        let mut game = Game::default();
        game.round = 3;
        game.units[1].hp = 1;
        game.units[1].soldiers = 1;
        game.units[3].hp = 1;
        let stats = game.attributes(0, game.units[1].kind, game.units[1].progress.level);
        game.queue_decisions();
        game.select_decision(0);
        game.confirm_decision();
        assert_eq!(game.units[1].soldiers, 1 + stats.capacity * 15 / 100);
        assert_eq!(game.units[3].hp, 1);
        assert!(game.units[1].soldiers <= stats.capacity);
    }

    #[test]
    fn decision_costs_and_pending_save_are_validated() {
        let mut game = Game::default();
        game.round = 3;
        game.queue_decisions();
        game.funds[0] = 0;
        game.food[0] = 0;
        assert!(!game.can_choose_decision(0));
        assert!(!game.can_choose_decision(1));
        assert!(game.can_choose_decision(2));
        game.select_decision(0);
        assert_eq!(game.decision_selection, None);
        let json = serde_json::to_string(&game.snapshot()).unwrap();
        let mut restored = Game::default();
        restored.restore_game(&json).unwrap();
        assert_eq!(restored.decision_queue, vec![0]);
        restored.select_decision(2);
        restored.confirm_decision();
        restored.round = 7;
        restored.queue_decisions();
        assert!(restored.decision_queue.is_empty());
        let mut invalid = serde_json::to_value(restored.snapshot()).unwrap();
        invalid["decision_queue"] = serde_json::json!([999]);
        assert!(restored.restore_game(&invalid.to_string()).is_err());
    }

    #[test]
    fn legacy_decision_data_and_content_are_valid() {
        let mut game = Game::default();
        let mut save = serde_json::to_value(game.snapshot()).unwrap();
        save.as_object_mut().unwrap().remove("decision_choices");
        save.as_object_mut().unwrap().remove("decision_queue");
        game.restore_game(&save.to_string()).unwrap();
        assert!(game.decision_choices.iter().all(|&c| c == -1));
        for scenario in crate::campaign::scenarios() {
            for (id, decision) in scenario.decisions.iter().enumerate() {
                assert!(!decision.choices.is_empty() && decision.choices.len() <= 3);
                if let Some(r) = &decision.requires {
                    assert!(r.decision < id);
                    assert!(r.choice < scenario.decisions[r.decision].choices.len());
                }
                assert!(decision
                    .choices
                    .iter()
                    .any(|c| c.cost.funds == 0 && c.cost.food == 0));
            }
        }
    }

    #[test]
    fn campaign_events_and_missions_reward_once_and_survive_save() {
        let mut game = Game::default();
        game.round = 3;
        game.owner[106] = Some(0);
        let funds = game.funds[0];
        let food = game.food[0];
        game.resolve_campaign_content();
        assert_eq!(game.event_rounds, vec![3, 0]);
        assert_eq!(game.mission_state, vec![3, 0]);
        assert_eq!((game.funds[0], game.food[0]), (funds + 120, food + 70));
        game.resolve_campaign_content();
        assert_eq!(game.funds[0], funds + 120);
        let json = serde_json::to_string(&game.snapshot()).unwrap();
        let mut restored = Game::default();
        restored.restore_game(&json).unwrap();
        restored.resolve_campaign_content();
        assert_eq!(restored.funds[0], funds + 120);
        assert_eq!(restored.event_rounds, game.event_rounds);
    }

    #[test]
    fn optional_missions_expire_and_do_not_block_victory() {
        let mut game = Game::default();
        game.round = 5;
        game.losses[0] = 1;
        game.resolve_campaign_content();
        assert_eq!(game.mission_state[1], -1);
        game.round = 8;
        game.resolve_campaign_content();
        assert_eq!(game.mission_state[0], -1);
        assert_eq!(game.won, None);
        game.won = Some(0);
        assert_eq!(game.grade(), 3);
    }

    #[test]
    fn old_saves_initialize_campaign_journal() {
        let mut game = Game::default();
        let mut save = serde_json::to_value(game.snapshot()).unwrap();
        save.as_object_mut().unwrap().remove("event_rounds");
        save.as_object_mut().unwrap().remove("mission_state");
        game.restore_game(&save.to_string()).unwrap();
        assert_eq!(game.event_rounds, vec![0, 0]);
        assert_eq!(game.mission_state, vec![0, 0]);
        save["event_rounds"] = serde_json::json!([999, 0]);
        assert!(game.restore_game(&save.to_string()).is_err());
    }

    #[test]
    fn hold_objectives_require_consecutive_rounds_for_either_side() {
        let mut game = Game::for_scenario(1);
        game.owner[81] = Some(0);
        game.owner[110] = Some(0);
        game.evaluate_objectives();
        assert_eq!(game.hold[0], 1);
        assert_eq!(game.won, None);
        game.owner[110] = Some(1);
        game.evaluate_objectives();
        assert_eq!(game.hold[0], 0);
        game.owner[81] = Some(1);
        game.evaluate_objectives();
        game.evaluate_objectives();
        assert_eq!(game.won, Some(1));
    }

    #[test]
    fn campaign_grade_and_saved_objective_progress() {
        let mut game = Game::for_scenario(2);
        game.hold = [1, 0];
        game.losses = [5, 2];
        game.won = Some(0);
        assert_eq!(game.grade(), 3);
        game.round = 25;
        assert_eq!(game.grade(), 2);
        game.losses[0] = 20;
        assert_eq!(game.grade(), 1);
        game.won = Some(1);
        assert_eq!(game.grade(), 0);
        let json = serde_json::to_string(&game.snapshot()).unwrap();
        let mut restored = Game::default();
        restored.restore_game(&json).unwrap();
        assert_eq!(restored.hold, [1, 0]);
        assert_eq!(restored.losses, [20, 2]);
    }

    #[test]
    fn control_objective_requires_all_sites_at_round_end() {
        let mut game = Game::for_scenario(2);
        for p in [201, 183] {
            game.owner[p] = Some(0);
        }
        game.evaluate_objectives();
        assert_eq!(game.won, None);
        game.owner[254] = Some(0);
        game.evaluate_objectives();
        assert_eq!(game.won, Some(0));
    }

    #[test]
    fn objective_sites_are_control_points() {
        for (id, scenario) in crate::campaign::scenarios().iter().enumerate() {
            let game = Game::for_scenario(id);
            let sites = match &scenario.objective {
                crate::campaign::Objective::Base => continue,
                crate::campaign::Objective::Hold { sites, rounds } => {
                    assert!(*rounds > 0);
                    sites
                }
                crate::campaign::Objective::Control { sites } => sites,
            };
            assert!(!sites.is_empty());
            assert!(sites
                .iter()
                .all(|p| game.data.cities.contains(p) || game.data.barracks.contains(p)));
        }
    }

    #[test]
    fn campaign_maps_have_valid_starts_and_distinct_terrain() {
        let mut previous = None;
        for id in 0..crate::campaign::scenarios().len() {
            let game = Game::for_scenario(id);
            let d = &game.data;
            assert!(d.starting_cities.iter().all(|p| d.cities.contains(p)));
            assert!(d.starting_barracks.iter().all(|p| d.barracks.contains(p)));
            assert!(d.bases[0] % d.width + 1 < d.width);
            assert!(d.bases[1] % d.width > 0);
            assert_ne!(d.bases[0] + 1, d.bases[1] - 1);
            assert!(d
                .forest
                .iter()
                .chain(&d.water)
                .all(|&p| p < d.width * d.height));
            if let Some(ref water) = previous {
                assert_ne!(water, &d.water);
            }
            previous = Some(d.water.clone());
        }
    }

    #[test]
    fn campaign_selection_requires_unlock_and_confirmation() {
        let mut game = Game::default();
        game.open_menu(Menu::Campaign);
        game.choose_menu(1);
        assert_eq!(game.menu_choice, None);
        game.unlocked = 1;
        game.choose_menu(1);
        assert_eq!(game.scenario, 0);
        game.choose_menu(1);
        assert_eq!(game.scenario, 1);
        assert!(game.menu.is_none());
    }

    #[test]
    fn campaign_carries_player_progress_and_restores_map_from_save() {
        let mut game = Game::default();
        game.award(1, 120);
        game.unlocked = 1;
        game.profile_saved = 1;
        game.won = Some(0);
        game.next_scenario();
        assert_eq!(game.scenario, 1);
        assert_eq!(game.units[1].progress.level, 2);
        assert_eq!(game.round, 1);
        let json = serde_json::to_string(&game.snapshot()).unwrap();
        let mut restored = Game::default();
        restored.restore_game(&json).unwrap();
        assert_eq!(restored.scenario, 1);
        assert_eq!(restored.units[1].progress.level, 2);
        assert_eq!(restored.data.bases, game.data.bases);
        assert_eq!(restored.unlocked, 1);
    }

    #[test]
    fn invalid_campaign_save_does_not_replace_game() {
        let mut game = Game::default();
        let mut save = serde_json::to_value(game.snapshot()).unwrap();
        save["scenario"] = serde_json::json!(999);
        assert!(game.restore_game(&save.to_string()).is_err());
        assert_eq!(game.scenario, 0);
    }

    #[test]
    fn exclusive_tactics_are_restricted_and_heal() {
        let mut game = Game::default();
        let pos = game.data.starting_cities[0];
        game.spawn(0, pos, 5, false);
        let id = game.units.len() - 1;
        game.units[3].pos = pos + 1;
        let max_hp = game.attributes(0, 5, 1).hp;
        game.units[id].hp = 1;
        game.selected = Some(id);
        game.tactics_actor = Some(id);
        assert!(game.available_tactics().contains(&8));
        assert!(!game.available_tactics().contains(&10));
        assert!(!game.cast_tactic(id, id, 10));
        assert!(game.cast_tactic(id, id, 8));
        assert_eq!(game.units[id].hp, 1 + max_hp * 30 / 100);
        assert!(game.units[id].moved);
    }

    #[test]
    fn legacy_roster_migrates_without_losing_progress() {
        let mut game = Game::default();
        game.award(1, 120);
        let mut save = serde_json::to_value(game.snapshot()).unwrap();
        for key in ["roster", "rest_until"] {
            for side in save[key].as_array_mut().unwrap() {
                side.as_array_mut().unwrap().truncate(5);
            }
        }
        let json = serde_json::to_string(&save).unwrap();
        game.restore_game(&json).unwrap();
        assert_eq!(game.roster[0].len(), game.data.units.len());
        assert_eq!(game.units[1].progress.level, 2);
    }

    #[test]
    fn supply_costs_resources_and_consumes_action() {
        let mut game = Game::default();
        let city = game.data.starting_cities[0];
        game.units[1].pos = city;
        game.units[1].soldiers = 900;
        game.selected = Some(1);
        game.replenish();
        assert_eq!(game.units[1].soldiers, 1020);
        assert_eq!((game.funds[0], game.food[0]), (280, 110));
        assert!(game.units[1].moved);
        game.replenish();
        assert_eq!(game.units[1].soldiers, 1020);
    }

    #[test]
    fn defeated_general_returns_after_rest_with_progress() {
        let mut game = Game::default();
        game.award(1, 120);
        game.retire(1);
        assert!(!game.order_at(0, game.data.starting_barracks[0], 0));
        game.begin(0);
        assert!(!game.units.iter().any(|u| u.side == 0 && u.kind == 0));
        game.round = 4;
        game.begin(0);
        let u = game
            .units
            .iter()
            .find(|u| u.side == 0 && u.kind == 0)
            .unwrap();
        assert_eq!((u.progress.level, u.progress.exp), (2, 20));
        assert!(u.moved);
    }

    #[test]
    fn snapshot_round_trip_and_reject_invalid_data() {
        let mut game = Game::default();
        game.award(1, 125);
        game.units[1].soldiers = 800;
        game.order(0, 4);
        let json = serde_json::to_string(&game.snapshot()).unwrap();
        let mut restored = Game::default();
        restored.restore_game(&json).unwrap();
        assert_eq!(restored.units[1].soldiers, 800);
        assert_eq!(restored.units[1].progress.level, 2);
        assert_eq!(restored.queue.len(), 1);
        assert!(restored.restore_game("{}").is_err());
        assert_eq!(restored.units[1].soldiers, 800);
    }

    #[test]
    fn tactics_spend_mp_and_action_and_apply_friendly_buff() {
        let mut game = Game::default();
        game.units[3].pos = game.units[1].pos + 1;
        let mp = game.units[1].mp;
        assert!(game.cast_tactic(1, 1, 5));
        assert_eq!(game.units[1].mp, mp - 20);
        assert!(game.units[1].defense_buff && game.units[1].moved);
        assert!(!game.cast_tactic(1, 1, 5));
        game.begin(0);
        assert_eq!(game.units[1].mp, mp - 15);
    }

    #[test]
    fn tactics_reject_invalid_targets_without_cost() {
        let mut game = Game::default();
        let mp = game.units[1].mp;
        assert!(!game.cast_tactic(1, 1, 0));
        assert!(!game.cast_tactic(1, 3, 0));
        assert_eq!(game.units[1].mp, mp);
        assert!(!game.units[1].moved);
    }

    #[test]
    fn hostile_tactic_consumes_action_and_can_damage_troops() {
        let mut game = Game::default();
        game.units[3].pos = game.units[1].pos + 1;
        let soldiers = game.units[3].soldiers;
        let mut hit = false;
        for seed in 0..100 {
            game.rng = seed;
            game.units[1].moved = false;
            game.units[1].mp = 65;
            game.units[3].soldiers = soldiers;
            let before = game.units[3].soldiers;
            assert!(game.cast_tactic(1, 3, 0));
            hit |= game.units[3].soldiers < before;
        }
        assert!(hit);
    }

    #[test]
    fn progression_keeps_fixed_attributes_and_caps_at_99() {
        let mut game = Game::default();
        game.award(1, 125);
        assert_eq!(
            (game.units[1].progress.level, game.units[1].progress.exp),
            (2, 25)
        );
        let a = game.attributes(0, 0, 1);
        let b = game.attributes(0, 0, 99);
        assert_eq!((a.martial, a.intelligence), (b.martial, b.intelligence));
        assert!(b.hp > a.hp && b.capacity > a.capacity);
        game.award(1, 100000);
        assert_eq!(
            (game.units[1].progress.level, game.units[1].progress.exp),
            (99, 0)
        );
    }

    #[test]
    fn normal_attack_reduces_both_armies_and_consumes_action() {
        let mut game = Game::default();
        let before = (game.units[1].soldiers, game.units[3].soldiers);
        game.pending = Some((1, 3));
        game.attack_action();
        assert!(game.skirmish.is_some());
        finish_test_skirmish(&mut game, SkirmishAction::Attack);
        assert!(game.units[1].soldiers < before.0);
        assert!(game.units[3].soldiers < before.1);
        assert!(game.units[1].moved);
        assert!(game.units[1].progress.exp >= 10);
    }

    #[test]
    fn unique_generals_cannot_be_recruited_twice() {
        let mut game = Game::default();
        assert!(!game.order_at(0, game.data.starting_barracks[0], 0));
    }

    #[test]
    fn selected_difficulty_reaches_practice_and_real_encounters_without_hp_boosts() {
        for level in 0..4 {
            let mut game = Game::default();
            game.difficulty = level;
            game.start_practice();
            assert_eq!(
                game.arena.as_ref().unwrap().ai_profile.name,
                game.data.commanders[level].name
            );
            assert_eq!(game.arena.as_ref().unwrap().fighters[1].max_hp, 125);
            game.leave_practice();
            let enemy = game.units[3].pos;
            game.advance(1, enemy);
            assert_eq!(
                game.arena.as_ref().unwrap().ai_profile.name,
                game.data.commanders[level].name
            );
            assert_eq!(game.arena.as_ref().unwrap().fighters[1].max_hp, 135);
        }
    }

    #[test]
    fn every_terrain_selects_the_matching_overhead_encounter() {
        let game = Game::default();
        let examples = [
            (39, Scene::Plains),
            (game.data.forest[0], Scene::Forest),
            (game.data.cities[0], Scene::City),
            (game.data.barracks[0], Scene::Barracks),
            (game.data.bases[0], Scene::Capital),
            (game.data.water[0], Scene::River),
        ];
        for (tile, scene) in examples {
            for attacker in [1, 3] {
                let mut game = Game::default();
                let defender = if attacker == 1 { 3 } else { 1 };
                game.units[defender].pos = tile;
                game.advance(attacker, tile);
                let arena = game.arena.as_ref().unwrap();
                assert_eq!(arena.scene, scene);
                assert!(arena.mode == Mode::Overhead);
            }
        }
    }

    #[test]
    fn practice_uses_inspected_terrain_without_changing_campaign() {
        let mut game = Game::default();
        let health: Vec<_> = game.units.iter().map(|unit| unit.hp).collect();
        let resources = (game.funds, game.food, game.round);
        game.mode = Mode::Overhead;
        game.inspected = Some(game.data.forest[0]);
        game.start_practice();
        assert_eq!(game.arena.as_ref().unwrap().scene, Scene::Forest);
        assert!(game.arena.as_ref().unwrap().practice);
        game.finish_battle([0, 12]);
        assert!(game.arena.is_none());
        assert_eq!(
            health,
            game.units.iter().map(|unit| unit.hp).collect::<Vec<_>>()
        );
        assert_eq!(resources, (game.funds, game.food, game.round));
        game.start_practice();
        game.leave_practice();
        assert!(game.arena.is_none());
    }

    #[test]
    fn encounter_tile_selects_scene_independently_of_battle_mode() {
        for mode in [Mode::Overhead] {
            for forest in [false, true] {
                for attacker in [1, 3] {
                    let mut game = Game::default();
                    game.mode = mode;
                    let tile = if forest { game.data.forest[0] } else { 39 };
                    let defender = if attacker == 1 { 3 } else { 1 };
                    game.units[defender].pos = tile;
                    game.advance(attacker, tile);
                    let arena = game.arena.as_ref().unwrap();
                    assert_eq!(
                        arena.scene,
                        if forest { Scene::Forest } else { Scene::Plains }
                    );
                    assert!(arena.mode == mode);
                    assert_eq!(arena.layout.background, usize::from(forest) + 2);
                }
            }
        }
    }

    #[test]
    fn captures_persist_and_enemy_headquarters_ends_game() {
        let mut game = Game::default();
        let city = game.data.cities[1];
        game.advance(1, city);
        assert_eq!(game.owner[city], Some(0));
        let base = game.data.bases[1];
        game.advance(1, base);
        assert!(game.won.is_none());
        game.finish_battle([21, 0]);
        assert_eq!(game.units[1].hp, 21);
        assert_eq!(game.won, Some(0));
        assert_eq!(game.owner[city], Some(0));
    }

    #[test]
    fn timeout_keeps_positions_and_health_and_resolves_once() {
        let mut game = Game::default();
        let start = game.units[1].pos;
        let enemy = game.units[3].pos;
        game.advance(1, enemy);
        assert_eq!(game.arena.as_ref().unwrap().fighters[0].hp, 125);
        game.finish_battle([12, 31]);
        game.finish_battle([0, 0]);
        assert_eq!((game.units[1].pos, game.units[1].hp), (start, 12));
        assert_eq!((game.units[3].pos, game.units[3].hp), (enemy, 31));
        assert!(game.units[1].moved);
    }

    #[test]
    fn defending_battle_resumes_cpu_turn_without_double_income() {
        let mut game = Game::default();
        game.units[3].pos = game.units[1].pos + 1;
        game.units[2].moved = true;
        game.advance(3, game.units[1].pos);
        game.finish_battle([23, 0]);
        let spent: u32 = game
            .queue
            .iter()
            .filter(|o| o.side == 1)
            .map(|o| game.data.units[o.kind].cost.unwrap_or(0))
            .sum();
        assert_eq!(game.funds[1] + spent, 300);
        assert_eq!(game.rest_until[1][0], 4);
        assert_eq!(game.round, 2);
        assert_eq!(game.units[1].hp, 23);
    }

    #[test]
    fn occupied_friendly_tiles_block_paths() {
        let game = Game::default();
        let costs = game.reachable(1);
        assert_eq!(costs[game.data.bases[0]], u16::MAX);
        assert_eq!(costs[game.units[1].pos + 1], 1);
    }

    #[test]
    fn map_walk_finishes_on_the_logical_tile_without_changing_health() {
        let mut game = Game::default();
        let start = game.units[1].visual_pos;
        let target = game.units[1].pos + 2;
        game.click(game.units[1].pos);
        game.click(target);
        assert_eq!(game.units[1].pos, target);
        assert_eq!(game.units[1].visual_pos, start);
        assert!(game.is_walking());
        for _ in 0..120 {
            game.animate_map(1. / 60.);
        }
        assert!(!game.is_walking());
        assert_eq!(
            game.units[1].visual_pos,
            Vec2::new(
                (target % game.data.width) as f32,
                (target / game.data.width) as f32
            )
        );
        assert_eq!(game.units[1].hp, 125);
    }

    #[test]
    fn production_debits_once_and_new_units_wait() {
        let mut game = Game::default();
        game.units[1].kind = 1;
        game.order(0, 0);
        game.order(0, 0);
        assert_eq!(game.funds[0], 200);
        game.begin(0);
        assert_eq!(game.funds[0], 300);
        assert!(game.units.last().unwrap().moved);
        game.begin(0);
        assert!(!game.units.last().unwrap().moved);
    }

    #[test]
    fn cities_pay_both_resources_only_at_the_owners_turn_start() {
        let mut game = Game::default();
        let city = game.data.cities[1];
        game.capture(0, city);
        game.capture(0, city);
        assert_eq!((game.funds[0], game.food[0]), (300, 120));
        assert_eq!(game.income(0), (150, 80));
        game.begin(0);
        assert_eq!((game.funds[0], game.food[0]), (450, 200));
        game.capture(1, city);
        assert_eq!(game.income(0), (100, 50));
        game.begin(0);
        assert_eq!((game.funds[0], game.food[0]), (550, 250));
    }

    #[test]
    fn barracks_have_independent_queues_and_can_recruit_infantry() {
        let mut game = Game::default();
        game.units[1].kind = 1;
        let first = game.data.starting_barracks[0];
        let second = game.data.barracks[3];
        game.capture(0, second);
        assert!(game.order_at(0, first, 0));
        assert!(game.order_at(0, second, 4));
        let resources = (game.funds[0], game.food[0]);
        assert!(!game.order_at(0, first, 1));
        assert_eq!((game.funds[0], game.food[0]), resources);
        assert_eq!(game.queue.len(), 2);
        game.begin(0);
        assert!(game.queue.is_empty());
        assert_eq!(game.units.len(), 6);
        assert_eq!(game.units.last().unwrap().kind, 4);
        assert!(game.units.last().unwrap().moved);
    }

    #[test]
    fn losing_barracks_cancels_and_refunds_once_and_disables_recruitment() {
        let mut game = Game::default();
        let site = game.data.starting_barracks[0];
        assert!(game.order_at(0, site, 1));
        assert_eq!((game.funds[0], game.food[0]), (100, 80));
        game.capture(1, site);
        assert_eq!((game.funds[0], game.food[0]), (300, 120));
        game.capture(1, site);
        assert!(game.queue.is_empty());
        assert!(game.selected_barracks.is_none());
        game.order(0, 4);
        assert!(!game.order_at(0, game.data.bases[0], 4));
        assert_eq!((game.funds[0], game.food[0]), (300, 120));
    }

    #[test]
    fn food_and_reserved_unit_limit_are_checked_before_any_deduction() {
        let mut game = Game::default();
        let site = game.data.starting_barracks[0];
        game.food[0] = 14;
        assert!(!game.order_at(0, site, 4));
        assert_eq!((game.funds[0], game.food[0]), (300, 14));
        game.food[0] = 120;
        game.data.limit = 3;
        let second = game.data.barracks[3];
        game.capture(0, second);
        assert!(game.order_at(0, site, 4));
        assert!(!game.order_at(0, second, 4));
        assert_eq!(game.queue.len(), 1);
        assert_eq!((game.funds[0], game.food[0]), (240, 105));
    }

    #[test]
    fn blocked_deployment_waits_without_charging_again() {
        let mut game = Game::default();
        let site = game.data.starting_barracks[0];
        assert!(game.order_at(0, site, 4));
        let neighbors: Vec<usize> = std::iter::once(site).chain(game.neighbors(site)).collect();
        for pos in neighbors {
            if !game.units.iter().any(|unit| unit.pos == pos) {
                game.spawn(0, pos, 4, false);
            }
        }
        game.begin(0);
        assert_eq!(game.queue[0].remaining, 0);
        assert_eq!((game.funds[0], game.food[0]), (340, 155));
        game.units.retain(|unit| unit.pos != site + 1);
        game.begin(0);
        assert!(game.queue.is_empty());
        assert_eq!((game.funds[0], game.food[0]), (440, 205));
        assert_eq!(game.units.last().unwrap().pos, site + 1);
        assert!(game.units.last().unwrap().moved);
    }

    #[test]
    fn forest_protection_belongs_to_the_defender_and_preserves_real_hp() {
        let mut game = Game::default();
        let forest = game.data.forest[2];
        game.units[3].pos = forest;
        game.advance(1, forest);
        let duel = game.arena.as_ref().unwrap();
        assert_eq!(duel.fighters[0].defense_percent, 0);
        assert_eq!(duel.fighters[1].defense_percent, 25);
        game.finish_battle([21, 0]);
        assert_eq!(game.units[1].hp, 21);
        assert_eq!(game.units[1].pos, forest);

        let mut game = Game::default();
        game.units[1].pos = forest;
        game.advance(3, forest);
        let duel = game.arena.as_ref().unwrap();
        assert_eq!(duel.fighters[0].defense_percent, 25);
        assert_eq!(duel.fighters[1].defense_percent, 0);
    }

    #[test]
    fn guardian_cannot_move_or_be_ordered() {
        let mut game = Game::default();
        assert!(game.reachable(0).iter().all(|&cost| cost == u16::MAX));
        game.order(0, 3);
        assert!(game.queue.is_empty());
    }

    #[test]
    fn a_match_finishes_even_when_blue_passes_every_turn() {
        let mut game = Game::default();
        for _ in 0..30 {
            if game.won.is_some() || game.drawn {
                break;
            }
            while !game.decision_queue.is_empty() {
                let id = game.decision_queue[0];
                let choice = if id == 0 { 2 } else { 1 };
                game.select_decision(choice);
                game.confirm_decision();
            }
            game.end_turn();
            while game.arena.is_some() || game.skirmish.is_some() {
                if game.arena.is_some() {
                    game.finish_battle([0, 20]);
                } else {
                    finish_test_skirmish(&mut game, SkirmishAction::Attack);
                }
            }
        }
        assert!(game.won.is_some() || game.drawn);
        assert!(game.round <= 30);
    }
}
