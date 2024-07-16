#[cfg(feature = "canyon-debug")]
use crate::canyon_debug::SVGCanyonDebug;
use crate::canyon_navigator::CanyonGeometryPlus;
use crate::canyon_params::CanyonParams;
use crate::cracked_row::{Crack, CrackDirection};
use crate::flood_fill::{FloodStitchRegion, L2};
use crate::flood_stitch_plan::touching;
use crate::optimize::astar_abortable::{astar_abortable, SearchAborter};
use crate::optimize::dual_key_hash_map::{AlternateKey, DualKeyHashMap};
use crate::optimize::{
    convert, first_neighbor, left_to_right_for_row, region_plan_candidates, zip_weirdly,
    AdjacentRegion, Cost, Node, PlanCostLog, RegionPlanCandidate, StitchNeighbors,
    TravelAccumulator,
};
use crate::svg_diag::CanyonDiagnostic;
#[cfg(not(feature = "canyon-debug"))]
use crate::svg_diag::SVGCanyonDiagram;
use crate::{FloodStitchPlan2, Narrator};
use atomic_float::AtomicF32;
use core::sync::atomic::Ordering;
use pathfinding::directed::astar::astar;
use std::cell::RefCell;
use std::convert::TryFrom;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

#[derive(Eq, PartialEq, Hash, Clone)]
pub struct CostKey {
    pub(crate) roots: Vec<usize>,
    pub(crate) plans: Vec<Option<RegionPlanCandidate>>,
}

#[must_use]
pub struct RefCostKey<'a> {
    pub roots: &'a [usize],
    pub plans: &'a [Option<RegionPlanCandidate>],
}

impl<'a> RefCostKey<'a> {
    pub fn from_ref(
        roots: &'a [usize],
        plans: &'a [Option<RegionPlanCandidate>],
    ) -> RefCostKey<'a> {
        RefCostKey { roots, plans }
    }

    pub(crate) fn into_value(self) -> CostKey {
        CostKey {
            roots: Vec::from(self.roots),
            plans: Vec::from(self.plans),
        }
    }
}

impl<'a> AlternateKey<CostKey> for RefCostKey<'a> {
    fn eq(&self, arg: &CostKey) -> bool {
        let roots2: &[usize] = &arg.roots;
        let plans2: &[Option<RegionPlanCandidate>] = &arg.plans;

        self.roots == roots2 && self.plans == plans2
    }
}

impl<'a> Hash for RefCostKey<'a> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.roots.hash(state);
        self.plans.hash(state);
    }

    fn hash_slice<H: Hasher>(_data: &[Self], _state: &mut H)
    where
        Self: Sized,
    {
        unimplemented!()
    }
}

//

/// wrap this in an `Arc` to share it between threads
#[must_use]
pub struct FloatAborter {
    accum: AtomicF32,
}

impl FloatAborter {
    pub fn new() -> FloatAborter {
        FloatAborter {
            accum: AtomicF32::new(f32::INFINITY),
        }
    }
}

impl Default for FloatAborter {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchAborter<Cost> for FloatAborter {
    fn should_abort(&self, curr_cost: &Cost) -> bool {
        let tmp = self.accum.load(Ordering::SeqCst);
        tmp < curr_cost.val()
    }

    fn register_answer_cost(&self, cost: Cost) {
        self.accum.fetch_min(cost.val(), Ordering::SeqCst);
    }
}

//

#[derive(Clone)]
pub struct AlgorithmParameters {
    pub bulk_add: bool,
    pub left_to_right_options: Vec<bool>,
}

impl Default for AlgorithmParameters {
    fn default() -> Self {
        AlgorithmParameters {
            bulk_add: true,
            left_to_right_options: vec![true, false],
        }
    }
}

/// this object provides context for the A* optimization search,
/// allowing the individual nodes to occupy less RAM because they only have indices
/// instead of entire copies of `FloodStitchRegion`.
#[derive(Clone)]
#[must_use]
pub struct SearchContext {
    pub regions: Vec<FloodStitchRegion>,
    pub params: CanyonParams,
    pub start_xy: Option<(f32, f32)>,
    cost_cache: RefCell<DualKeyHashMap<CostKey, PlanCostLog>>,
    cache_hit_count: RefCell<usize>,
    pub algo: AlgorithmParameters,
}

unsafe impl Send for SearchContext {}

impl SearchContext {
    pub fn new(
        regions: Vec<FloodStitchRegion>,
        params: CanyonParams,
        start_xy: Option<(f32, f32)>,
    ) -> SearchContext {
        SearchContext {
            regions,
            params,
            start_xy,
            cost_cache: RefCell::new(DualKeyHashMap::default()),
            cache_hit_count: RefCell::new(0),
            algo: AlgorithmParameters::default(),
        }
    }

    pub fn with_l2ro(mut self, options: Vec<bool>) -> Self {
        self.algo.left_to_right_options = options;
        self
    }

    pub fn for_testing(regions: Vec<FloodStitchRegion>) -> SearchContext {
        Self::new(
            regions,
            CanyonParams {
                scale_x: 0.1,
                scale_y: 0.1,
                run_quantum: 0.4,
            },
            None,
        )
    }

    /// you probably want to use
    /// ```
    /// # use filler::optimize::search_context::SearchContext;
    /// # fn x(ctx:SearchContext) {
    /// let (mut nodes,_cost) = ctx.astar().unwrap();
    /// let winner = nodes.pop().unwrap();
    /// # }
    /// ```
    pub fn astar(&self) -> Option<(Vec<Node>, Cost)> {
        self.astar_starting_at(&Node::Void)
    }

    pub fn astar_starting_at(&self, start_node: &Node) -> Option<(Vec<Node>, Cost)> {
        astar(
            start_node,
            |n| self.neighbors_of(n),
            |_| 0.0.into(),
            |n| self.finished(n),
        )
    }

    pub fn astar_parallel(&self) -> Option<(Vec<Node>, Cost)> {
        let aborter = Arc::new(FloatAborter::new());

        let handles = self
            .neighbors_of(&Node::Void)
            .into_iter()
            .map(move |(start, _cost)| {
                let a2 = aborter.clone();

                let ctx2: SearchContext = self.clone();

                std::thread::spawn(move || {
                    astar_abortable(
                        &start,
                        |n: &Node| ctx2.neighbors_of(n),
                        |_| Cost::new(0.0),
                        |n| ctx2.finished(n),
                        a2,
                    )
                })
            })
            .collect::<Vec<_>>();

        println!("spawned {} threads", handles.len());

        let mut rval: Option<(Vec<Node>, Cost)> = None;
        for handle in handles {
            let result = handle.join();
            //println!("checking {:?}", result);
            if let Ok(Some((path_new, cost_new))) = result {
                match &rval {
                    None => rval = Some((path_new, cost_new)),
                    Some((_path_old, cost_old)) => {
                        if std::cmp::Ordering::Less == cost_new.cmp(cost_old) {
                            //println!("dethrone {} < {}", cost_new, cost_old);
                            rval = Some((path_new, cost_new));
                        } else {
                            //println!("rejected {} !< {}", cost_new, cost_old)
                        }
                    }
                }
            }
        }

        rval
    }

    /// # Panics
    /// if `win` is not `Node::A`
    pub fn node_to_plan(&self, win: Node) -> Vec<FloodStitchPlan2> {
        match win {
            Node::A(roots, plans) => self.node_to_plan_inner(&roots, plans),
            _ => panic!("stitch optimize result is void ?"),
        }
    }

    pub fn node_to_plan_inner(
        &self,
        roots: &[usize],
        plans: Vec<Option<RegionPlanCandidate>>,
    ) -> Vec<FloodStitchPlan2> {
        let mut tmp = zip_weirdly(&self.regions, plans);
        convert(&mut tmp, roots)
    }

    pub fn neighbors_of(&self, node: &Node) -> Vec<(Node, Cost)> {
        //println!("neighbors_of({})", Self::compact_tree_notation(node));
        //println!("neighbors_of() {{");
        let rval = match node {
            Node::Void => self.all_starting_options(),
            Node::A(roots, things) => {
                let rval = if self.algo.bulk_add {
                    self.neighbors_bulk(roots, things)
                } else {
                    self.neighbors_granular(roots, things)
                };

                let old_cost: f32 = self.cost_for(roots, things).into();
                let mut rval = rval
                    .into_iter()
                    .map(|n| {
                        let delta = if let Node::A(roots2, plans2) = &n {
                            let new_cost: f32 = self.cost_for(roots2, plans2).into();
                            new_cost - old_cost
                        } else {
                            -1.0
                        };
                        (n, Cost::new(delta))
                    })
                    .collect::<Vec<(Node, Cost)>>();

                if rval.is_empty() {
                    // there must be discontiguous regions
                    self.find_discontiguous_region(roots, things, &mut rval);
                }

                rval
            }
            Node::Illegal => vec![],
        };
        if false {
            println!("}}");
        }

        rval
    }

    #[must_use]
    pub fn compact_tree_notation(node: &Node) -> String {
        let mut rval = String::new();

        match node {
            Node::Void => rval.push_str("void"),
            Node::A(roots, plans) => {
                rval.push('[');
                for root in roots {
                    Self::compact_tree_notation_root(*root, plans, &mut rval);
                }
                rval.push(']');
            }
            Node::Illegal => rval.push_str("illegal"),
        }

        rval
    }

    /// # Panics
    /// if any of the `plans` we traverse are None
    pub fn compact_tree_notation_root(
        root: usize,
        plans: &[Option<RegionPlanCandidate>],
        sink: &mut String,
    ) {
        sink.push_str(&format!("{root}",));
        let plan = plans[root].as_ref().unwrap();
        sink.push(if plan.left_to_right0 { 'L' } else { 'R' });
        sink.push(if plan.row_increasing { '+' } else { '-' });
        if let Some(plan) = plan.children.as_option() {
            if !plan.above.is_empty() {
                sink.push_str("A[");
                for r2 in &plan.above {
                    Self::compact_tree_notation_root(*r2, plans, sink);
                }
                sink.push(']');
            }
            if !plan.below.is_empty() {
                sink.push_str("B[");
                for r2 in &plan.below {
                    Self::compact_tree_notation_root(*r2, plans, sink);
                }
                sink.push(']');
            }
        }
    }

    pub fn all_starting_options(&self) -> Vec<(Node, Cost)> {
        let mut rval: Vec<(Node, Cost)> = Vec::with_capacity(self.regions.len() * 4);

        for region in 0..self.regions.len() {
            for l2r in [false, true] {
                for row_increasing in [false, true] {
                    let plans: Vec<Option<RegionPlanCandidate>> =
                        first_neighbor(region, self.regions.len(), row_increasing, l2r);
                    let (cost, _end_xy) = self.cost_for_one(
                        region,
                        CanyonGeometryPlus::None,
                        &plans,
                        &mut Narrator::none(),
                    );
                    let node = Node::A(vec![region], plans);
                    rval.push((node, cost.into()));
                }
            }
        }
        rval
    }

    fn find_discontiguous_region(
        &self,
        roots: &[usize],
        things: &[Option<RegionPlanCandidate>],
        sink: &mut Vec<(Node, Cost)>,
    ) {
        let unstitched: Vec<usize> = (0..self.regions.len())
            .filter(|&region| things[region].is_none())
            .collect();

        for other_idx in unstitched {
            for rpc in region_plan_candidates(other_idx, false, self.left_to_right_options()) {
                let mut new_roots = Vec::from(roots);
                new_roots.push(rpc.this_region);
                let mut new_things = Vec::from(things);
                new_things[other_idx] = Some(rpc);

                let old_cost: f32 = self.cost_for(roots, things).into();
                let new_cost: f32 = self.cost_for(&new_roots, &new_things).into();
                let cost2 = new_cost - old_cost;
                let node2 = Node::A(new_roots, new_things);

                sink.push((node2, Cost::new(cost2)));
            }
        }
    }

    fn neighbors_granular(
        &self,
        roots: &[usize],
        things: &[Option<RegionPlanCandidate>],
    ) -> Vec<Node> {
        let mut rval = Vec::new();

        for region in 0..self.regions.len() {
            if things[region].is_some() {
                let curr = self.regions[region].clone();
                for other_idx in 0..self.regions.len() {
                    //println!("neighbor check {} vs {}", region, other_idx);
                    if things[other_idx].is_none() {
                        let other = &self.regions[other_idx];
                        // println!("check touching?");
                        if touching(&curr, other) {
                            // println!("below");
                            rval.extend(self.maybe_add_below(roots, things, region, other_idx));
                        } else if touching(other, &curr) {
                            // println!("above");
                            rval.extend(self.maybe_add_above(roots, things, region, other_idx));
                        } else {
                            // println!("no");
                        }
                    }
                }
            }
        }
        rval
    }

    fn neighbors_bulk(&self, roots: &[usize], things: &[Option<RegionPlanCandidate>]) -> Vec<Node> {
        let mut rval: Vec<Node> = Vec::new();

        for region in 0..self.regions.len() {
            if things[region].is_some() {
                rval.extend(self.bulk_below(region, roots, things));
                rval.extend(self.bulk_above(region, roots, things));
            }
        }
        rval
    }

    pub(crate) fn bulk_above(
        &self,
        region: usize,
        roots: &[usize],
        things: &[Option<RegionPlanCandidate>],
    ) -> Vec<Node> {
        self.bulk_direction(
            region,
            roots,
            things,
            touching,
            |roots, things, region, other_idx| {
                self.maybe_add_above(roots, things, region, other_idx)
            },
        )
    }

    pub(crate) fn bulk_below(
        &self,
        region: usize,
        roots: &[usize],
        things: &[Option<RegionPlanCandidate>],
    ) -> Vec<Node> {
        self.bulk_direction(
            region,
            roots,
            things,
            |other, curr| touching(curr, other),
            |roots, things, region, other_idx| {
                self.maybe_add_below(roots, things, region, other_idx)
            },
        )
    }

    pub(crate) fn bulk_direction<FT, FA>(
        &self,
        region: usize,
        roots: &[usize],
        things: &[Option<RegionPlanCandidate>],
        touch_predicate: FT,
        candidates_callback: FA,
    ) -> Vec<Node>
    where
        FT: Fn(&FloodStitchRegion, &FloodStitchRegion) -> bool,
        FA: Fn(&[usize], &[Option<RegionPlanCandidate>], usize, usize) -> Vec<Node>,
    {
        let mut bootstrap = Some(Node::A(roots.to_vec(), things.to_vec()));
        let mut rval: Vec<Node> = vec![];

        let curr = &self.regions[region];

        for (other_idx, other) in self.regions.iter().enumerate() {
            if things[other_idx].is_none() && touch_predicate(other, curr) {
                let old = if let Some(node) = bootstrap.take() {
                    vec![node]
                } else {
                    rval
                };
                //println!("extending {} onto {:?}", other_idx, &old);
                rval = Vec::new();
                for nq in old {
                    match nq {
                        Node::A(roots2, things2) => {
                            let raw_candidates =
                                candidates_callback(&roots2, &things2, region, other_idx);
                            let sorted_candidates =
                                self.sorted_by_crack_multi(raw_candidates, region);
                            let filtered = sorted_candidates
                                .into_iter()
                                .filter(|candidate| Self::legal_children(candidate, region))
                                .filter(Self::legal_last_root);
                            rval.extend(filtered);
                        }
                        Node::Void => panic!("how?"),
                        Node::Illegal => {
                            rval.push(Node::Illegal);
                        }
                    }
                }

                //check_for_duplicates(&rval);
            }
        }

        rval.into_iter()
            .filter_map(|node| match node {
                Node::A(roots2, things2) => Some(Node::A(roots2, things2)),
                Node::Void => None,
                Node::Illegal => Some(Node::Illegal),
            })
            .collect()
    }

    /// # Panics
    /// if one of the `things` we use is `None`
    pub fn maybe_add_below(
        &self,
        roots: &[usize],
        things: &[Option<RegionPlanCandidate>],
        region: usize,
        other_idx: usize,
    ) -> Vec<Node> {
        let mut rval = vec![];

        let parent = things[region].as_ref().unwrap();

        for other_candidate in region_plan_candidates(
            other_idx,
            !parent.row_increasing,
            self.left_to_right_options(),
        ) {
            let (impossible, already_tail_escape) = SearchContext::candidate_impossible(
                parent,
                things,
                &other_candidate,
                &self.regions,
            );

            if !impossible {
                let possible_appends = SearchContext::possible_appends_below(other_idx, parent);
                for new_chain in possible_appends {
                    let mut tmp = Vec::from(things); //things.clone();
                    tmp[other_idx] = Some(other_candidate.clone());
                    let new_parent = tmp[region].as_mut().unwrap();

                    new_parent.children = new_chain;

                    let bifurcate_uncracked =
                        SearchContext::will_bifurcate_uncracked(parent, new_parent);

                    if bifurcate_uncracked {
                        rval.push(Node::A(Vec::from(roots), tmp.clone()));
                        let new_parent = tmp[region].as_mut().unwrap();
                        new_parent.children = AdjacentRegion::FirstUncracked(
                            new_parent.children.as_option().unwrap().clone(),
                        );
                    }
                    rval.push(Node::A(Vec::from(roots), tmp));
                }
            } else if already_tail_escape {
                rval.push(Node::Illegal);
            }
        }
        rval
    }

    /// # Panics
    ///
    /// if `new_parent.children` is `None`
    #[must_use]
    pub fn will_bifurcate_uncracked(
        orig_parent: &RegionPlanCandidate,
        new_parent: &RegionPlanCandidate,
    ) -> bool {
        let new_parent_children = new_parent.children.as_option().unwrap();
        let new_first_chain_is_empty = if orig_parent.row_increasing {
            &new_parent_children.above
        } else {
            &new_parent_children.below
        }
        .is_empty();

        let old_first_empty = match &orig_parent.children {
            AdjacentRegion::None => true,
            AdjacentRegion::FirstUncracked(children) | AdjacentRegion::Regular(children) => {
                let old_first_chain = if orig_parent.row_increasing {
                    &children.above
                } else {
                    &children.below
                };
                old_first_chain.is_empty()
            }
        };

        //println!("old_first_empty {}; new_first_empty {}", old_first_empty, new_first_chain_is_empty);

        old_first_empty && !new_first_chain_is_empty
    }

    fn possible_appends_below(
        other_idx: usize,
        parent: &RegionPlanCandidate,
    ) -> Vec<AdjacentRegion<StitchNeighbors<usize>>> {
        let possible_appends: Vec<AdjacentRegion<StitchNeighbors<usize>>> = match &parent.children {
            AdjacentRegion::None => {
                let inner = StitchNeighbors {
                    above: vec![],
                    below: vec![other_idx],
                };
                vec![
                    //AdjacentRegion::FirstUncracked(inner.clone()),
                    AdjacentRegion::Regular(inner),
                ]
            }
            AdjacentRegion::FirstUncracked(old) => {
                let inner = StitchNeighbors {
                    above: old.above.clone(),
                    below: AdjacentRegion::vec_plus_one(&old.below, other_idx),
                };
                vec![AdjacentRegion::FirstUncracked(inner)]
            }
            AdjacentRegion::Regular(old) => {
                let inner = StitchNeighbors {
                    above: old.above.clone(),
                    below: AdjacentRegion::vec_plus_one(&old.below, other_idx),
                };
                vec![AdjacentRegion::Regular(inner)]
            }
        };
        possible_appends
    }

    /// # Panics
    /// if any of the `things` it wants to use are `None`
    #[must_use]
    pub fn candidate_impossible(
        parent: &RegionPlanCandidate,
        things: &[Option<RegionPlanCandidate>],
        other_candidate: &RegionPlanCandidate,
        regions: &[FloodStitchRegion],
    ) -> (bool, bool) {
        let last_child = parent.children.as_option().and_then(|children| {
            let children_after = if parent.row_increasing {
                &children.below
            } else {
                &children.above
            };
            children_after.last()
        });

        let candidate_below =
            regions[parent.this_region].min_row < regions[other_candidate.this_region].min_row;
        //println!("candidate_below {}", candidate_below);

        let candidate_after = parent.row_increasing == candidate_below;
        let already_tail_escape = //candidate_after &&
            if let Some(&last_idx_after) = last_child {
            let last_after: &RegionPlanCandidate = things[last_idx_after].as_ref().unwrap();
            //println!("last_after.row_increasing {:?}", last_after.row_increasing);
            last_after.row_increasing == parent.row_increasing
        } else {
            false
        };

        if !candidate_after {
            let impossible = candidate_below == other_candidate.row_increasing;
            /*println!(
                "impossible = {}=={}",
                candidate_below, other_candidate.row_increasing
            );*/
            return (impossible, already_tail_escape);
        }

        let pri = parent.row_increasing;
        let ocri = other_candidate.row_increasing;
        let doom1b = if candidate_below {
            if pri {
                false
            } else {
                ocri // doom
            }
        } else {
            // candidate above
            if pri {
                !ocri // doom
            } else {
                false
            }
        };

        let attempted_escape = if candidate_below {
            other_candidate.row_increasing
        } else {
            !other_candidate.row_increasing
        };
        /*println!(
            "other_candidate.row_increasing {:?}",
            other_candidate.row_increasing
        );*/

        let impossible1 = (candidate_after && already_tail_escape) || doom1b;
        /*println!(
            "impossible1 = {} = ({}&&{}) || {}",
            impossible1, candidate_after, already_tail_escape, doom1b
        );*/
        let impossible2 = parent.tail_escape_forbidden && attempted_escape;
        /*println!(
            "impossible2 = {} = {} && {}",
            impossible2, parent.tail_escape_forbidden, attempted_escape
        );*/

        let impossible = impossible1 || impossible2;
        /*println!(
            "impossible = {} = {}||{}",
            impossible, impossible1, impossible2
        );*/
        (impossible, already_tail_escape)
    }

    fn maybe_add_above(
        &self,
        roots: &[usize],
        things: &[Option<RegionPlanCandidate>],
        region: usize,
        other_idx: usize,
    ) -> Vec<Node> {
        let mut rval = Vec::new();

        let parent = things[region].as_ref().unwrap();
        for other_candidate in region_plan_candidates(
            other_idx,
            parent.row_increasing,
            self.left_to_right_options(),
        ) {
            let (impossible, already_tail_escape) =
                Self::candidate_impossible(parent, things, &other_candidate, &self.regions);

            if !impossible {
                for new_above in Self::possible_appends_above(other_idx, parent) {
                    let mut tmp = Vec::from(things); //things.clone();
                    tmp[other_idx] = Some(other_candidate.clone());
                    let new_parent = tmp[region].as_mut().unwrap();

                    new_parent.children = new_above;

                    let bifurcate_uncracked =
                        SearchContext::will_bifurcate_uncracked(parent, new_parent);

                    if bifurcate_uncracked {
                        rval.push(Node::A(Vec::from(roots), tmp.clone()));
                        let new_parent = tmp[region].as_mut().unwrap();
                        new_parent.children = AdjacentRegion::FirstUncracked(
                            new_parent.children.as_option().unwrap().clone(),
                        );
                    }
                    rval.push(Node::A(Vec::from(roots), tmp));
                }
            } else if already_tail_escape {
                rval.push(Node::Illegal);
            }
        }
        rval
    }

    fn possible_appends_above(
        other_idx: usize,
        parent: &RegionPlanCandidate,
    ) -> Vec<AdjacentRegion<StitchNeighbors<usize>>> {
        let possible_appends: Vec<AdjacentRegion<StitchNeighbors<usize>>> = match &parent.children {
            AdjacentRegion::None => {
                let inner = StitchNeighbors {
                    above: vec![other_idx],
                    below: vec![],
                };
                vec![
                    //AdjacentRegion::FirstUncracked(inner.clone()),
                    AdjacentRegion::Regular(inner),
                ]
            }
            AdjacentRegion::FirstUncracked(old) => {
                let inner = StitchNeighbors {
                    above: AdjacentRegion::vec_plus_one(&old.above, other_idx),
                    below: old.below.clone(),
                };
                vec![AdjacentRegion::FirstUncracked(inner)]
            }
            AdjacentRegion::Regular(old) => {
                let inner = StitchNeighbors {
                    above: AdjacentRegion::vec_plus_one(&old.above, other_idx),
                    below: old.below.clone(),
                };
                vec![AdjacentRegion::Regular(inner)]
            }
        };
        possible_appends
    }

    pub fn finished(&self, node: &Node) -> bool {
        match node {
            Node::A(_roots, regions) => {
                if false {
                    let unfinished = regions.iter().any(|r| r.is_none());
                    !unfinished
                } else {
                    let n = self.neighbors_of(node);
                    n.is_empty()
                }
            }
            Node::Void => self.regions.is_empty(),
            Node::Illegal => false,
        }
    }

    pub fn sorted_by_crack_multi<I>(&self, unsorted: I, region_of_interest: usize) -> Vec<Node>
    where
        I: IntoIterator<Item = Node>,
    {
        unsorted
            .into_iter()
            .map(|x| self.sorted_by_crack(x, region_of_interest))
            .collect()
    }

    /// # Panics
    /// if any of the plans it needs are `None`
    pub fn sorted_by_crack(&self, node: Node, region_of_interest: usize) -> Node {
        match node {
            Node::A(roots, mut plans) => {
                let tgt_region = &self.regions[region_of_interest];
                let tgt = plans[region_of_interest].as_ref().unwrap();
                let replacement_children = tgt.children.map(|children| StitchNeighbors {
                    above: self.sort_one_child_string(
                        &plans,
                        tgt_region,
                        &children.above,
                        tgt.left_to_right_for_row(0),
                    ),
                    below: self.sort_one_child_string(
                        &plans,
                        tgt_region,
                        &children.below,
                        tgt.left_to_right_for_row(tgt_region.row_count - 1),
                    ),
                });

                let tgt = plans[region_of_interest].as_mut().unwrap();
                tgt.children = replacement_children;
                Node::A(roots, plans)
            }
            _ => node,
        }
    }

    fn sort_one_child_string(
        &self,
        plans: &[Option<RegionPlanCandidate>],
        tgt_region: &FloodStitchRegion,
        sequence: &[usize],
        increasing: bool,
    ) -> Vec<usize> {
        let cracks = self.cracks_for(sequence, plans, tgt_region.min_row);
        //let cracks = cracks.as_slice();
        let mut replacement_above = (0..sequence.len()).collect::<Vec<_>>();
        let compare_crack_index = |a: &usize, b: &usize| {
            let crack_a: Crack = cracks[*a].0;
            let crack_b = cracks[*b].0;
            crack_a.0.partial_cmp(&crack_b.0).unwrap()
        };

        if increasing {
            replacement_above.sort_by(compare_crack_index);
        } else {
            replacement_above.sort_by(|a, b| compare_crack_index(a, b).reverse());
        }

        let replacement_above: Vec<usize> = replacement_above
            .into_iter()
            .map(|seq| sequence[seq])
            .collect();

        /*println!(
            "increasing {}; sorted replacement {:#?}",
            increasing, replacement_above
        );*/

        //let tgt = plans[region_of_interest].as_mut().unwrap();
        let rval = replacement_above;
        if false {
            println!("sorted {rval:#?}",);
        }
        rval
    }

    /// # Panics
    /// if `node` is `Void`
    #[must_use]
    pub fn legal_children(node: &Node, region: usize) -> bool {
        match node {
            Node::A(_roots, plans) => SearchContext::legal_children_inner(region, plans),
            Node::Illegal => true,
            Node::Void => panic!("impossible candidate {:?}", node),
        }
    }

    /// # Panics
    /// if any of the elements of `plans` it wants to use are `None`
    #[must_use]
    pub fn legal_children_inner(region: usize, plans: &[Option<RegionPlanCandidate>]) -> bool {
        let curr_plan = plans[region].as_ref().unwrap();

        let above: Option<&[usize]> = curr_plan
            .children
            .as_option()
            .map(|children| children.above.as_slice());
        let above: Option<&[usize]> = if curr_plan.row_increasing {
            above
        } else {
            // the last one is allowed to tail-escape, so don't check it
            above
                .and_then(|above| above.split_last())
                .map(|(_omega, early)| early)
        };

        if let Some(above) = above {
            for (i, child_region) in above.iter().enumerate() {
                if !plans[*child_region].as_ref().unwrap().row_increasing {
                    if false {
                        println!(
                            "above[{}/{}] reject illegal stitch-out; parent.row_increasing {}",
                            i,
                            curr_plan.children.as_option().unwrap().above.len(),
                            curr_plan.row_increasing
                        );
                    }
                    return false;
                }
            }
        }

        let below: Option<&[usize]> = curr_plan
            .children
            .as_option()
            .map(|children| children.below.as_slice());
        let below: Option<&[usize]> = if curr_plan.row_increasing {
            // the last one is allowed to tail-escape, so don't check it
            below
                .and_then(|below| below.split_last())
                .map(|(_omega, early)| early)
        } else {
            below
        };

        if let Some(below) = below {
            for (i, child_region) in below.iter().enumerate() {
                if plans[*child_region].as_ref().unwrap().row_increasing {
                    if false {
                        println!(
                            "below[{}/{}] reject illegal stitch-out; parent.row_increasing {}",
                            i,
                            curr_plan.children.as_option().unwrap().below.len(),
                            curr_plan.row_increasing
                        );
                    }
                    return false;
                }
            }
        }

        true
    }

    /// # Panics
    /// if the `roots` of an `A` variant are empty, or if this is a `Void`
    #[must_use]
    pub fn legal_last_root(node: &Node) -> bool {
        match node {
            Node::A(roots, plans) => {
                let last_root = roots.last().unwrap();
                let illegal = matches!(
                    plans[*last_root].as_ref().unwrap().children,
                    AdjacentRegion::FirstUncracked(_)
                );
                !illegal
            }
            Node::Illegal => false,
            Node::Void => panic!("impossible candidate {:?}", node),
        }
    }

    pub fn clear_cache(&self) {
        let mut cost_cache = self.cost_cache.borrow_mut();
        cost_cache.clear();
    }

    pub fn cost_for(&self, roots: &[usize], plans: &[Option<RegionPlanCandidate>]) -> PlanCostLog {
        let key = RefCostKey::from_ref(roots, plans);
        if let Some(cost) = self.cost_cache.borrow().get2(&key) {
            *self.cache_hit_count.borrow_mut() += 1;
            return (*cost).clone();
        }

        let cost_log = vec![];

        let mut narrator = if false {
            Narrator::none()
        } else {
            Narrator::new("/tmp/cost-for-one.txt")
        };
        narrator.maybe_log(|| {
            format!(
                "roots {:?}\nplans {:#?}\nregions {:#?}\n",
                roots, plans, self.regions
            )
        });

        // XXX calculate the cost of the tail_escape backstitch

        let cost_log =
            self.cost_for_tail_recursive(roots, plans, self.start_xy, cost_log, &mut narrator);

        let rval = PlanCostLog::CrackSum(cost_log);
        let mut cost_cache = self.cost_cache.borrow_mut();
        /* if cost_cache.len() > 50000 {
            #[cfg(debug_assertions)]
            println!(
                "cache overload, resetting (don't panic, this is just a memory-saving measure)"
            );
            cost_cache.clear();
        }*/
        cost_cache.insert(key.into_value(), rval.clone());
        rval
    }

    pub fn cost_for_node(&self, node: &Node) -> PlanCostLog {
        match node {
            Node::A(roots, plans) => self.cost_for(roots, plans),
            _ => PlanCostLog::Prefix(0.0),
        }
    }

    #[allow(clippy::similar_names)]
    fn cost_for_tail_recursive(
        &self,
        roots: &[usize],
        plans: &[Option<RegionPlanCandidate>],
        prev: Option<(f32, f32)>,
        mut cost_log: Vec<PlanCostLog>,
        narrator: &mut Narrator,
    ) -> Vec<PlanCostLog> {
        match roots.first() {
            Some(root0) => {
                if let Some(start_xy) = prev {
                    // let tmp: &RegionPlanCandidate = plans[*root0].as_ref().unwrap();
                    let xy = self.first_stitch_point(*root0, plans);
                    //first_stitch_point(&self.regions[*root0], &self.params, tmp.row_increasing, tmp.left_to_right0.unwrap());
                    let distance = L2(xy.0 - start_xy.0, xy.1 - start_xy.1);
                    let cost: PlanCostLog = PlanCostLog::Prefix(distance);
                    narrator.maybe_log(|| format!("inter-adjacent cost {cost:?}",));
                    cost_log.push(cost);
                }

                let (cost, end_xy) =
                    self.cost_for_one(*root0, CanyonGeometryPlus::None, plans, narrator);

                cost_log.push(cost);

                self.cost_for_tail_recursive(&roots[1..], plans, Some(end_xy), cost_log, narrator)
            }
            None => cost_log,
        }
    }

    pub(super) fn first_stitch_point(
        &self,
        region_idx: usize,
        plans: &[Option<RegionPlanCandidate>],
    ) -> (f32, f32) {
        let region = &self.regions[region_idx];
        let plan = plans[region_idx].as_ref().unwrap();

        if let AdjacentRegion::FirstUncracked(children) = &plan.children {
            let first_children = if plan.row_increasing {
                &children.above
            } else {
                &children.below
            };

            if let Some(child0) = first_children.first() {
                return self.first_stitch_point(*child0, plans);
            }
        }

        plan.first_stitch_point(region, &self.params)
    }

    ///
    /// #returns
    /// the cost of the stitch plan, and the coordinates of the last stitch point
    pub(super) fn cost_for_one(
        &self,
        start_index: usize,
        mut canyon_pre: CanyonGeometryPlus,
        regions: &[Option<RegionPlanCandidate>],
        narrator: &mut Narrator,
    ) -> (PlanCostLog, (f32, f32)) {
        let curr_region = &self.regions[start_index];

        let curr_plan = regions[start_index].as_ref().unwrap();

        /*println!(
            "plan[{}].row_increasing {:?}",
            start_index, curr_plan.row_increasing
        );*/
        if curr_plan.row_increasing {
            canyon_pre = canyon_pre.combine_canyon_prelude_forward(
                narrator,
                curr_region,
                curr_plan.row_increasing,
                curr_plan.left_to_right0,
            );
        } else {
            /*println!(
                "concatenate {:?}\nand{:?}  {:?}",
                canyon_pre, curr_plan, curr_region
            );*/
            canyon_pre = canyon_pre.combine_canyon_prelude_backward(
                narrator,
                curr_region,
                curr_plan.row_increasing,
                curr_plan.left_to_right0,
            );
        }

        let mut cost_log = Vec::new();

        let (first_uncracked, children) = curr_plan.children.unpacked();

        /*println!(
            "first_uncracked {}; children: {:?}",
            first_uncracked, children
        );*/

        let end_xy = if let Some(children) = children {
            if true {
                assert!(
                    Self::legal_children_inner(start_index, regions),
                    "non-tail stitch escape"
                );
            }

            let (children_before, children_after, row_first, row_last) = if curr_plan.row_increasing
            {
                (
                    &children.above,
                    &children.below,
                    0,
                    curr_region.row_count - 1,
                )
            } else {
                (
                    &children.below,
                    &children.above,
                    curr_region.row_count - 1,
                    0,
                )
            };

            //let first_core_xy = curr_plan.first_stitch_point(curr_region, &self.params);

            //println!("cost for {} canyon_pre = {:?}", start_index, &canyon_pre);

            let (cost, _end_xy) = self.cost_for_cracks(
                children_before,
                curr_plan.left_to_right_for_row(row_first),
                curr_region.x_spans[row_first],
                regions,
                canyon_pre,
                curr_region.min_row + i32::try_from(row_first).expect("wrap"),
                first_uncracked,
                narrator,
            );
            cost_log.push(cost);

            /*
                        println!("first uncracked stitchback  {:?} -> {:?}", end_xy, first_core_xy);
                        cost_log.push(PlanCostLog::InterCrack(L2(first_core_xy.0-end_xy.0,
                        first_core_xy.1 - end_xy.1)));
            */

            let (cost, end_xy) = self.cost_for_cracks(
                children_after,
                curr_plan.left_to_right_for_row(row_last),
                curr_region.x_spans[row_last],
                regions,
                CanyonGeometryPlus::None,
                curr_region.min_row + i32::try_from(row_last).expect("wrap"),
                false,
                narrator,
            );
            cost_log.push(cost);

            end_xy
        } else {
            let mut diag = Self::canyon_diagram();
            let cost = Self::cost_for_canyon(&canyon_pre, narrator, &mut diag, &self.params);
            //println!("no children, canyon cost {:?}", cost);
            cost_log.push(cost);
            curr_plan.last_stitch_point(curr_region, &self.params)
        };

        //canyon_pre.combine

        // costs:
        // canyon stitch
        // crack backtrack
        // crack forward track (stitches needed to go from the region exit to the crack location on the parent
        // backstitch (satin push)

        //println!("cost = sum( {:?} )", cost_log);

        (
            PlanCostLog::Region(i32::try_from(start_index).expect("wrap"), cost_log),
            end_xy,
        )
    }

    fn cost_for_canyon<D>(
        canyon_pre: &CanyonGeometryPlus,
        narrator: &mut Narrator,
        diag: &mut D,
        params: &CanyonParams,
    ) -> PlanCostLog
    where
        D: CanyonDiagnostic,
    {
        let cost = match canyon_pre {
            CanyonGeometryPlus::None => 0.0,
            CanyonGeometryPlus::Start(_) => unimplemented!(),
            CanyonGeometryPlus::Complex(start_xy, geom) => {
                diag.set_start_point(geom, *start_xy, |xy| {
                    (xy.0 * params.scale_x, xy.1 * params.scale_y)
                });
                narrator.maybe_log(|| format!("scale = ({}, {})", params.scale_x, params.scale_y));
                let node = params.calculate_run(*start_xy, geom, narrator, diag);
                let stitches = node.into_point_list();
                let stitches = Self::first_list_and_last(
                    *start_xy,
                    stitches,
                    geom.first_stitch_point(|row| params.y_for_row(row), params.scale_x),
                );
                //println!("stitches = {:?}", stitches);
                Self::cost_for_stitches(&stitches)
            }
        };
        // println!("cost_for_canyon {} for {:?}", cost, canyon_pre);
        PlanCostLog::Canyon(cost)
    }

    /// # Arguments
    ///
    /// * `others` - the region indices for the regions that will cause the stitch row to crack
    /// * `left_to_right` - is this crack row stitched left-to-right?
    /// * `x_span` - a tuple `(start_col , end_col)` for the current stitch row that is being cracked
    /// * `plans` - all the region stitch plans in this candidate
    /// * `canyon_pre` - the stitch canyon leading to this region
    /// * `tops` - is this crack on the top of the other region?
    /// * `backstitch_row_increasing` - what value of `row_increasing` for the other region represents a backstitch (as opposed to a tail escape)
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::cast_precision_loss)]
    fn cost_for_cracks(
        &self,
        others: &[usize],
        left_to_right: bool,
        x_span: (i32, i32),
        plans: &[Option<RegionPlanCandidate>],
        canyon_pre: CanyonGeometryPlus,
        world_row: i32,
        first_uncracked: bool,
        narrator: &mut Narrator,
    ) -> (PlanCostLog, (f32, f32)) {
        //println!("cost_for_cracks(,,,,{:?}) {{", canyon_pre);

        let cracks = self.cracks_for(others, plans, world_row);

        //println!("cracks = {:?}", cracks);

        let (start_col, end_col) = if left_to_right {
            (x_span.0, x_span.1 + 1)
        } else {
            (x_span.1 + 1, x_span.0)
        };

        let start_x = self.params.x_for_col(start_col);
        let end_x = self.params.x_for_col(end_col);

        let mut sum = TravelAccumulator::new(start_x);
        let (mut sum, end_xy) = if cracks.is_empty() {
            let mut diag = SearchContext::canyon_diagram();

            let cost = Self::cost_for_canyon(&canyon_pre, narrator, &mut diag, &self.params);
            //println!("no cracks, canyon to subregion {:?}", cost);
            sum.log.push(cost);

            sum.check_in(end_x);

            (sum, (end_x, self.params.y_for_row(world_row)))
        } else {
            let derp = if first_uncracked {
                cracks.split_first()
            } else {
                None
            };

            let cracks_tail = if let Some((crack0, remainder)) = derp {
                let candidate0 = &crack0.1;
                sum.log.push(
                    self.cost_for_one(candidate0.this_region, canyon_pre, plans, narrator)
                        .0,
                );
                let end_xy = candidate0
                    .last_stitch_point(&self.regions[candidate0.this_region], &self.params);

                /*println!("last stitch point r{} {:?}", candidate0.this_region, end_xy);

                println!(
                    "l2r {}; x_span {:?}; world_row {}",
                    left_to_right, x_span, world_row
                );*/
                let next_x = self
                    .params
                    .x_for_col(if left_to_right { x_span.0 } else { x_span.1 });
                let next_y = self.params.y_for_row(world_row);

                let stitchback_cost = L2(end_xy.0 - next_x, end_xy.1 - next_y);
                /*println!(
                    "first uncracked stitchback cost {} for {:?} -> ({}, {})",
                    stitchback_cost, end_xy, next_x, next_y
                );*/

                sum.log.push(PlanCostLog::CrackReturn(stitchback_cost));

                remainder
            } else {
                let mut diag = Self::canyon_diagram();

                let cost = Self::cost_for_canyon(&canyon_pre, narrator, &mut diag, &self.params);
                //println!("cost for canyon {:?}\n  to cracks = {:?}", canyon_pre, cost);
                sum.log.push(cost);

                &cracks
            };

            let end_xy = self.cost_for_cracks_tail(
                plans,
                world_row,
                cracks_tail,
                end_x,
                x_span,
                &mut sum,
                narrator,
            );
            (sum, end_xy)
        };
        let scale_x = self.params.scale_x;
        let dc2dx = |dc: i32| -> f32 { dc as f32 * scale_x };

        let d1 = dc2dx(x_span.1 + 1 - x_span.0);
        sum.log.push(PlanCostLog::Rollback(-d1));

        //println!("{}\n}}", msg);

        (PlanCostLog::CrackSum(sum.log), end_xy)
    }

    pub fn canyon_diagram() -> SVGCanyonDiagram {
        #[cfg(feature = "canyon-debug")]
        return SVGCanyonDebug::new();
        #[cfg(not(feature = "canyon-debug"))]
        SVGCanyonDiagram::none()
    }

    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::similar_names)]
    fn cost_for_cracks_tail(
        &self,
        plans: &[Option<RegionPlanCandidate>],
        world_row: i32,
        cracks: &[(Crack, RegionPlanCandidate)],
        end_x: f32,
        x_span: (i32, i32),
        sum: &mut TravelAccumulator,
        narrator: &mut Narrator,
    ) -> (f32, f32) {
        let (tail, cracks) = if let Some(last) = cracks.last() {
            let ((_x9, _dir9), plan9) = last;
            let tops = world_row < self.regions[plan9.this_region].min_row;
            if plan9.row_increasing == tops {
                let (last, tmp) = cracks.split_last().unwrap();
                (Some(last), tmp)
            } else {
                (None, cracks)
            }
        } else {
            (None, cracks)
        };

        // println!("tail {:?}; cracks{:?}", tail, cracks);

        let mut push_subregion_cost =
            |x: f32, plan2: &RegionPlanCandidate, sum: &mut TravelAccumulator| -> (f32, f32) {
                let row = {
                    let other_region = &self.regions[plan2.this_region];
                    let tops = world_row < other_region.min_row;
                    /*println!(
                        "subregion canyon setup world_row={}; other_region row={}+{}; tops={}",
                        world_row, other_region.min_row, other_region.row_count, tops
                    );*/
                    if tops {
                        other_region.min_row - 1
                    } else {
                        other_region.min_row + i32::try_from(other_region.row_count).expect("wrap")
                    }
                };
                //println!("cost canyon starting {}, {}", x, self.params.y_for_row(row));
                let (cost, end_xy) = self.cost_for_one(
                    plan2.this_region,
                    CanyonGeometryPlus::Start((x, self.params.y_for_row(row))),
                    plans,
                    narrator,
                );
                sum.log.push(cost);
                end_xy
            };

        let crack_y = self.params.y_for_row(world_row);
        let x_span_world = (
            self.params.x_for_col(x_span.0),
            self.params.x_for_col(x_span.1 + 1),
        );
        for ((x, _dir), plan2) in cracks {
            //println!("crack x {}", x);
            let stitch_x = x.clamp(x_span_world.0, x_span_world.1);
            let end_xy = push_subregion_cost(stitch_x, plan2, sum);

            let dist = L2(stitch_x - end_xy.0, crack_y - end_xy.1);
            /*println!(
                "cost {} for return to crack {:?} -> ({}, {})",
                dist, end_xy, stitch_x, crack_y
            );*/
            sum.log.push(PlanCostLog::CrackReturn(dist));

            sum.check_in(stitch_x);
        }

        sum.check_in(end_x);

        if let Some(((x9, _dir), plan9)) = tail {
            //println!("tail escape r{} at {} ", plan9.this_region, x9);
            sum.check_in(*x9);
            push_subregion_cost(*x9, plan9, sum)
        } else {
            (end_x, self.params.y_for_row(world_row))
        }
    }

    fn first_list_and_last<T>(first: T, mut middle: Vec<T>, last: T) -> Vec<T> {
        middle.insert(0, first);
        middle.push(last);
        middle
    }

    fn cost_for_stitches(points: &[(f32, f32)]) -> f32 {
        if points.is_empty() {
            return 0.0;
        }
        (0..(points.len() - 1))
            .map(|idx| {
                let p1 = &points[idx];
                let p2 = &points[idx + 1];
                L2(p1.0 - p2.0, p1.1 - p2.1)
            })
            .sum()
    }

    pub(super) fn cracks_for(
        &self,
        others: &[usize],
        plans: &[Option<RegionPlanCandidate>],
        world_row: i32,
    ) -> Vec<(Crack, RegionPlanCandidate)> {
        //println!("cracks_for(\n{:?},\n {:?},\n {})", others, plans, world_row);
        others
            .iter()
            .map(|&other_idx| {
                let other_region = &self.regions[other_idx];
                let other_plan = plans[other_idx].as_ref().unwrap();
                let backstitch_row_increasing = world_row > other_region.min_row;
                let tops = !backstitch_row_increasing;
                (
                    Self::crack_for(
                        other_region,
                        other_plan.row_increasing,
                        other_plan.left_to_right0,
                        backstitch_row_increasing,
                        tops,
                        &self.params,
                    ),
                    other_plan.clone(),
                )
            })
            .collect()
    }

    #[allow(clippy::fn_params_excessive_bools)] // XXX deal with this later
    pub fn crack_for(
        other_region: &FloodStitchRegion,
        row_increasing: bool,
        left_to_right_0: bool,
        backstitch_row_increasing: bool,
        tops: bool,
        params: &CanyonParams,
    ) -> Crack {
        let (col, dir) = Self::col_crack_for(
            other_region,
            row_increasing,
            left_to_right_0,
            backstitch_row_increasing,
            tops,
        );
        (params.x_for_col(col), dir)
    }

    #[allow(clippy::fn_params_excessive_bools)] // XXX deal with this later
    pub fn col_crack_for(
        other_region: &FloodStitchRegion,
        row_increasing: bool,
        left_to_right_0: bool,
        backstitch_row_increasing: bool,
        tops: bool,
    ) -> (i32, CrackDirection) {
        let exit = backstitch_row_increasing == row_increasing;
        let subrow = if tops == exit {
            0
        } else {
            other_region.row_count - 1
        };
        let l2r = left_to_right_for_row(subrow, row_increasing, left_to_right_0);
        let x_spans = other_region.x_spans[subrow];

        /*println!(
            "col_crack_for; exit {}; subrow {}; l2r {}; x_spans {:?}",
            exit, subrow, l2r, x_spans
        );*/
        let col = if l2r { x_spans.1 + 1 } else { x_spans.0 };

        let dir = if l2r {
            CrackDirection::OrLesser
        } else {
            CrackDirection::OrGreater
        };
        (col, dir)
    }

    pub fn hash_count(&self) -> usize {
        self.cost_cache.borrow().len()
    }

    pub fn cache_hits(&self) -> usize {
        *self.cache_hit_count.borrow()
    }

    pub fn left_to_right_options(&'_ self) -> impl Iterator<Item = bool> + '_ {
        self.algo.left_to_right_options.iter().copied()
    }
}
