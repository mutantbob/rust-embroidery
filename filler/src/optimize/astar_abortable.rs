use indexmap::map::Entry::{Occupied, Vacant};
use indexmap::map::IndexMap;
use num_traits::identities::Zero;
use rustc_hash::FxHasher;
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::hash::{BuildHasherDefault, Hash};

type FxIndexMap<K, V> = IndexMap<K, V, BuildHasherDefault<FxHasher>>;

pub trait SearchAborter<C> {
    /// returns true if another thread has come up with an answer cheaper than `curr_cost`
    fn should_abort(&self, curr_cost: &C) -> bool;

    fn register_answer_cost(&self, cost: C);
}

/// If any node is reachable by more than one `start` passed to a thread, this multithreading strategy will not provide as much benefit.
/// This code is based on the `pathfinding` crate.  I had to copy more code than I would like because some structs were private.
/// # Panics
/// if our algorithm has defects.
pub fn astar_abortable<N, C, FN, IN, FH, FS, SA>(
    start: &N,
    mut successors: FN,
    mut heuristic: FH,
    mut success: FS,
    abort: impl std::ops::Deref<Target = SA>,
) -> Option<(Vec<N>, C)>
where
    N: Eq + Hash + Clone,
    C: Zero + Ord + Copy,
    FN: FnMut(&N) -> IN,
    IN: IntoIterator<Item = (N, C)>,
    FH: FnMut(&N) -> C,
    FS: FnMut(&N) -> bool,
    SA: SearchAborter<C>,
{
    let mut to_see = BinaryHeap::new();
    to_see.push(SmallestCostHolder {
        estimated_cost: Zero::zero(),
        cost: Zero::zero(),
        index: 0,
    });
    let mut parents: FxIndexMap<N, (usize, C)> = FxIndexMap::default();
    parents.insert(start.clone(), (usize::max_value(), Zero::zero()));
    while let Some(SmallestCostHolder { cost, index, .. }) = to_see.pop() {
        if abort.should_abort(&cost) {
            return None;
        }

        let successors = {
            let (node, &(_, c)) = parents.get_index(index).unwrap();
            if success(node) {
                abort.register_answer_cost(cost);
                let path = reverse_path(&parents, |&(p, _)| p, index);
                return Some((path, cost));
            }
            // We may have inserted a node several time into the binary heap if we found
            // a better way to access it. Ensure that we are currently dealing with the
            // best path and discard the others.
            if cost > c {
                continue;
            }
            successors(node)
        };
        for (successor, move_cost) in successors {
            let new_cost = cost + move_cost;
            let h; // heuristic(&successor)
            let n; // index for successor
            match parents.entry(successor) {
                Vacant(e) => {
                    h = heuristic(e.key());
                    n = e.index();
                    e.insert((index, new_cost));
                }
                Occupied(mut e) => {
                    if e.get().1 > new_cost {
                        h = heuristic(e.key());
                        n = e.index();
                        e.insert((index, new_cost));
                    } else {
                        continue;
                    }
                }
            }

            to_see.push(SmallestCostHolder {
                estimated_cost: new_cost + h,
                cost: new_cost,
                index: n,
            });
        }
    }
    None
}

struct SmallestCostHolder<K> {
    estimated_cost: K,
    cost: K,
    index: usize,
}

impl<K: PartialEq> PartialEq for SmallestCostHolder<K> {
    fn eq(&self, other: &Self) -> bool {
        self.estimated_cost.eq(&other.estimated_cost) && self.cost.eq(&other.cost)
    }
}

impl<K: PartialEq> Eq for SmallestCostHolder<K> {}

impl<K: Ord> PartialOrd for SmallestCostHolder<K> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<K: Ord> Ord for SmallestCostHolder<K> {
    fn cmp(&self, other: &Self) -> Ordering {
        match other.estimated_cost.cmp(&self.estimated_cost) {
            Ordering::Equal => self.cost.cmp(&other.cost),
            s => s,
        }
    }
}

fn forward_path<'a, N, V, F>(
    parents: &'a FxIndexMap<N, V>,
    mut parent: F,
    start: usize,
) -> impl Iterator<Item = &'a N>
where
    N: Eq + Hash + Clone,
    F: FnMut(&V) -> usize + 'a,
{
    let mut cursor = start;
    std::iter::from_fn(move || {
        parents.get_index(cursor).map(|(node, value)| {
            cursor = parent(value);
            node
        })
    })
}

fn reverse_path<N, V, F>(parents: &FxIndexMap<N, V>, parent: F, start: usize) -> Vec<N>
where
    N: Eq + Hash + Clone,
    F: FnMut(&V) -> usize,
{
    let path = forward_path(parents, parent, start).collect::<Vec<_>>();
    path.into_iter().rev().cloned().collect()
}
