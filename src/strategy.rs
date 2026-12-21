use super::*;

impl Game {
    // Reverse Dijkstra search. Costs are the terrain entered by a moving unit.
    fn distance_field(&self, goal: usize, start: usize) -> Vec<u16> {
        let mut distances = vec![u16::MAX; self.owner.len()];
        let mut occupied = vec![false; self.owner.len()];
        for unit in &self.units {
            occupied[unit.pos] = true;
        }
        let terrain: Vec<u16> = (0..self.owner.len())
            .map(|pos| {
                if self.data.water.contains(&pos) {
                    3
                } else if self.data.forest.contains(&pos) {
                    2
                } else {
                    1
                }
            })
            .collect();
        let mut open = BinaryHeap::from([Reverse((0u16, goal))]);
        while let Some(Reverse((cost, pos))) = open.pop() {
            if distances[pos] <= cost {
                continue;
            }
            distances[pos] = cost;
            let step = terrain[pos];
            for next in self.neighbors(pos) {
                if next != start && next != goal && occupied[next] {
                    continue;
                }
                if cost + step < distances[next] {
                    open.push(Reverse((cost + step, next)));
                }
            }
        }
        distances
    }

    pub(super) fn strategy_destination(&self, id: usize) -> Option<usize> {
        let unit = &self.units[id];
        if unit.kind == 3 || unit.moved {
            return None;
        }
        let profile = &self.data.strategy[self.difficulty];
        let stats = self.attributes(unit.side, unit.kind, unit.progress.level);
        let strength = (unit.soldiers as f32 / stats.capacity.max(1) as f32)
            .min(unit.hp as f32 / stats.hp.max(1) as f32);
        let retreat = strength < profile.retreat;
        let mut goals = Vec::new();
        if retreat {
            for &pos in self
                .data
                .cities
                .iter()
                .chain(&self.data.barracks)
                .chain(&self.data.bases)
            {
                if self.owner[pos] == Some(unit.side) {
                    goals.push((
                        pos,
                        if self.data.bases.contains(&pos) {
                            -2.
                        } else {
                            0.
                        },
                    ));
                }
            }
        } else {
            goals.push((self.data.bases[1 - unit.side], -profile.base));
            let sites = match &crate::campaign::scenarios()[self.scenario].objective {
                crate::campaign::Objective::Hold { sites, .. }
                | crate::campaign::Objective::Control { sites } => sites.as_slice(),
                _ => &[],
            };
            for &pos in sites {
                if self.owner[pos] != Some(unit.side) {
                    goals.push((pos, -profile.barracks - 3.));
                }
            }
            for &pos in &self.data.cities {
                if self.owner[pos] != Some(unit.side) {
                    goals.push((pos, -profile.city));
                }
            }
            for &pos in &self.data.barracks {
                if self.owner[pos] != Some(unit.side) {
                    goals.push((pos, -profile.barracks));
                }
            }
            for enemy in self
                .units
                .iter()
                .filter(|u| u.side != unit.side && u.kind != 3)
            {
                let ratio = enemy.soldiers as f32 / unit.soldiers.max(1) as f32;
                goals.push((enemy.pos, -profile.enemy + ratio.min(4.) * profile.risk));
            }
        }
        let fields: Vec<_> = goals
            .into_iter()
            .map(|(goal, bias)| (self.distance_field(goal, unit.pos), bias))
            .collect();
        let reachable = self.reachable(id);
        let score = |pos: usize| {
            let distance = fields
                .iter()
                .filter(|(d, _)| d[pos] != u16::MAX)
                .map(|(d, bias)| d[pos] as f32 + bias)
                .fold(f32::INFINITY, f32::min);
            if !distance.is_finite() {
                return distance;
            }
            let mut risk = 0.;
            for enemy in self.units.iter().filter(|u| u.side != unit.side) {
                let d = self.distance(enemy.pos, pos);
                if d == 0 {
                    let ratio = enemy.soldiers as f32 / unit.soldiers.max(1) as f32;
                    risk += (ratio - 0.7).max(0.) * profile.risk * 5.;
                    continue;
                }
                if d <= 2 {
                    risk += (enemy.soldiers as f32 / unit.soldiers.max(1) as f32).min(4.)
                        * (3 - d) as f32
                        * profile.risk;
                }
            }
            distance + risk
        };
        let current = score(unit.pos);
        (0..reachable.len())
            .filter(|&pos| reachable[pos] != u16::MAX)
            .map(|pos| (pos, score(pos)))
            .filter(|(_, value)| *value + 0.01 < current)
            .min_by(|a, b| {
                a.1.total_cmp(&b.1)
                    .then(reachable[a.0].cmp(&reachable[b.0]))
            })
            .map(|(pos, _)| pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_accounts_for_occupied_tiles_and_terrain() {
        let mut game = Game::default();
        game.units[1].pos = 1;
        let d = game.distance_field(2, 0);
        assert!(d[0] > 2 && d[0] < u16::MAX);
        assert_eq!(d[2], 0);
    }

    #[test]
    fn injured_cpu_stays_at_owned_supply_site() {
        let mut game = Game::default();
        game.difficulty = 3;
        let site = game.data.starting_cities[1];
        game.units[3].pos = site;
        game.units[3].soldiers = 100;
        assert_eq!(game.strategy_destination(3), None);
    }

    #[test]
    fn difficulty_increases_retreat_and_risk_awareness() {
        let game = Game::default();
        for pair in game.data.strategy.windows(2) {
            assert!(pair[0].retreat < pair[1].retreat);
            assert!(pair[0].risk < pair[1].risk);
        }
    }

    #[test]
    fn four_profiles_play_six_turns_without_duplicate_positions() {
        for difficulty in 0..4 {
            let mut game = Game::default();
            game.difficulty = difficulty;
            for _ in 0..6 {
                if game.won.is_some() || game.drawn {
                    break;
                }
                game.end_turn();
                assert!(game.arena.is_none());
                let mut occupied = std::collections::HashSet::new();
                assert!(game.units.iter().all(|u| occupied.insert(u.pos)));
            }
            assert!(game.round > 1);
        }
    }
}
