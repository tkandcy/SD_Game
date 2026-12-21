use serde::Deserialize;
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
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Objective {
    Base,
    Control { sites: Vec<usize> },
    Hold { sites: Vec<usize>, rounds: u32 },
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
