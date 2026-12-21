use super::*;
use std::{cmp::Reverse, collections::BinaryHeap};

#[derive(Clone, Copy)]
enum Aim {
    Player,
    Obstacle(usize),
    Barrel(usize),
}
impl Default for Aim {
    fn default() -> Self {
        Self::Player
    }
}
#[derive(Default)]
pub(super) struct Brain {
    pub(super) timer: f32,
    route: Vec<Vec2>,
    target: Aim,
    cover: bool,
    threat_age: f32,
    dodge_cooldown: f32,
    evade_left: f32,
    evade_direction: Vec2,
    last_player: Option<Vec2>,
    player_velocity: Vec2,
    pub(super) aim: Vec2,
    pub(super) status: &'static str,
}

pub(super) fn segment_rect(a: Vec2, b: Vec2, rect: Rect) -> Option<f32> {
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    let delta = b - a;
    for (origin, step, min, max) in [
        (a.x, delta.x, rect.min.x, rect.max.x),
        (a.y, delta.y, rect.min.y, rect.max.y),
    ] {
        if step.abs() < 0.0001 {
            if origin < min || origin > max {
                return None;
            }
        } else {
            let one = (min - origin) / step;
            let two = (max - origin) / step;
            low = low.max(one.min(two));
            high = high.min(one.max(two));
            if low > high {
                return None;
            }
        }
    }
    Some(low)
}
fn circle_on_segment(a: Vec2, b: Vec2, center: Vec2, radius: f32) -> bool {
    let ray = b - a;
    let t = ((center - a).dot(ray) / ray.length_squared().max(0.001)).clamp(0., 1.);
    (a + ray * t).distance_squared(center) <= radius * radius
}
impl Arena {
    pub fn cpu_status(&self) -> &'static str {
        self.brain.status
    }
    pub(super) fn clear_line(
        &self,
        a: Vec2,
        b: Vec2,
        pad: f32,
        ignore_wall: Option<usize>,
        ignore_barrel: Option<usize>,
    ) -> bool {
        !self.terrain.iter().enumerate().any(|(i, wall)| {
            Some(i) != ignore_wall && segment_rect(a, b, wall.inflate(pad)).is_some()
        }) && !self.barrels.iter().enumerate().any(|(i, barrel)| {
            barrel.active
                && Some(i) != ignore_barrel
                && circle_on_segment(a, b, barrel.pos, pad + self.combat.barrel_radius)
        })
    }
    pub(super) fn cpu_controls(&mut self, dt: f32) -> Controls {
        if dt > 0. {
            if let Some(previous) = self.brain.last_player {
                let velocity = ((self.fighters[0].pos - previous) / dt).clamp_length_max(350.);
                self.brain.player_velocity = self.brain.player_velocity.lerp(velocity, 0.25);
            }
            self.brain.last_player = Some(self.fighters[0].pos);
        }
        self.brain.timer -= dt;
        let stale = match self.brain.target {
            Aim::Obstacle(i) => i >= self.terrain.len(),
            Aim::Barrel(i) => !self.barrels.get(i).is_some_and(|b| b.active),
            Aim::Player => false,
        };
        if self.brain.timer <= 0. || stale {
            self.plan_cpu();
        }
        let pos = self.fighters[1].pos;
        while self
            .brain
            .route
            .first()
            .is_some_and(|p| p.distance(pos) < 0.5)
        {
            self.brain.route.remove(0);
        }
        let slow = self
            .layout
            .slow_zones
            .iter()
            .filter(|zone| {
                Rect::new(zone.rect[0], zone.rect[1], zone.rect[2], zone.rect[3]).contains(pos)
            })
            .map(|zone| zone.factor)
            .fold(1.0_f32, f32::min);
        let speed =
            self.ai_profile.speed * slow * if self.fighters[1].boost > 0. { 1.4 } else { 1. };
        let mut direction = self.brain.route.first().map_or(Vec2::ZERO, |p| {
            let delta = *p - pos;
            delta.normalize_or_zero() * (delta.length() / (speed * dt).max(0.001)).min(1.)
        });
        let (target, wall, barrel) = match self.brain.target {
            Aim::Player => {
                let travel = pos.distance(self.fighters[0].pos) / self.fighters[1].weapons[0].speed;
                let predicted = (self.fighters[0].pos
                    + self.brain.player_velocity * travel * self.ai_profile.aim_lead)
                    .clamp(
                        Vec2::splat(RADIUS),
                        Vec2::new(WIDTH, HEIGHT) - Vec2::splat(RADIUS),
                    );
                (predicted, None, None)
            }
            Aim::Obstacle(i) => (self.terrain[i].center(), Some(i), None),
            Aim::Barrel(i) => (self.barrels[i].pos, None, Some(i)),
        };
        self.brain.aim = (target - pos).normalize_or_zero();
        let fighter = &self.fighters[1];
        let shot_padding = if fighter.charge > 0. {
            9. * self.combat.ultimate_scale
        } else {
            9.
        };
        let visible = self.clear_line(pos, target, shot_padding, wall, barrel);
        let full = fighter.charge >= self.combat.charge_seconds - 0.001;
        let in_range = pos.distance(target) < fighter.weapons[0].range - 20.;
        let mut controls = Controls::default();
        match self.brain.target {
            Aim::Barrel(_) => {
                if visible && in_range {
                    direction = Vec2::ZERO;
                    controls.fire[0] = true;
                }
                self.brain.status = "瞄準炸藥";
            }
            Aim::Obstacle(_) => {
                if visible && in_range {
                    direction = Vec2::ZERO;
                    controls.charge = !full;
                    self.brain.status = "大技拆除掩體";
                }
            }
            Aim::Player => {
                if self.brain.cover && !full {
                    controls.charge = true;
                    self.brain.status = "利用掩體蓄力";
                } else if visible && in_range {
                    controls.fire[1] = pos.distance(target) < 60.;
                    if fighter.charge > 0. {
                        controls.charge = !full;
                    } else if fighter.cooldown[0] <= 0.
                        && pos.distance(target) > 100.
                        && self.seconds % 4. > 4. * (1. - self.ai_profile.charge_duty)
                    {
                        controls.charge = true;
                    } else {
                        controls.fire[0] = true;
                    }
                    self.brain.status = if controls.charge {
                        "儲氣強攻"
                    } else {
                        "尋找射擊角度"
                    };
                } else {
                    controls.charge = fighter.charge > 0.;
                    self.brain.status = "繞行掩體";
                }
            }
        }
        controls.direction = direction;
        self.evade_threats(dt, controls)
    }

    fn incoming_risk(&self, pos: Vec2, direction: Vec2, horizon: f32) -> f32 {
        let velocity = direction.normalize_or_zero() * self.ai_profile.speed;
        self.shots
            .iter()
            .filter(|shot| shot.side == 0 && !shot.melee)
            .map(|shot| {
                let relative = shot.velocity - velocity;
                let time = (pos - shot.pos).dot(relative) / relative.length_squared().max(0.001);
                let limit = horizon.min(shot.left / shot.velocity.length().max(1.));
                if time < 0. || time > limit {
                    return 0.;
                }
                let hit = shot.pos + shot.velocity * time;
                if !self.clear_line(shot.pos, hit, 9. * shot.scale, None, None) {
                    return 0.;
                }
                let gap = hit.distance(pos + velocity * time);
                (RADIUS + 9. * shot.scale + 7. - gap).max(0.) * 20.
            })
            .sum()
    }
    fn explosive_hazards(&self) -> Vec<Vec2> {
        let pos = self.fighters[1].pos;
        let mut active = vec![false; self.barrels.len()];
        let mut pending = Vec::new();
        for (index, barrel) in self.barrels.iter().enumerate().filter(|(_, b)| b.active) {
            let shot_threat = self.shots.iter().any(|shot| {
                if shot.melee {
                    return false;
                }
                let travel = shot
                    .left
                    .min(shot.velocity.length() * self.ai_profile.horizon * 2.);
                circle_on_segment(
                    shot.pos,
                    shot.pos + shot.direction() * travel,
                    barrel.pos,
                    self.combat.barrel_radius + 9. * shot.scale,
                ) && self.clear_line(shot.pos, barrel.pos, 9. * shot.scale, None, Some(index))
            });
            let player = &self.fighters[0];
            let charge_threat = player.charge > 0.2
                && player
                    .facing
                    .dot((barrel.pos - player.pos).normalize_or_zero())
                    > 0.9
                && self.clear_line(player.pos, barrel.pos, 23., None, Some(index));
            if shot_threat
                || charge_threat
                || (self.ai_profile.proactive_barrels
                    && pos.distance(barrel.pos) < self.explosion_radius() + 40.)
            {
                pending.push(index);
            }
        }
        while let Some(index) = pending.pop() {
            if active[index] {
                continue;
            }
            active[index] = true;
            for (other, barrel) in self.barrels.iter().enumerate() {
                if barrel.active
                    && !active[other]
                    && barrel.pos.distance(self.barrels[index].pos) <= self.explosion_radius()
                {
                    pending.push(other);
                }
            }
        }
        self.barrels
            .iter()
            .enumerate()
            .filter(|(i, _)| active[*i])
            .map(|(_, b)| b.pos)
            .collect()
    }
    fn evade_threats(&mut self, dt: f32, mut controls: Controls) -> Controls {
        self.brain.dodge_cooldown = (self.brain.dodge_cooldown - dt).max(0.);
        self.brain.evade_left = (self.brain.evade_left - dt).max(0.);
        let pos = self.fighters[1].pos;
        let hazards = self.explosive_hazards();
        let barrel_danger = hazards
            .iter()
            .any(|p| p.distance(pos) < self.explosion_radius() + 12.);
        let wave_danger = self.incoming_risk(pos, controls.direction, self.ai_profile.horizon) > 0.;
        if wave_danger || barrel_danger {
            self.brain.threat_age += dt;
        } else {
            self.brain.threat_age = 0.;
        }
        if self.brain.threat_age >= self.ai_profile.reaction
            && (self.brain.dodge_cooldown <= 0. || barrel_danger)
            && self.brain.evade_left <= 0.
        {
            let mut best = None;
            let goal = self.brain.route.last().copied().unwrap_or(pos);
            for step in [
                (self.ai_profile.speed * self.ai_profile.horizon).clamp(48., 110.),
                32.,
                16.,
            ] {
                for index in 0..16 {
                    let direction = Vec2::from_angle(index as f32 * std::f32::consts::TAU / 16.);
                    let next = pos + direction * step;
                    if next.x < RADIUS
                        || next.x > WIDTH - RADIUS
                        || next.y < RADIUS
                        || next.y > HEIGHT - RADIUS
                        || !self.clear_line(pos, next, RADIUS + 2., None, None)
                    {
                        continue;
                    }
                    let blast_risk = hazards
                        .iter()
                        .map(|p| (self.explosion_radius() + 22. - p.distance(next)).max(0.) * 30.)
                        .sum::<f32>();
                    let score = self.incoming_risk(pos, direction, self.ai_profile.horizon) * 3.
                        + blast_risk
                        + next.distance(goal) * 0.08;
                    if best.is_none_or(|(value, _)| score < value) {
                        best = Some((score, direction));
                    }
                }
            }
            if let Some((_, direction)) = best {
                self.brain.evade_direction = direction;
                self.brain.evade_left = 0.24;
                self.brain.dodge_cooldown = self.ai_profile.dodge_interval;
            }
        }
        if self.brain.evade_left > 0. {
            let next = pos + self.brain.evade_direction * 12.;
            if self.clear_line(pos, next, RADIUS + 1., None, None) {
                controls.direction = self.brain.evade_direction;
                if !self.ai_profile.attack_while_dodging {
                    controls.fire = [false; 2];
                    controls.charge = self.fighters[1].charge > 0.;
                }
                self.brain.status = if barrel_danger {
                    "撤離炸藥範圍"
                } else {
                    "閃避光波"
                };
            } else {
                self.brain.evade_left = 0.;
                self.brain.dodge_cooldown = 0.;
            }
        }
        controls
    }

    fn safe_barrel_chain(&self, index: usize, pos: Vec2) -> bool {
        let mut pending = vec![index];
        let mut seen = vec![false; self.barrels.len()];
        while let Some(i) = pending.pop() {
            if seen[i] || !self.barrels[i].active {
                continue;
            }
            seen[i] = true;
            let center = self.barrels[i].pos;
            if center.distance(pos) <= self.explosion_radius() + 25. {
                return false;
            }
            for (j, b) in self.barrels.iter().enumerate() {
                if b.active && !seen[j] && b.pos.distance(center) <= self.explosion_radius() {
                    pending.push(j);
                }
            }
        }
        true
    }

    fn plan_cpu(&mut self) {
        self.brain.timer = self.ai_profile.replan_seconds;
        self.brain.target = Aim::Player;
        self.brain.cover = false;
        let pos = self.fighters[1].pos;
        let enemy = self.fighters[0].pos;
        let blast_radius = self.explosion_radius();
        if let Some((index, _)) = self.barrels.iter().enumerate().find(|(i, b)| {
            self.ai_profile.use_barrels
                && b.active
                && b.pos.distance(enemy) <= blast_radius
                && self.safe_barrel_chain(*i, pos)
                && b.pos.distance(pos) < self.fighters[1].weapons[0].range - 20.
                && self.clear_line(pos, b.pos, 9., None, Some(*i))
        }) {
            self.brain.target = Aim::Barrel(index);
            self.brain.route.clear();
            return;
        }
        let step = (self.combat.battle_grid / 2.).max(8.);
        let cols = (WIDTH / step).ceil() as usize;
        let rows = (HEIGHT / step).ceil() as usize;
        let points: Vec<_> = (0..cols * rows)
            .map(|i| {
                Vec2::new(
                    (i % cols) as f32 * step + step / 2.,
                    (i / cols) as f32 * step + step / 2.,
                )
                .clamp(
                    Vec2::splat(RADIUS + 2.),
                    Vec2::new(WIDTH, HEIGHT) - Vec2::splat(RADIUS + 2.),
                )
            })
            .collect();
        let avoid_barrels = self.ai_profile.proactive_barrels
            && self
                .barrels
                .iter()
                .filter(|b| b.active)
                .all(|b| b.pos.distance(pos) > blast_radius + 12.);
        let free: Vec<_> = points
            .iter()
            .map(|p| {
                self.clear_line(*p, *p, RADIUS + 2., None, None)
                    && (!avoid_barrels
                        || self
                            .barrels
                            .iter()
                            .filter(|b| b.active)
                            .all(|b| b.pos.distance(*p) > blast_radius + 18.))
            })
            .collect();
        let Some(start) = (0..points.len())
            .filter(|i| free[*i] && self.clear_line(pos, points[*i], RADIUS + 1., None, None))
            .min_by(|a, b| {
                points[*a]
                    .distance_squared(pos)
                    .total_cmp(&points[*b].distance_squared(pos))
            })
        else {
            self.brain.route.clear();
            return;
        };
        let mut costs = vec![i32::MAX; points.len()];
        let mut parents = vec![usize::MAX; points.len()];
        costs[start] = 0;
        let mut heap = BinaryHeap::from([(Reverse(0), start)]);
        while let Some((Reverse(cost), i)) = heap.pop() {
            if cost != costs[i] {
                continue;
            }
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let x = (i % cols) as i32 + dx;
                    let y = (i / cols) as i32 + dy;
                    if x < 0 || y < 0 || x >= cols as i32 || y >= rows as i32 {
                        continue;
                    }
                    let next = y as usize * cols + x as usize;
                    if !free[next]
                        || !self.clear_line(points[i], points[next], RADIUS + 1., None, None)
                    {
                        continue;
                    }
                    let slow = self
                        .layout
                        .slow_zones
                        .iter()
                        .filter(|z| {
                            Rect::new(z.rect[0], z.rect[1], z.rect[2], z.rect[3])
                                .contains(points[next])
                        })
                        .map(|z| z.factor)
                        .fold(1.0_f32, f32::min);
                    let danger = self
                        .barrels
                        .iter()
                        .filter(|b| b.active)
                        .map(|b| {
                            (blast_radius + 15. - b.pos.distance(points[next])).max(0.) / 30.
                                * self.ai_profile.barrel_caution
                        })
                        .sum::<f32>();
                    let next_cost = cost
                        + ((if dx != 0 && dy != 0 { 14. } else { 10. }) / slow + danger) as i32;
                    if next_cost < costs[next] {
                        costs[next] = next_cost;
                        parents[next] = i;
                        heap.push((Reverse(next_cost), next));
                    }
                }
            }
        }
        let reachable: Vec<_> = (0..points.len()).filter(|i| costs[*i] < i32::MAX).collect();
        let score = |i: usize| {
            costs[i] as f32 * 1.5
                + (points[i].distance(enemy) - 190.).abs()
                + self
                    .barrels
                    .iter()
                    .filter(|b| b.active)
                    .map(|b| {
                        (blast_radius + 20. - b.pos.distance(points[i])).max(0.)
                            * self.ai_profile.barrel_caution
                    })
                    .sum::<f32>()
        };
        let attack_padding = if self.fighters[1].charge > 0. {
            9. * self.combat.ultimate_scale + 1.
        } else {
            10.
        };
        let attack = reachable
            .iter()
            .copied()
            .filter(|i| {
                points[*i].distance(enemy) > 85.
                    && points[*i].distance(enemy) < self.fighters[1].weapons[0].range - 25.
                    && self.clear_line(points[*i], enemy, attack_padding, None, None)
            })
            .min_by(|a, b| score(*a).total_cmp(&score(*b)));
        let incoming = self.shots.iter().any(|s| {
            s.side == 0
                && !s.melee
                && s.pos.distance(pos) < 180.
                && s.direction().dot((pos - s.pos).normalize_or_zero()) > 0.7
        });
        let threatened = self.fighters[1].hp * 2 < self.fighters[1].max_hp
            || self.fighters[0].charge > 0.2
            || incoming;
        let full = self.fighters[1].charge >= self.combat.charge_seconds - 0.001;
        let cover = if self.ai_profile.use_cover && threatened && !full {
            reachable
                .iter()
                .copied()
                .filter(|i| {
                    points[*i].distance(enemy) > 145.
                        && points[*i].distance(enemy) < 380.
                        && !self.clear_line(points[*i], enemy, 9., None, None)
                })
                .min_by(|a, b| score(*a).total_cmp(&score(*b)))
        } else {
            None
        };
        let first = self
            .terrain
            .iter()
            .enumerate()
            .filter_map(|(i, w)| segment_rect(pos, enemy, w.inflate(10.)).map(|t| (i, t)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        let detour = attack.map_or(f32::INFINITY, |i| costs[i] as f32 * step / 10.);
        let break_wall = first.filter(|i| {
            self.layout.obstacles[*i].breakable
                && (detour > pos.distance(enemy) + 100. || self.layout.obstacles[*i].hits > 0)
        });
        let goal = if let Some(wall) = break_wall {
            let target = self.terrain[wall].center();
            let goal = reachable
                .iter()
                .copied()
                .filter(|i| {
                    points[*i].distance(target) > 75.
                        && points[*i].distance(target) < self.fighters[1].weapons[0].range - 25.
                        && self.clear_line(points[*i], target, 23., Some(wall), None)
                })
                .min_by(|a, b| {
                    (costs[*a] as f32 * 2. + (points[*a].distance(target) - 150.).abs()).total_cmp(
                        &(costs[*b] as f32 * 2. + (points[*b].distance(target) - 150.).abs()),
                    )
                });
            if goal.is_some() {
                self.brain.target = Aim::Obstacle(wall);
            }
            goal.or(attack)
        } else if cover.is_some() {
            self.brain.cover = true;
            cover
        } else {
            attack
        };
        let goal = goal.or_else(|| {
            reachable.iter().copied().min_by(|a, b| {
                (points[*a].distance(enemy) + costs[*a] as f32)
                    .total_cmp(&(points[*b].distance(enemy) + costs[*b] as f32))
            })
        });
        self.brain.route.clear();
        if let Some(mut index) = goal {
            loop {
                self.brain.route.push(points[index]);
                if index == start {
                    break;
                }
                index = parents[index];
                if index == usize::MAX {
                    break;
                }
            }
            self.brain.route.reverse();
            // Skip grid centres that are already bypassable, without cutting blast zones.
            while self.brain.route.len() > 1 {
                let waypoint = self.brain.route[1];
                let blast_clear = !avoid_barrels
                    || !self.barrels.iter().any(|barrel| {
                        barrel.active
                            && circle_on_segment(pos, waypoint, barrel.pos, blast_radius + 18.)
                    });
                if !blast_clear || !self.clear_line(pos, waypoint, RADIUS + 1., None, None) {
                    break;
                }
                self.brain.route.remove(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn arena(wall: Rect, breakable: bool) -> Arena {
        let rules = Rules::load();
        let mut a = Arena::new(
            Scene::Plains,
            Mode::Overhead,
            [(500, 500); 2],
            [rules.weapons[0]; 2],
            &rules,
        );
        a.barrels.clear();
        a.pickups.clear();
        a.terrain = vec![wall];
        a.layout.obstacles = vec![Obstacle {
            rect: [wall.min.x, wall.min.y, wall.max.x, wall.max.y],
            sprite: 0,
            breakable,
            hits: 0,
        }];
        a
    }
    #[test]
    fn all_difficulties_find_attack_angles_on_every_live_map() {
        let rules = Rules::load();
        for level in 0..4 {
            for scene in [
                Scene::Plains,
                Scene::Forest,
                Scene::City,
                Scene::Barracks,
                Scene::Capital,
                Scene::River,
            ] {
                let mut a = Arena::new(
                    scene,
                    Mode::Overhead,
                    [(1000, 1000); 2],
                    [rules.weapons[0]; 2],
                    &rules,
                );
                a.set_difficulty(level, &rules);
                a.pickups.clear();
                for _ in 0..1200 {
                    a.tick(1. / 60., Controls::default());
                }
                assert!(
                    a.sound_events[0] > 0,
                    "no attack level={level} on {scene:?}: {:?} {}",
                    a.fighters[1].pos,
                    a.cpu_status()
                );
                assert!(
                    a.fighters[0].hp < 1000,
                    "no damage level={level} on {scene:?}: {:?} {}",
                    a.fighters[1].pos,
                    a.cpu_status()
                );
            }
        }
    }

    #[test]
    fn profiles_have_ordered_reaction_speed_and_fire_cadence() {
        let rules = Rules::load();
        assert_eq!(rules.ai_difficulties.len(), 4);
        for pair in rules.ai_difficulties.windows(2) {
            assert!(pair[0].speed < pair[1].speed);
            assert!(pair[0].reaction > pair[1].reaction);
            assert!(pair[0].dodge_interval > pair[1].dodge_interval);
            assert!(pair[0].fire_delay > pair[1].fire_delay);
            assert!(pair[0].charge_duty < pair[1].charge_duty);
        }
    }
    #[test]
    fn expert_evades_before_beginner_and_never_steps_through_cover() {
        let rules = Rules::load();
        for level in [0, 3] {
            let mut a = arena(Rect::new(480., 250., 550., 450.), false);
            a.set_difficulty(level, &rules);
            a.fighters[1].pos = Vec2::new(500., 218.);
            let mut shot = a.fighters[0].projectile(0, 0);
            shot.pos = Vec2::new(300., 218.);
            a.shots.push(shot);
            let controls = a.evade_threats(0.1, Controls::default());
            if level == 0 {
                assert_eq!(controls.direction, Vec2::ZERO);
            } else {
                assert!(controls.direction.y.abs() > 0.25);
                assert!(a.clear_line(
                    a.fighters[1].pos,
                    a.fighters[1].pos + controls.direction * 12.,
                    RADIUS + 1.,
                    None,
                    None
                ));
            }
        }
    }
    #[test]
    fn expert_takes_less_damage_from_the_same_incoming_wave() {
        let rules = Rules::load();
        let mut health = Vec::new();
        for level in [0, 3] {
            let mut a = arena(Rect::new(0., 0., 1., 1.), false);
            a.set_difficulty(level, &rules);
            a.fighters[1].pos = Vec2::new(500., 218.);
            let mut shot = a.fighters[0].projectile(0, 0);
            shot.pos = Vec2::new(300., 218.);
            a.shots.push(shot);
            for _ in 0..60 {
                a.tick(1. / 60., Controls::default());
            }
            health.push(a.fighters[1].hp);
        }
        assert!(health[1] > health[0], "HP beginner/expert={health:?}");
    }
    #[test]
    fn shots_stopped_by_walls_do_not_cause_false_dodges() {
        let rules = Rules::load();
        let mut a = arena(Rect::new(380., 120., 435., 330.), false);
        a.set_difficulty(3, &rules);
        a.fighters[1].pos = Vec2::new(500., 218.);
        let mut shot = a.fighters[0].projectile(0, 0);
        shot.pos = Vec2::new(300., 218.);
        a.shots.push(shot);
        let controls = a.evade_threats(0.5, Controls::default());
        assert_eq!(controls.direction, Vec2::ZERO);
    }
    #[test]
    fn expert_escapes_predicted_chain_blast_instead_of_waiting_for_explosion() {
        let rules = Rules::load();
        let mut a = arena(Rect::new(0., 0., 1., 1.), false);
        a.set_difficulty(3, &rules);
        a.fighters[1].pos = Vec2::new(570., 218.);
        a.barrels = vec![
            Barrel {
                pos: Vec2::new(320., 218.),
                active: true,
            },
            Barrel {
                pos: Vec2::new(450., 218.),
                active: true,
            },
        ];
        let mut shot = a.fighters[0].projectile(0, 0);
        shot.pos = Vec2::new(200., 218.);
        a.shots.push(shot);
        let hazards = a.explosive_hazards();
        assert_eq!(hazards.len(), 2);
        let controls = a.evade_threats(0.1, Controls::default());
        assert!(controls.direction.x > 0.5);
        assert_eq!(a.brain.status, "撤離炸藥範圍");
        assert!(a.barrels.iter().all(|b| b.active));
    }
    #[test]
    fn expert_leads_observed_movement_more_than_beginner() {
        let rules = Rules::load();
        let mut aims = Vec::new();
        for level in [0, 3] {
            let mut a = arena(Rect::new(0., 0., 1., 1.), false);
            a.set_difficulty(level, &rules);
            a.fighters[1].pos = Vec2::new(500., 218.);
            a.cpu_controls(0.1);
            a.fighters[0].pos.y += 20.;
            a.cpu_controls(0.1);
            aims.push(a.brain.aim.y);
        }
        assert!(aims[1] > aims[0] + 0.03);
    }

    #[test]
    fn cpu_accounts_for_chain_blasts_before_shooting_barrels() {
        let mut a = arena(Rect::new(0., 0., 1., 1.), false);
        a.fighters[0].pos = Vec2::new(350., 218.);
        a.barrels = vec![
            Barrel {
                pos: Vec2::new(320., 218.),
                active: true,
            },
            Barrel {
                pos: Vec2::new(450., 218.),
                active: true,
            },
            Barrel {
                pos: Vec2::new(580., 218.),
                active: true,
            },
        ];
        assert!(!a.safe_barrel_chain(0, a.fighters[1].pos));
        a.cpu_controls(0.01);
        assert!(!matches!(a.brain.target, Aim::Barrel(_)));
    }

    #[test]
    fn cpu_routes_around_permanent_cover_without_firing_into_it() {
        let mut a = arena(Rect::new(380., 120., 435., 330.), false);
        let mut crossed = false;
        for _ in 0..900 {
            let controls = a.cpu_controls(0.);
            if controls.fire[0] {
                assert!(a.clear_line(a.fighters[1].pos, a.fighters[0].pos, 9., None, None));
            }
            a.tick(1. / 60., Controls::default());
            crossed |= a.fighters[1].pos.x < 350.;
        }
        assert!(crossed, "CPU failed to navigate around permanent wall");
        assert!(a.fighters[0].hp < 500, "CPU never found an attack angle");
    }
    #[test]
    fn cpu_charges_five_ultimates_to_open_a_sealed_route() {
        let mut a = arena(Rect::new(400., 0., 420., HEIGHT), true);
        for _ in 0..1200 {
            a.tick(1. / 60., Controls::default());
            if a.terrain.is_empty() {
                break;
            }
        }
        assert!(a.terrain.is_empty(), "CPU did not destroy the barrier");
        assert!(a.sound_events[0] >= 5);
    }
    #[test]
    fn wounded_cpu_charges_behind_cover_then_moves_out_to_release() {
        let mut a = arena(Rect::new(360., 100., 430., 350.), false);
        a.fighters[1].pos = Vec2::new(455., 218.);
        a.fighters[1].hp = 200;
        let controls = a.cpu_controls(0.01);
        assert!(a.brain.cover && controls.charge);
        assert!(!controls.fire[0]);
        let mut released = false;
        for _ in 0..900 {
            a.tick(1. / 60., Controls::default());
            released |= a.shots.iter().any(|s| s.side == 1 && s.ultimate);
        }
        assert!(
            released,
            "CPU stayed hidden: pos={:?}, charge={}, cover={}, route={:?}, status={}",
            a.fighters[1].pos,
            a.fighters[1].charge,
            a.brain.cover,
            a.brain.route.first(),
            a.brain.status
        );
    }
    #[test]
    fn cpu_targets_barrel_only_when_enemy_is_inside_and_it_is_outside_blast() {
        let mut a = arena(Rect::new(0., 0., 1., 1.), false);
        a.fighters[0].pos = Vec2::new(350., 218.);
        a.barrels = vec![Barrel {
            pos: Vec2::new(320., 218.),
            active: true,
        }];
        let controls = a.cpu_controls(0.01);
        assert!(matches!(a.brain.target, Aim::Barrel(0)) && controls.fire[0]);
        a.fighters[1].pos = Vec2::new(400., 218.);
        a.brain.timer = 0.;
        a.cpu_controls(0.01);
        assert!(!matches!(a.brain.target, Aim::Barrel(_)));
    }
}
