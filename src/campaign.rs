use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct Scenario {
    pub name: String,
    pub description: String,
    pub overrides: serde_json::Value,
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
