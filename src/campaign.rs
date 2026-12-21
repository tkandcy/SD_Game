use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct Scenario {
    pub name: String,
    pub description: String,
    pub overrides: serde_json::Value,
    pub story: Vec<String>,
    pub epilogue: String,
    pub objective: Objective,
    pub rank: RankRules,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub missions: Vec<Mission>,
    #[serde(default)]
    pub decisions: Vec<Decision>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Objective {
    Base,
    Control { sites: Vec<usize> },
    Hold { sites: Vec<usize>, rounds: u32 },
}

#[derive(Deserialize)]
pub struct Reward {
    pub funds: u32,
    pub food: u32,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Condition {
    Round { round: u32 },
    Control { sites: Vec<usize> },
    NoLosses { round: u32 },
}

impl Condition {
    pub fn hint(&self, width: usize) -> String {
        match self {
            Self::Round { round } => format!("第 {round} 回合結束"),
            Self::Control { sites } => {
                let points: Vec<_> = sites
                    .iter()
                    .map(|p| format!("({}, {})", p % width + 1, p / width + 1))
                    .collect();
                format!("控制 {}", points.join("、"))
            }
            Self::NoLosses { round } => format!("第 {round} 回合結束時蜀軍零退場"),
        }
    }

    pub fn met(&self, round: u32, losses: u32, owner: &[Option<usize>]) -> bool {
        match self {
            Self::Round { round: target } => round >= *target,
            Self::Control { sites } => {
                !sites.is_empty() && sites.iter().all(|&p| owner.get(p) == Some(&Some(0)))
            }
            Self::NoLosses { round: target } => round >= *target && losses == 0,
        }
    }
}

#[derive(Deserialize)]
pub struct Event {
    pub name: String,
    pub text: String,
    pub trigger: Condition,
    pub reward: Reward,
}

#[derive(Deserialize)]
pub struct Mission {
    pub name: String,
    pub text: String,
    pub condition: Condition,
    pub deadline: u32,
    pub reward: Reward,
}

#[derive(Deserialize)]
pub struct Decision {
    pub name: String,
    pub text: String,
    pub round: u32,
    pub requires: Option<DecisionRequirement>,
    pub choices: Vec<DecisionChoice>,
}

#[derive(Deserialize)]
pub struct DecisionRequirement {
    pub decision: usize,
    pub choice: usize,
}

#[derive(Deserialize)]
pub struct DecisionChoice {
    pub name: String,
    pub text: String,
    pub cost: Reward,
    pub reward: Reward,
    pub heal: u32,
    pub supply: u32,
}

#[derive(Deserialize)]
pub struct Ending {
    pub name: String,
    pub text: Vec<String>,
    #[serde(default)]
    pub min_grade_sum: u32,
    #[serde(default)]
    pub min_missions: usize,
    pub first_choice: Option<i32>,
    #[serde(default)]
    pub min_count: usize,
    #[serde(default)]
    pub fallback: bool,
    #[serde(default)]
    pub partial: bool,
}

pub fn endings() -> &'static [Ending] {
    static DATA: OnceLock<Vec<Ending>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/endings.json"))
            .expect("Invalid assets/endings.json")
    })
}

#[derive(Clone, Serialize, Deserialize)]
pub struct StageRecord {
    pub grade: u8,
    pub round: u32,
    pub losses: u32,
    pub missions: usize,
    pub choices: Vec<i32>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct EndingRecord {
    pub ending: usize,
    pub stages: Vec<Option<StageRecord>>,
}

pub fn ending_for(stages: &[Option<StageRecord>]) -> usize {
    let complete = stages.len() == scenarios().len() && stages.iter().all(Option::is_some);
    let grade_sum: u32 = stages.iter().flatten().map(|s| s.grade as u32).sum();
    let missions: usize = stages.iter().flatten().map(|s| s.missions).sum();
    endings()
        .iter()
        .position(|e| {
            if !complete {
                return e.partial;
            }
            if e.partial {
                return false;
            }
            if e.fallback {
                return true;
            }
            let count = e.first_choice.map_or(0, |c| {
                stages
                    .iter()
                    .flatten()
                    .filter(|s| s.choices.first() == Some(&c))
                    .count()
            });
            grade_sum >= e.min_grade_sum && missions >= e.min_missions && count >= e.min_count
        })
        .expect("Missing campaign ending fallback")
}

#[derive(Deserialize)]
pub struct RankRules {
    pub turns: u32,
    pub losses: u32,
}

impl Scenario {
    pub fn grade(&self, won: bool, round: u32, losses: u32) -> u8 {
        if !won {
            0
        } else if round <= self.rank.turns && losses <= self.rank.losses {
            3
        } else if round <= self.rank.turns * 3 / 2 && losses <= self.rank.losses * 2 {
            2
        } else {
            1
        }
    }

    pub fn objective_text(&self) -> String {
        match &self.objective {
            Objective::Base => "攻陷敵方主城".into(),
            Objective::Control { sites } => {
                format!("回合結束時控制 {} 個指定據點；或攻陷敵方主城", sites.len())
            }
            Objective::Hold { sites, rounds } => format!(
                "同時控制 {} 個指定據點，維持 {} 回合；或攻陷敵方主城",
                sites.len(),
                rounds
            ),
        }
    }
}

pub fn grade_name(grade: u8) -> &'static str {
    match grade {
        3 => "評級 S",
        2 => "評級 A",
        1 => "評級 B",
        _ => "未達勝利",
    }
}

pub fn scenarios() -> &'static [Scenario] {
    static DATA: OnceLock<Vec<Scenario>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/campaign.json"))
            .expect("Invalid assets/campaign.json")
    })
}

pub fn map_data(id: usize) -> String {
    let mut base: serde_json::Value =
        serde_json::from_str(include_str!("../assets/frontier.json")).unwrap();
    let overrides = scenarios()[id]
        .overrides
        .as_object()
        .expect("Invalid scenario overrides");
    for (key, value) in overrides {
        assert!(matches!(
            key.as_str(),
            "bases"
                | "cities"
                | "forest"
                | "water"
                | "barracks"
                | "starting_cities"
                | "starting_barracks"
        ));
        base[key] = value.clone();
    }
    base.to_string()
}
