use crate::battle::{Arena, Controls, Mode, Rules, Scene};
use bevy::prelude::*;
use serde::Deserialize;
use std::{cmp::Reverse, collections::BinaryHeap};

#[derive(Deserialize)]
pub struct Model {
    pub name: String,
    pub weapon: String,
    pub cost: Option<u32>,
    pub food_cost: u32,
    #[serde(default)]
    pub infantry: bool,
    turns: u32,
    hp: u32,
    pub movement: u16,
    power: u32,
}

#[derive(Deserialize)]
pub struct Commander {
    pub name: String,
    attack_bonus: i32,
    avoid_losing: bool,
    max_model: usize,
}

#[derive(Deserialize)]
pub struct Map {
    width: usize,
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
}

pub struct Unit {
    pub side: usize,
    pub pos: usize,
    pub kind: usize,
    pub hp: u32,
    pub moved: bool,
    pub visual_pos: Vec2,
    pub walk_clock: f32,
    pub route: Vec<Vec2>,
}

#[derive(Clone, Copy)]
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
    encounter: Option<(usize, usize)>,
    rules: Rules,
}

impl Default for Game {
    fn default() -> Self {
        let data: Map = serde_json::from_str(include_str!("../assets/frontier.json"))
            .expect("Invalid assets/frontier.json");
        let size = data.width * data.height;
        assert_eq!((data.width, data.height), (12, 8));
        assert!(data
            .bases
            .iter()
            .chain(&data.cities)
            .chain(&data.barracks)
            .chain(&data.water)
            .chain(&data.forest)
            .all(|&pos| pos < size));
        assert_eq!(data.units.len(), 5);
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
            encounter: None,
            rules: Rules::load(),
        };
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

    fn movement_path(&self, id: usize, target: usize) -> Vec<Vec2> {
        let costs = self.reachable(id);
        if costs[target] == u16::MAX {
            return Vec::new();
        }
        let start = self.units[id].pos;
        let mut current = target;
        let mut path = Vec::new();
        while current != start {
            path.push(Vec2::new((current % 12) as f32, (current / 12) as f32));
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
        self.units.push(Unit {
            side,
            pos,
            kind,
            hp: self.data.units[kind].hp,
            moved,
            visual_pos: Vec2::new((pos % 12) as f32, (pos / 12) as f32),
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
                if cost + step <= self.data.units[unit.kind].movement {
                    pending.push(Reverse((cost + step, next)));
                }
            }
        }
        costs[unit.pos] = u16::MAX;
        costs
    }

    pub fn click(&mut self, pos: usize) {
        if pos >= self.owner.len() {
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
                self.advance(id, pos);
                return;
            }
        }
        if own_barracks {
            self.selected_barracks = Some(pos);
            self.selected = None;
        }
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
                (self.units[sides[side]].hp, self.data.units[models[side]].hp)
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
        let hp = self.data.units[kind].hp;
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
        Mode::Overhead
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
        let captured = hp[side] > 0 && hp[1 - side] == 0;
        if captured {
            self.units[attacker].pos = pos;
            self.units[attacker].visual_pos = Vec2::new((pos % 12) as f32, (pos / 12) as f32);
            self.units[attacker].route.clear();
            self.capture(side, pos);
        }
        self.units.retain(|unit| unit.hp > 0);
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
            self.message = format!(
                "{}獲勝！按 R 重新開始",
                if side == 0 { "蜀軍" } else { "魏軍" }
            );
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
        for unit in &mut self.units {
            if unit.side == side {
                unit.moved = false;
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
    }

    pub fn end_turn(&mut self) {
        if self.arena.is_some() || self.won.is_some() || self.drawn {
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
            let costs = self.reachable(id);
            let base = self.data.bases[0];
            let commander = &self.data.commanders[self.difficulty];
            let target = (0..costs.len())
                .filter(|&pos| costs[pos] != u16::MAX)
                .min_by_key(|&pos| {
                    let distance = (pos % 12).abs_diff(base % 12) + (pos / 12).abs_diff(base / 12);
                    let mut score = distance as i32;
                    if let Some(enemy) = self.units.iter().find(|unit| unit.pos == pos) {
                        let attacker = &self.units[id];
                        let turns_to_win = enemy.hp.div_ceil(self.data.units[attacker.kind].power);
                        let incoming = turns_to_win * self.data.units[enemy.kind].power;
                        score += if commander.avoid_losing && incoming >= attacker.hp {
                            48
                        } else {
                            -commander.attack_bonus
                        };
                    }
                    if self.data.cities.contains(&pos) && self.owner[pos] != Some(1) {
                        score -= 8;
                    }
                    if self.data.barracks.contains(&pos) && self.owner[pos] != Some(1) {
                        score -= 10;
                    }
                    if self.data.forest.contains(&pos) {
                        score -= 1;
                    }
                    if pos == base {
                        score -= 32;
                    }
                    (score, costs[pos])
                });
            if let Some(pos) = target {
                self.advance(id, pos);
            } else {
                self.units[id].moved = true;
            }
            if self.won.is_some() || self.arena.is_some() {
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
                .filter(|&kind| kind <= max_model || self.data.units[kind].infantry)
                .filter(|&kind| {
                    self.data.units[kind].cost.unwrap_or(u32::MAX) <= self.funds[1]
                        && self.data.units[kind].food_cost <= self.food[1]
                })
                .max_by_key(|&kind| self.data.units[kind].cost);
            if let Some(kind) = kind {
                self.order_at(1, site, kind);
            }
        }
        if self.round == 30 {
            let score = |side| {
                let count = self
                    .data
                    .cities
                    .iter()
                    .filter(|&&pos| self.owner[pos] == Some(side))
                    .count();
                let hp: u32 = self
                    .units
                    .iter()
                    .filter(|unit| unit.side == side)
                    .map(|unit| unit.hp)
                    .sum();
                (count, hp)
            };
            self.won = match score(0).cmp(&score(1)) {
                std::cmp::Ordering::Greater => Some(0),
                std::cmp::Ordering::Less => Some(1),
                std::cmp::Ordering::Equal => None,
            };
            self.drawn = self.won.is_none();
            self.message = match self.won {
                Some(0) => "蜀軍據點與體力評分獲勝",
                Some(_) => "魏軍據點與體力評分獲勝",
                None => "雙方平手",
            }
            .into();
            return;
        }
        self.round += 1;
        self.begin(0);
        self.message = "蜀軍行動".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            assert_eq!(game.arena.as_ref().unwrap().fighters[1].max_hp, 45);
            game.leave_practice();
            let enemy = game.units[3].pos;
            game.advance(1, enemy);
            assert_eq!(
                game.arena.as_ref().unwrap().ai_profile.name,
                game.data.commanders[level].name
            );
            assert_eq!(game.arena.as_ref().unwrap().fighters[1].max_hp, 45);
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
        assert_eq!(game.arena.as_ref().unwrap().fighters[0].hp, 45);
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
        assert_eq!(game.funds[1], 200);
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
            Vec2::new((target % 12) as f32, (target / 12) as f32)
        );
        assert_eq!(game.units[1].hp, 45);
    }

    #[test]
    fn production_debits_once_and_new_units_wait() {
        let mut game = Game::default();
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
        let neighbors: Vec<usize> = game.neighbors(site).collect();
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
            game.end_turn();
            while game.arena.is_some() {
                game.finish_battle([0, 20]);
            }
        }
        assert!(game.won.is_some() || game.drawn);
        assert!(game.round <= 30);
    }
}
