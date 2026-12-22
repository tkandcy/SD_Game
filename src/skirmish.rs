use super::*;

#[derive(Deserialize)]
struct Ruleset {
    rounds: u32,
    defend_percent: u32,
    hp_divisor: u32,
}

#[cfg(test)]
mod party_tests {
    use super::*;

    #[test]
    fn nearby_supporters_join_up_to_five_and_spend_their_action() {
        let mut game = Game::default();
        let pos = game.units[1].pos;
        for kind in 0..6 {
            game.spawn(0, pos + 24, kind, false);
        }
        game.start_skirmish(1, 3);
        let s = game.skirmish.as_ref().unwrap();
        assert_eq!(s.teams[0].len(), 5);
        assert!(s.teams[0].iter().all(|&id| game.units[id].moved));
        assert!(s.teams[0]
            .iter()
            .skip(1)
            .all(|&id| game.units[id].kind != 3));
    }

    #[test]
    fn individual_orders_and_all_attack_advance_rounds() {
        let mut game = Game::default();
        let pos = game.units[1].pos;
        game.spawn(0, pos + 24, 1, false);
        game.start_skirmish(1, 3);
        game.battle_pick(0);
        game.battle_pick(0);
        assert!(game.battle_ordered(0));
        assert_eq!(game.skirmish.as_ref().unwrap().active, 1);
        game.battle_pick(1);
        assert_eq!(game.skirmish.as_ref().unwrap().round, 2);
    }

    #[test]
    fn retreat_keeps_positions_and_items_are_consumed() {
        let mut game = Game::default();
        let pos = game.units[1].pos;
        game.units[1].hp /= 2;
        game.start_skirmish(1, 3);
        game.battle_pick(4);
        game.battle_pick(0);
        game.battle_pick(0);
        assert_eq!(game.battle_items[0], 1);
        game.battle_pick(5);
        game.close_skirmish();
        assert_eq!(game.units[1].pos, pos);
    }

    #[test]
    fn three_defensive_rounds_end_without_capture() {
        let mut game = Game::default();
        let pos = game.units[1].pos;
        game.start_skirmish(1, 3);
        for _ in 0..3 {
            game.battle_pick(2);
            game.battle_pick(2);
        }
        assert!(game.skirmish.as_ref().unwrap().finished);
        game.close_skirmish();
        assert_eq!(game.units[1].pos, pos);
    }

    #[test]
    fn playback_shows_previous_counts_until_impact_and_auto_can_stop() {
        let mut game = Game::default();
        let before = game.units[3].soldiers;
        game.start_skirmish(1, 3);
        game.battle_pick(1);
        let s = game.skirmish.as_ref().unwrap();
        assert!(s.playing() && s.auto_battle);
        assert_eq!(s.visible_soldiers(3, game.units[3].soldiers), before);
        game.stop_auto_battle();
        game.tick_skirmish(10.);
        let s = game.skirmish.as_ref().unwrap();
        assert!(!s.playing() && !s.auto_battle);
        assert_eq!(s.round, 2);
    }

    #[test]
    fn auto_attack_continues_after_playback() {
        let mut game = Game::default();
        game.start_skirmish(1, 3);
        game.battle_pick(1);
        game.tick_skirmish(10.);
        let s = game.skirmish.as_ref().unwrap();
        assert!(s.playing());
        assert_eq!(s.round, 3);
    }

    #[test]
    fn inspection_can_select_an_ally_and_return_from_enemy_details() {
        let mut game = Game::default();
        game.start_skirmish(1, 3);
        game.battle_pick(3);
        game.battle_pick(5);
        game.battle_pick(0);
        assert!(matches!(
            game.skirmish.as_ref().unwrap().menu,
            BattleMenu::Inspect(1, 0)
        ));
        game.battle_back();
        assert!(matches!(
            game.skirmish.as_ref().unwrap().menu,
            BattleMenu::Enemy
        ));
        game.battle_back();
        game.battle_pick(0);
        game.battle_pick(0);
        assert!(matches!(
            game.skirmish.as_ref().unwrap().menu,
            BattleMenu::Main
        ));
    }

    #[test]
    fn fire_events_distinguish_hits_from_failures() {
        let mut hits = 0;
        let mut misses = 0;
        for seed in 0..100 {
            let mut game = Game::default();
            game.rng = seed;
            game.start_skirmish(1, 3);
            game.battle_pick(2);
            game.battle_pick(0);
            game.battle_pick(0);
            let event = &game.skirmish.as_ref().unwrap().playback[0];
            assert_eq!(event.action, SkirmishAction::Fire);
            if event.hit {
                hits += 1;
            } else {
                misses += 1;
            }
        }
        assert!(hits > 0 && misses > 0);
    }
}

fn rules() -> &'static Ruleset {
    static DATA: std::sync::OnceLock<Ruleset> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/skirmish.json"))
            .expect("Invalid skirmish rules")
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SkirmishAction {
    Attack,
    Defend,
    Fire,
    Heal,
    Item,
}

impl SkirmishAction {
    pub fn name(self) -> &'static str {
        match self {
            Self::Attack => "攻擊",
            Self::Defend => "防禦",
            Self::Fire => "火計",
            Self::Heal => "治療",
            Self::Item => "傷藥",
        }
    }
    pub fn cost(self) -> u32 {
        match self {
            Self::Fire | Self::Heal => 15,
            _ => 0,
        }
    }
    pub fn friendly(self) -> bool {
        matches!(self, Self::Defend | Self::Heal | Self::Item)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BattleMenu {
    Main,
    Strategy,
    General,
    Enemy,
    Inspect(usize, usize),
    Item,
    Target(SkirmishAction),
}

#[derive(Clone, Copy)]
struct Order {
    action: SkirmishAction,
    target: usize,
}

pub struct Skirmish {
    pub units: [usize; 2],
    pub teams: [Vec<usize>; 2],
    pub attacker_side: usize,
    pub round: u32,
    pub limit: u32,
    pub log: Vec<String>,
    pub finished: bool,
    pub winner: Option<usize>,
    pub retreated: bool,
    pub menu: BattleMenu,
    pub active: usize,
    pub cursor: usize,
    pub playback: Vec<BattleEvent>,
    pub playback_time: f32,
    pub auto_battle: bool,
    orders: Vec<Option<Order>>,
}

#[derive(Clone)]
pub struct BattleEvent {
    pub actor: usize,
    pub target: usize,
    pub action: SkirmishAction,
    pub before: u32,
    pub message: String,
    pub round: u32,
    pub hit: bool,
}

impl Skirmish {
    pub const EVENT_SECONDS: f32 = 0.8;
    pub fn playing(&self) -> bool {
        !self.playback.is_empty()
    }
    pub fn event_index(&self) -> usize {
        (self.playback_time / Self::EVENT_SECONDS) as usize
    }
    pub fn current_event(&self) -> Option<&BattleEvent> {
        self.playback.get(self.event_index())
    }
    pub fn visible_soldiers(&self, id: usize, final_count: u32) -> u32 {
        let mut count = final_count;
        for (index, event) in self.playback.iter().enumerate().rev() {
            let hit_time = index as f32 * Self::EVENT_SECONDS + 0.4;
            if event.target == id && self.playback_time < hit_time {
                count = event.before;
            }
        }
        count
    }
}

impl Game {
    pub(super) fn start_skirmish(&mut self, attacker: usize, defender: usize) {
        if self.skirmish.is_some() || self.arena.is_some() {
            return;
        }
        let side = self.units[attacker].side;
        let anchors = if side == 0 {
            [attacker, defender]
        } else {
            [defender, attacker]
        };
        let mut teams: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        for side in 0..2 {
            let anchor = anchors[side];
            let pos = self.units[anchor].pos;
            teams[side].push(anchor);
            let mut nearby: Vec<_> = self
                .units
                .iter()
                .enumerate()
                .filter(|(id, u)| {
                    *id != anchor
                        && u.side == side
                        && u.kind != 3
                        && u.hp > 0
                        && u.soldiers > 0
                        && (side != self.units[attacker].side || !u.moved)
                        && self.distance(pos, u.pos) <= 2
                })
                .map(|(id, u)| (self.distance(pos, u.pos), id))
                .collect();
            nearby.sort_unstable();
            teams[side].extend(nearby.into_iter().take(4).map(|(_, id)| id));
        }
        for &id in &teams[side] {
            self.units[id].moved = true;
        }
        let count = teams[0].len();
        self.skirmish = Some(Skirmish {
            units: anchors,
            teams,
            attacker_side: side,
            round: 1,
            limit: rules().rounds.max(1),
            log: vec!["普通交戰開始".into()],
            finished: false,
            winner: None,
            retreated: false,
            menu: BattleMenu::Main,
            active: 0,
            cursor: 0,
            playback: Vec::new(),
            playback_time: 0.,
            auto_battle: false,
            orders: vec![None; count],
        });
        self.selected = None;
    }

    fn alive(&self, id: usize) -> bool {
        self.units[id].hp > 0 && self.units[id].soldiers > 0
    }

    pub fn battle_targets(&self, action: SkirmishAction) -> Vec<usize> {
        let Some(s) = &self.skirmish else {
            return Vec::new();
        };
        let side = if action.friendly() { 0 } else { 1 };
        s.teams[side]
            .iter()
            .enumerate()
            .filter(|(_, &id)| self.alive(id))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn battle_can_use(&self, action: SkirmishAction) -> bool {
        self.skirmish.as_ref().is_some_and(|s| {
            !s.finished
                && self.alive(s.teams[0][s.active])
                && self.units[s.teams[0][s.active]].mp >= action.cost()
                && (action != SkirmishAction::Item
                    || self.battle_items[0] as usize
                        > s.orders
                            .iter()
                            .enumerate()
                            .filter(|(i, order)| {
                                *i != s.active
                                    && order.is_some_and(|o| o.action == SkirmishAction::Item)
                            })
                            .count())
        })
    }

    pub fn battle_ordered(&self, slot: usize) -> bool {
        self.skirmish
            .as_ref()
            .is_some_and(|s| s.orders.get(slot).is_some_and(Option::is_some))
    }

    pub fn battle_back(&mut self) {
        if let Some(s) = &mut self.skirmish {
            s.cursor = 0;
            s.menu = match s.menu {
                BattleMenu::Target(SkirmishAction::Fire | SkirmishAction::Heal) => {
                    BattleMenu::Strategy
                }
                BattleMenu::Target(SkirmishAction::Item) => BattleMenu::Item,
                BattleMenu::Enemy => BattleMenu::General,
                BattleMenu::Inspect(0, _) => BattleMenu::General,
                BattleMenu::Inspect(_, _) => BattleMenu::Enemy,
                _ => BattleMenu::Main,
            };
        }
    }

    pub fn battle_choices(&self) -> Vec<usize> {
        let Some(s) = &self.skirmish else {
            return Vec::new();
        };
        match s.menu {
            BattleMenu::Main => (0..6).collect(),
            BattleMenu::Strategy => (0..3).collect(),
            BattleMenu::General => {
                let mut choices = self.battle_targets(SkirmishAction::Heal);
                choices.push(5);
                choices
            }
            BattleMenu::Enemy => self.battle_targets(SkirmishAction::Attack),
            BattleMenu::Inspect(0, _) => vec![0, 1],
            BattleMenu::Inspect(_, _) => vec![1],
            BattleMenu::Item => vec![0],
            BattleMenu::Target(action) => self.battle_targets(action),
        }
    }

    pub fn battle_navigate(&mut self, step: i32) {
        let choices = self.battle_choices();
        if choices.is_empty() {
            return;
        }
        let s = self.skirmish.as_mut().unwrap();
        let current = choices.iter().position(|&i| i == s.cursor).unwrap_or(0);
        s.cursor = choices[(current as i32 + step).rem_euclid(choices.len() as i32) as usize];
    }

    pub fn battle_pick(&mut self, index: usize) {
        let Some(s) = &self.skirmish else {
            return;
        };
        if s.finished {
            return;
        }
        let menu = s.menu;
        self.skirmish.as_mut().unwrap().cursor = 0;
        let s = self.skirmish.as_ref().unwrap();
        match menu {
            BattleMenu::Main => match index {
                0 => self.battle_target_menu(SkirmishAction::Attack),
                1 => {
                    let targets = self.battle_targets(SkirmishAction::Attack);
                    let Some(&target) = targets.first() else {
                        return;
                    };
                    if let Some(s) = &mut self.skirmish {
                        s.auto_battle = true;
                        for (i, order) in s.orders.iter_mut().enumerate() {
                            let u = &self.units[s.teams[0][i]];
                            if u.hp > 0 && u.soldiers > 0 {
                                *order = Some(Order {
                                    action: SkirmishAction::Attack,
                                    target,
                                });
                            }
                        }
                    }
                    self.resolve_battle_round();
                }
                2 => self.skirmish.as_mut().unwrap().menu = BattleMenu::Strategy,
                3 => self.skirmish.as_mut().unwrap().menu = BattleMenu::General,
                4 => self.skirmish.as_mut().unwrap().menu = BattleMenu::Item,
                5 => {
                    let s = self.skirmish.as_mut().unwrap();
                    s.retreated = true;
                    s.finished = true;
                    s.log.push("蜀軍撤退，雙方返回地圖".into());
                }
                _ => {}
            },
            BattleMenu::Strategy => match index {
                0 => self.battle_target_menu(SkirmishAction::Fire),
                1 => self.battle_target_menu(SkirmishAction::Heal),
                2 => self.assign_battle_order(SkirmishAction::Defend, s.active),
                _ => {}
            },
            BattleMenu::General => {
                if index == 5 {
                    self.skirmish.as_mut().unwrap().menu = BattleMenu::Enemy;
                } else if s.teams[0].get(index).is_some_and(|&id| self.alive(id)) {
                    let s = self.skirmish.as_mut().unwrap();
                    s.menu = BattleMenu::Inspect(0, index);
                }
            }
            BattleMenu::Enemy => {
                if s.teams[1].get(index).is_some_and(|&id| self.alive(id)) {
                    self.skirmish.as_mut().unwrap().menu = BattleMenu::Inspect(1, index);
                }
            }
            BattleMenu::Inspect(side, slot) => {
                if side == 0 && index == 0 {
                    let s = self.skirmish.as_mut().unwrap();
                    s.active = slot;
                    s.menu = BattleMenu::Main;
                } else if index == 1 {
                    self.battle_back();
                }
            }
            BattleMenu::Item => {
                if index == 0 {
                    self.battle_target_menu(SkirmishAction::Item);
                }
            }
            BattleMenu::Target(action) => {
                if self.battle_targets(action).contains(&index) {
                    self.assign_battle_order(action, index);
                }
            }
        }
    }

    fn battle_target_menu(&mut self, action: SkirmishAction) {
        if self.battle_can_use(action) {
            if let Some(s) = &mut self.skirmish {
                s.menu = BattleMenu::Target(action);
            }
        }
    }

    fn assign_battle_order(&mut self, action: SkirmishAction, target: usize) {
        if !self.battle_can_use(action) {
            return;
        }
        let s = self.skirmish.as_mut().unwrap();
        s.orders[s.active] = Some(Order { action, target });
        let next = (0..s.teams[0].len()).find(|&i| {
            s.orders[i].is_none()
                && self.units[s.teams[0][i]].hp > 0
                && self.units[s.teams[0][i]].soldiers > 0
        });
        if let Some(i) = next {
            s.active = i;
            s.menu = BattleMenu::Main;
        } else {
            self.resolve_battle_round();
        }
    }

    fn cpu_order(&self, s: &Skirmish, id: usize) -> Order {
        let u = &self.units[id];
        let stats = self.attributes(1, u.kind, u.progress.level);
        let (action, side) = if u.hp * 2 < stats.hp && u.mp >= 15 {
            (SkirmishAction::Heal, 1)
        } else if self.difficulty >= 2 && u.mp >= 15 {
            (SkirmishAction::Fire, 0)
        } else {
            (SkirmishAction::Attack, 0)
        };
        let target = s.teams[side]
            .iter()
            .position(|&id| self.alive(id))
            .unwrap_or(0);
        Order { action, target }
    }

    pub fn tick_skirmish(&mut self, dt: f32) {
        let mut repeat = false;
        if let Some(s) = &mut self.skirmish {
            if s.playing() {
                s.playback_time += dt;
                if s.playback_time >= s.playback.len() as f32 * Skirmish::EVENT_SECONDS {
                    s.playback.clear();
                    s.playback_time = 0.;
                    repeat = s.auto_battle && !s.finished;
                    if s.finished {
                        s.auto_battle = false;
                    }
                }
            }
        }
        if repeat {
            self.battle_pick(1);
        }
    }

    pub fn stop_auto_battle(&mut self) {
        if let Some(s) = &mut self.skirmish {
            s.auto_battle = false;
        }
    }

    fn party_strike(
        &mut self,
        s: &mut Skirmish,
        side: usize,
        slot: usize,
        order: Order,
        guards: &[Vec<bool>; 2],
        events: &mut Vec<BattleEvent>,
    ) {
        let a = s.teams[side][slot];
        if !self.alive(a) {
            return;
        }
        let target_side = if order.action.friendly() {
            side
        } else {
            1 - side
        };
        let target = if s.teams[target_side]
            .get(order.target)
            .is_some_and(|&id| self.alive(id))
        {
            order.target
        } else if let Some(i) = s.teams[target_side].iter().position(|&id| self.alive(id)) {
            i
        } else {
            return;
        };
        let b = s.teams[target_side][target];
        let before = self.units[b].soldiers;
        let log_start = s.log.len();
        let name = self.character_name(side, self.units[a].kind).to_string();
        let action = order.action;
        if self.units[a].mp < action.cost()
            || (action == SkirmishAction::Item && self.battle_items[side] == 0)
        {
            return;
        }
        self.units[a].mp -= action.cost();
        match action {
            SkirmishAction::Defend => s.log.push(format!("{name} 防禦")),
            SkirmishAction::Heal | SkirmishAction::Item => {
                if action == SkirmishAction::Item {
                    self.battle_items[side] -= 1;
                }
                let max = self
                    .attributes(
                        target_side,
                        self.units[b].kind,
                        self.units[b].progress.level,
                    )
                    .hp;
                let old = self.units[b].hp;
                self.units[b].hp = (old
                    + max
                        * if action == SkirmishAction::Item {
                            40
                        } else {
                            30
                        }
                        / 100)
                    .min(max);
                s.log.push(format!(
                    "{name} {}，體力 +{}",
                    action.name(),
                    self.units[b].hp - old
                ));
            }
            SkirmishAction::Attack | SkirmishAction::Fire => {
                let mut loss = if action == SkirmishAction::Fire {
                    let x = self.attributes(side, self.units[a].kind, self.units[a].progress.level);
                    let y = self.attributes(
                        target_side,
                        self.units[b].kind,
                        self.units[b].progress.level,
                    );
                    let chance = (70 + (x.intelligence as i32 - y.intelligence as i32) * 8 / 10)
                        .clamp(15, 95);
                    self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    if self.rng % 100 >= chance as u32 {
                        s.log.push(format!("{name} 火計失敗"));
                        events.push(BattleEvent {
                            actor: a,
                            target: b,
                            action,
                            before,
                            message: s.log.last().cloned().unwrap_or_default(),
                            round: s.round,
                            hit: false,
                        });
                        return;
                    }
                    (self.units[b].soldiers / 5).max(1)
                } else {
                    self.damage(a, b, false)
                };
                if guards[target_side][target] {
                    loss = (loss * rules().defend_percent.min(100) / 100).max(1);
                }
                loss = loss.min(self.units[b].soldiers);
                let stats = self.attributes(
                    target_side,
                    self.units[b].kind,
                    self.units[b].progress.level,
                );
                let hp_loss = ((loss as u64 * stats.hp as u64
                    / stats.capacity.max(1) as u64
                    / rules().hp_divisor.max(1) as u64)
                    .max(1) as u32)
                    .min(self.units[b].hp);
                self.units[b].soldiers -= loss;
                self.units[b].hp -= hp_loss;
                s.log.push(format!(
                    "{name} {}，敵兵 -{loss}、體力 -{hp_loss}",
                    action.name()
                ));
            }
        }
        if s.log.len() > log_start {
            events.push(BattleEvent {
                actor: a,
                target: b,
                action,
                before,
                message: s.log.last().cloned().unwrap_or_default(),
                round: s.round,
                hit: matches!(action, SkirmishAction::Attack | SkirmishAction::Fire),
            });
        }
    }

    fn resolve_battle_round(&mut self) {
        let Some(mut s) = self.skirmish.take() else {
            return;
        };
        let cpu: Vec<_> = s.teams[1]
            .iter()
            .map(|&id| self.cpu_order(&s, id))
            .collect();
        let mut orders = [s.orders.clone(), cpu.into_iter().map(Some).collect()];
        let mut events = Vec::new();
        let guards: [Vec<bool>; 2] = std::array::from_fn(|side| {
            orders[side]
                .iter()
                .map(|o| o.is_some_and(|o| o.action == SkirmishAction::Defend))
                .collect()
        });
        for side in [s.attacker_side, 1 - s.attacker_side] {
            for slot in 0..s.teams[side].len() {
                if !s.teams[1 - side].iter().any(|&id| self.alive(id)) {
                    break;
                }
                if let Some(order) = orders[side][slot].take() {
                    self.party_strike(&mut s, side, slot, order, &guards, &mut events);
                }
            }
        }
        let alive = s
            .teams
            .each_ref()
            .map(|team| team.iter().any(|&id| self.alive(id)));
        s.winner = match alive {
            [true, false] => Some(0),
            [false, true] => Some(1),
            _ => None,
        };
        s.finished = s.winner.is_some() || s.round >= s.limit;
        if !s.finished {
            s.round += 1;
            s.orders.fill(None);
            s.active = s.teams[0]
                .iter()
                .position(|&id| self.alive(id))
                .unwrap_or(0);
            s.menu = BattleMenu::Main;
        }
        s.playback = events;
        s.playback_time = 0.;
        self.skirmish = Some(s);
    }

    #[cfg(test)]
    pub fn skirmish_act(&mut self, action: SkirmishAction) {
        let targets = self.battle_targets(action);
        if !self.battle_can_use(action) || targets.is_empty() {
            return;
        }
        if let Some(s) = &mut self.skirmish {
            for (i, order) in s.orders.iter_mut().enumerate() {
                let u = &self.units[s.teams[0][i]];
                if u.hp > 0 && u.soldiers > 0 && u.mp >= action.cost() {
                    *order = Some(Order {
                        action,
                        target: targets[0],
                    });
                } else if u.hp > 0 && u.soldiers > 0 {
                    *order = Some(Order {
                        action: SkirmishAction::Attack,
                        target: 0,
                    });
                }
            }
        }
        self.resolve_battle_round();
    }

    pub fn close_skirmish(&mut self) {
        if !self.skirmish.as_ref().is_some_and(|s| s.finished) {
            return;
        }
        let s = self.skirmish.take().unwrap();
        let attacker = s.units[s.attacker_side];
        let defender = s.units[1 - s.attacker_side];
        if let Some(side) = s.winner {
            if let Some(&id) = s.teams[side].iter().find(|&&id| self.alive(id)) {
                self.award(id, 50);
            }
        } else if !s.retreated && self.alive(attacker) {
            self.award(attacker, 10);
        }
        if s.winner == Some(s.attacker_side) && self.alive(attacker) {
            let pos = self.units[defender].pos;
            self.units[attacker].pos = pos;
            self.units[attacker].visual_pos = Vec2::new(
                (pos % self.data.width) as f32,
                (pos / self.data.width) as f32,
            );
            self.capture(s.attacker_side, pos);
        }
        for id in (0..self.units.len()).rev() {
            if !self.alive(id) {
                self.retire(id);
            }
        }
        self.message = if s.retreated {
            "交戰撤退，部隊返回地圖".into()
        } else if let Some(side) = s.winner {
            format!("交戰結束　{}獲勝", if side == 0 { "蜀軍" } else { "魏軍" })
        } else {
            "三回合交戰結束，雙方返回地圖".into()
        };
        if s.attacker_side == 1 && self.won.is_none() {
            self.continue_cpu();
        }
    }
}
