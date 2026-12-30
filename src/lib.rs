use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;

use mod_api::{
    BlockChangedEvent, GameRuleValue, Hooks, Host, HostSide, LevelHost, LevelRef,
    LevelTickPostEvent, LevelUnloadEvent, ServerHost, ServerStoppedEvent,
};

type Pos = [i32; 3];
const SUPPORTS_LEAVES: &str = "minecraft:prevents_nearby_leaf_decay";
const LEAVES: &str = "minecraft:leaves";
const DECAY_DISTANCE: &str = "7";
const MAX_SUPPORT_DISTANCE: u8 = 6;
const WAIT_TICKS: u64 = 8;
const TICK_BUDGET: usize = 16;
const QUEUE_LIMIT: usize = 4096;

#[derive(Default)]
struct Queue {
    tick: u64,
    last_game_tick: Option<i64>,
    order: VecDeque<(u64, Pos)>,
    pending: HashSet<Pos>,
}

impl Queue {
    fn schedule(&mut self, pos: Pos) {
        if self.pending.len() < QUEUE_LIMIT && self.pending.insert(pos) {
            self.order.push_back((self.tick + WAIT_TICKS, pos));
        }
    }

    fn advance(&mut self, game_tick: i64) -> Vec<Pos> {
        if self.last_game_tick.replace(game_tick) == Some(game_tick) {
            return Vec::new();
        }
        self.tick += 1;
        let mut due = Vec::new();
        while due.len() < TICK_BUDGET {
            let Some(&(tick, pos)) = self.order.front() else {
                break;
            };
            if tick > self.tick {
                break;
            }
            self.order.pop_front();
            self.pending.remove(&pos);
            due.push(pos);
        }
        due
    }
}

fn neighbors(pos: Pos) -> impl Iterator<Item = Pos> {
    (0..3).flat_map(move |axis| {
        [-1, 1].into_iter().filter_map(move |offset| {
            let mut next = pos;
            next[axis] = pos[axis].checked_add(offset)?;
            Some(next)
        })
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Support {
    Log,
    Foliage,
    Other,
    Unknown,
}

/// Inspect only paths which can supply a distance below 7. A missing chunk
/// on such a path leaves the decision to ordinary game ticks.
fn lacks_support(pos: Pos, mut read: impl FnMut(Pos) -> Support) -> bool {
    let mut visited = HashSet::from([pos]);
    let mut frontier = VecDeque::from([(pos, 0)]);
    while let Some((at, distance)) = frontier.pop_front() {
        for next in neighbors(at).filter(|next| visited.insert(*next)) {
            match read(next) {
                Support::Log | Support::Unknown => return false,
                Support::Foliage if distance + 1 < MAX_SUPPORT_DISTANCE => {
                    frontier.push_back((next, distance + 1));
                }
                _ => {}
            }
        }
    }
    true
}

fn read_support(
    level: LevelRef,
    host: &dyn Host,
    pos: Pos,
    heights: &std::ops::Range<i32>,
) -> Support {
    if !heights.contains(&pos[1]) {
        return Support::Other;
    }
    let Some(state) = level.block_state(host, pos) else {
        return Support::Unknown;
    };
    match host.block_in_tag(state.block(), SUPPORTS_LEAVES) {
        Some(true) => Support::Log,
        Some(false) => match level.block_property(host, pos, "distance").as_deref() {
            Some("1" | "2" | "3" | "4" | "5" | "6" | "7") => Support::Foliage,
            _ => Support::Other,
        },
        None => Support::Unknown,
    }
}

#[derive(Default)]
struct FastLeafDecay {
    pending: Mutex<HashMap<String, Queue>>,
}

fn tick_leaves(level: LevelRef, host: &mut dyn ServerHost, due: Vec<Pos>) {
    if due.is_empty()
        || !matches!(
            level.game_rule(host, "minecraft:random_tick_speed"),
            Ok(Some(GameRuleValue::Int(speed))) if speed > 0
        )
    {
        return;
    }
    let Some((min_y, height)) = level.height(host) else {
        return;
    };
    let heights = min_y..min_y.saturating_add(height);

    for pos in due {
        let Some(block) = level.block(host, pos) else {
            continue;
        };
        if host.block_in_tag(block, LEAVES) != Some(true)
            || level.block_property(host, pos, "persistent").as_deref() != Some("false")
            || level.block_property(host, pos, "distance").as_deref() != Some(DECAY_DISTANCE)
            || !lacks_support(pos, |p| read_support(level, host, p, &heights))
        {
            continue;
        }
        level.block_random_tick(host, pos);
    }
}

#[mod_api::horizon_mod]
impl Hooks for FastLeafDecay {
    fn block_changed(&self, level: &dyn LevelHost, event: &mut BlockChangedEvent) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let is_candidate = |state: mod_api::BlockState| {
            level.state_property(state, "distance") == Some(DECAY_DISTANCE)
                && level.state_property(state, "persistent") == Some("false")
                && level.block_in_tag(state.block(), LEAVES) == Some(true)
        };

        // Vanilla writes distance changes after the removal and its neighbor
        // updates. Catch those transitions wherever they reach in the canopy.
        let mut candidates = Vec::new();
        if is_candidate(event.new) && !is_candidate(event.old) {
            candidates.push(pos);
        }
        if event.old.block() != event.new.block()
            && level.block_in_tag(event.old.block(), SUPPORTS_LEAVES) == Some(true)
            && level.block_in_tag(event.new.block(), SUPPORTS_LEAVES) == Some(false)
        {
            // Also wake adjacent leaves whose distance was already 7.
            candidates.extend(
                neighbors(pos).filter(|&next| level.block_state(next).is_some_and(is_candidate)),
            );
        }
        if candidates.is_empty() {
            return;
        }

        let mut pending = self.pending.lock().unwrap();
        let queue = pending
            .entry(event.dimension.key().id().to_owned())
            .or_default();
        for candidate in candidates {
            queue.schedule(candidate);
        }
    }

    fn level_tick_post(&self, side: HostSide, event: &mut LevelTickPostEvent) {
        let HostSide::Server(host) = side else {
            return;
        };
        if self.pending.lock().unwrap().is_empty() {
            return;
        }
        let level = event.level;
        let Some(key) = level.dimension().id(host) else {
            return;
        };
        // A frozen world can dispatch this hook without advancing game time.
        let Some(game_tick) = level.game_time(host) else {
            return;
        };
        let due = {
            let mut pending = self.pending.lock().unwrap();
            let Some(queue) = pending.get_mut(&key) else {
                return;
            };
            let due = queue.advance(game_tick);
            if queue.order.is_empty() {
                pending.remove(&key);
            }
            due
        };
        // Host calls can dispatch block_changed again.
        tick_leaves(level, host, due);
    }

    fn level_unload(&self, _: &mut dyn ServerHost, event: &mut LevelUnloadEvent<'_>) {
        self.pending.lock().unwrap().remove(event.dimension);
    }

    fn server_stopped(&self, _: &mut dyn ServerHost, _: &mut ServerStoppedEvent) {
        self.pending.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedules_once_and_drains_in_order_with_a_budget() {
        let mut queue = Queue::default();
        for x in 0..=TICK_BUDGET as i32 {
            queue.schedule([x, 0, 0]);
            queue.schedule([x, 0, 0]);
        }
        for game_tick in 1..WAIT_TICKS as i64 {
            assert!(queue.advance(game_tick).is_empty());
            assert!(queue.advance(game_tick).is_empty());
        }
        assert_eq!(
            queue.advance(WAIT_TICKS as i64),
            (0..TICK_BUDGET as i32)
                .map(|x| [x, 0, 0])
                .collect::<Vec<_>>()
        );
        assert!(queue.advance(WAIT_TICKS as i64).is_empty());
        assert_eq!(
            queue.advance(WAIT_TICKS as i64 + 1),
            [[TICK_BUDGET as i32, 0, 0]]
        );
        assert!(queue.pending.is_empty());
    }

    #[test]
    fn bounds_the_pending_queue() {
        let mut queue = Queue::default();
        for x in 0..=QUEUE_LIMIT as i32 {
            queue.schedule([x, 0, 0]);
        }
        assert_eq!(queue.pending.len(), QUEUE_LIMIT);
        assert_eq!(queue.order.len(), QUEUE_LIMIT);
        assert!(!queue.pending.contains(&[QUEUE_LIMIT as i32, 0, 0]));
    }

    #[test]
    fn finds_only_reachable_logs_within_six_steps() {
        let unsupported = |log_x, gap| {
            lacks_support([0, 0, 0], |[x, y, z]| match (x, y, z) {
                (x, 0, 0) if x == log_x => Support::Log,
                (1..=6, 0, 0) if x != gap => Support::Foliage,
                _ => Support::Other,
            })
        };
        assert!(!unsupported(6, -1));
        assert!(unsupported(7, -1));
        assert!(unsupported(6, 3));
    }

    #[test]
    fn defers_if_a_support_path_reaches_an_unloaded_chunk() {
        assert!(!lacks_support([0, 0, 0], |[x, y, z]| match (x, y, z) {
            (1, 0, 0) => Support::Foliage,
            (2, 0, 0) => Support::Unknown,
            _ => Support::Other,
        }));
    }
}
