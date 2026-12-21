use super::*;

const RULES: &str = include_str!("../assets/skirmish.json");

#[derive(Deserialize)]
struct Ruleset {
    rounds: u32,
    defend_percent: u32,
    hp_divisor: u32,
}

fn rules() -> &'static Ruleset {
    static RULES_DATA: std::sync::OnceLock<Ruleset> = std::sync::OnceLock::new();
    RULES_DATA.get_or_init(|| serde_json::from_str(RULES).expect("Invalid skirmish rules"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SkirmishAction {
    Attack,
    Defend,
    Fire,
    Heal,
}

impl SkirmishAction {
    pub const ALL: [Self; 4] = [Self::Attack, Self::Defend, Self::Fire, Self::Heal];
    pub fn name(self) -> &'static str {
        match self {
            Self::Attack => "攻擊",
            Self::Defend => "防禦",
            Self::Fire => "火計",
            Self::Heal => "治療",
        }
    }
    pub fn cost(self) -> u32 {
        match self {
            Self::Fire => 15,
            Self::Heal => 15,
            _ => 0,
        }
    }
}

pub struct Skirmish {
    pub units: [usize; 2],
    pub attacker_side: usize,
    pub round: u32,
    pub limit: u32,
    pub log: Vec<String>,
    pub finished: bool,
    pub winner: Option<usize>,
}

impl Game {
    pub(super) fn start_skirmish(&mut self, attacker: usize, defender: usize) {
        if self.skirmish.is_some() || self.arena.is_some() {
            return;
        }
        let side = self.units[attacker].side;
        let units = if side == 0 {
            [attacker, defender]
        } else {
            [defender, attacker]
        };
        self.units[attacker].moved = true;
        self.skirmish = Some(Skirmish {
            units,
            attacker_side: side,
            round: 1,
            limit: rules().rounds.max(1),
            log: vec!["普通交戰開始".into()],
            finished: false,
            winner: None,
        });
        self.selected = None;
    }

    pub fn skirmish_can_use(&self, action: SkirmishAction) -> bool {
        self.skirmish
            .as_ref()
            .is_some_and(|s| !s.finished && self.units[s.units[0]].mp >= action.cost())
    }

    fn skirmish_alive(&self, id: usize) -> bool {
        self.units[id].hp > 0 && self.units[id].soldiers > 0
    }

    fn cpu_skirmish_action(&self, id: usize) -> SkirmishAction {
        let u = &self.units[id];
        let stats = self.attributes(u.side, u.kind, u.progress.level);
        if u.hp * 2 < stats.hp && u.mp >= SkirmishAction::Heal.cost() {
            SkirmishAction::Heal
        } else if self.difficulty >= 2 && u.mp >= SkirmishAction::Fire.cost() {
            SkirmishAction::Fire
        } else {
            SkirmishAction::Attack
        }
    }

    fn skirmish_strike(
        &mut self,
        s: &mut Skirmish,
        side: usize,
        action: SkirmishAction,
        defending: bool,
    ) {
        let a = s.units[side];
        let b = s.units[1 - side];
        let name = self.character_name(side, self.units[a].kind).to_string();
        self.units[a].mp -= action.cost();
        match action {
            SkirmishAction::Defend => s.log.push(format!("{name} 防禦")),
            SkirmishAction::Heal => {
                let u = &self.units[a];
                let max = self.attributes(side, u.kind, u.progress.level).hp;
                let old = u.hp;
                self.units[a].hp = (old + max * 30 / 100).min(max);
                s.log
                    .push(format!("{name} 治療，體力 +{}", self.units[a].hp - old));
            }
            SkirmishAction::Attack | SkirmishAction::Fire => {
                let mut loss = if action == SkirmishAction::Fire {
                    let x = self.attributes(side, self.units[a].kind, self.units[a].progress.level);
                    let y =
                        self.attributes(1 - side, self.units[b].kind, self.units[b].progress.level);
                    let chance = (70 + (x.intelligence as i32 - y.intelligence as i32) * 8 / 10)
                        .clamp(15, 95);
                    self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    if self.rng % 100 >= chance as u32 {
                        s.log.push(format!("{name} 火計失敗"));
                        return;
                    }
                    (self.units[b].soldiers / 5).max(1)
                } else {
                    self.damage(a, b, false)
                };
                if defending {
                    loss = (loss * rules().defend_percent.min(100) / 100).max(1);
                }
                loss = loss.min(self.units[b].soldiers);
                let u = &self.units[b];
                let stats = self.attributes(1 - side, u.kind, u.progress.level);
                let hp_loss = (loss as u64 * stats.hp as u64
                    / stats.capacity.max(1) as u64
                    / rules().hp_divisor.max(1) as u64)
                    .max(1) as u32;
                let hp_loss = hp_loss.min(self.units[b].hp);
                self.units[b].soldiers -= loss;
                self.units[b].hp -= hp_loss;
                s.log.push(format!(
                    "{name} {}，敵軍兵力 -{loss}、體力 -{hp_loss}",
                    action.name()
                ));
            }
        }
    }

    pub fn skirmish_act(&mut self, player: SkirmishAction) {
        if !self.skirmish_can_use(player) {
            return;
        }
        let Some(mut s) = self.skirmish.take() else {
            return;
        };
        let cpu = self.cpu_skirmish_action(s.units[1]);
        let actions = [player, cpu];
        for side in [s.attacker_side, 1 - s.attacker_side] {
            if !self.skirmish_alive(s.units[0]) || !self.skirmish_alive(s.units[1]) {
                break;
            }
            self.skirmish_strike(
                &mut s,
                side,
                actions[side],
                actions[1 - side] == SkirmishAction::Defend,
            );
        }
        let alive = s.units.map(|id| self.skirmish_alive(id));
        s.winner = match alive {
            [true, false] => Some(0),
            [false, true] => Some(1),
            _ => None,
        };
        s.finished = s.winner.is_some() || s.round >= s.limit;
        if !s.finished {
            s.round += 1;
        }
        self.skirmish = Some(s);
    }

    pub fn close_skirmish(&mut self) {
        if !self.skirmish.as_ref().is_some_and(|s| s.finished) {
            return;
        }
        let s = self.skirmish.take().unwrap();
        let attacker = s.units[s.attacker_side];
        let defender = s.units[1 - s.attacker_side];
        if let Some(side) = s.winner {
            self.award(s.units[side], 50);
        } else if self.skirmish_alive(attacker) {
            self.award(attacker, 10);
        }
        if s.winner == Some(s.attacker_side) {
            let pos = self.units[defender].pos;
            self.units[attacker].pos = pos;
            self.units[attacker].visual_pos = Vec2::new(
                (pos % self.data.width) as f32,
                (pos / self.data.width) as f32,
            );
            self.capture(s.attacker_side, pos);
        }
        for id in (0..self.units.len()).rev() {
            if !self.skirmish_alive(id) {
                self.retire(id);
            }
        }
        self.message = if let Some(side) = s.winner {
            format!("交戰結束　{}獲勝", if side == 0 { "蜀軍" } else { "魏軍" })
        } else {
            "三回合交戰結束，雙方返回地圖".into()
        };
        if s.attacker_side == 1 && self.won.is_none() {
            self.continue_cpu();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_rounds_preserve_remaining_health_and_soldiers() {
        let mut game = Game::default();
        let before = (game.units[1].hp, game.units[1].soldiers);
        game.start_skirmish(1, 3);
        for round in 1..=3 {
            assert_eq!(game.skirmish.as_ref().unwrap().round, round);
            game.skirmish_act(SkirmishAction::Defend);
        }
        assert!(game.skirmish.as_ref().unwrap().finished);
        let after = (game.units[1].hp, game.units[1].soldiers);
        assert!(after.0 < before.0 && after.1 < before.1);
        game.close_skirmish();
        assert!(game.skirmish.is_none());
        assert_eq!((game.units[1].hp, game.units[1].soldiers), after);
        assert!(game.units[1].moved);
    }

    #[test]
    fn tactics_cost_mp_and_insufficient_mp_does_not_advance() {
        let mut game = Game::default();
        game.start_skirmish(1, 3);
        game.units[1].mp = 0;
        game.skirmish_act(SkirmishAction::Fire);
        assert_eq!(game.skirmish.as_ref().unwrap().round, 1);
        game.units[1].mp = 15;
        game.skirmish_act(SkirmishAction::Fire);
        assert_eq!(game.units[1].mp, 0);
        assert_eq!(game.skirmish.as_ref().unwrap().round, 2);
    }

    #[test]
    fn early_victory_captures_and_resumes_cpu_turn() {
        let mut game = Game::default();
        let target = game.units[1].pos;
        game.units[1].soldiers = 1;
        game.units[2].moved = true;
        game.start_skirmish(3, 1);
        game.skirmish_act(SkirmishAction::Defend);
        assert!(game.skirmish.as_ref().unwrap().finished);
        assert_eq!(game.skirmish.as_ref().unwrap().winner, Some(1));
        let round = game.round;
        game.close_skirmish();
        assert_eq!(game.round, round + 1);
        assert!(game.units.iter().any(|u| u.side == 1 && u.pos == target));
    }

    #[test]
    fn cannot_close_unfinished_combat() {
        let mut game = Game::default();
        game.start_skirmish(1, 3);
        game.close_skirmish();
        assert!(game.skirmish.is_some());
    }
}
