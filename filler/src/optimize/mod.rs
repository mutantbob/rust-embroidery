use crate::canyon_navigator::{calculate_run, CanyonGeometryPlus, CanyonParams};
use crate::cracked_row::index_to_crack;
use crate::flood_fill::FloodStitchRegion;
use crate::flood_stitch_plan::{StitchTree, StitchTreeNode};
use crate::optimize::search_context::SearchContext;
use crate::optimize::AdjacentRegion::{FirstUncracked, Regular};
use crate::svg_diag::SVGCanyonDiagram;
use crate::{Narrator, StitchFillPlan};
use pathfinding::num_traits::Zero;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::ops::Index;

mod search_context;

//

/// Since rust *really* doesn't want you to treat f32 as Eq,
/// I must engage in some unsightly shenanigans
#[derive(Eq, Clone, Copy, Debug)]
struct Cost {
    really_a_float: i32,
}

impl Cost {
    fn new(val: f32) -> Cost {
        if val.is_nan() {
            panic!("NaNs can't be Ord");
        }

        let ptr = &val as *const f32;
        let ptr = ptr as *const i32;
        Cost {
            really_a_float: unsafe { *ptr },
        }
    }

    fn val(&self) -> f32 {
        let ptr = &self.really_a_float as *const i32;
        let ptr = ptr as *const f32;
        unsafe { *ptr }
    }
}

impl Ord for Cost {
    fn cmp(&self, other: &Self) -> Ordering {
        self.partial_cmp(&other).unwrap()
    }
}

impl PartialEq for Cost {
    fn eq(&self, other: &Self) -> bool {
        self.really_a_float == other.really_a_float
    }
}

impl PartialOrd for Cost {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.val().partial_cmp(&other.val())
    }
}

impl From<f32> for Cost {
    fn from(cost: f32) -> Self {
        Cost::new(cost)
    }
}

impl Zero for Cost {
    fn zero() -> Self {
        Cost::new(0.0)
    }

    fn is_zero(&self) -> bool {
        self.val() == 0.0
    }
}

impl std::ops::Add for Cost {
    type Output = Cost;

    fn add(self, rhs: Self) -> Self::Output {
        Cost::new(self.val() + rhs.val())
    }
}

//

#[derive(Eq, Hash, PartialEq, Clone, Debug)]
enum Node {
    Void,
    // the first element is the index of the stitch root
    A(Vec<usize>, Vec<Option<RegionPlanCandidate>>),
    /// this represents a situation where a contiguous region was excluded due to a stitch-out condition,
    Illegal,
}

//

#[derive(Eq, Hash, PartialEq, Clone, Debug)]
struct RegionPlanCandidate {
    this_region: usize,
    row_increasing: bool,
    left_to_right0: bool,
    above: AdjacentRegion<usize>,
    below: AdjacentRegion<usize>,
}

pub fn left_to_right_for_row(subrow: usize, row_increasing: bool, left_to_right0: bool) -> bool {
    ((subrow % 2 == 0) == row_increasing) == left_to_right0
}

impl RegionPlanCandidate {
    fn blank(idx: usize, row_increasing: bool, l2r: bool) -> RegionPlanCandidate {
        RegionPlanCandidate {
            this_region: idx,
            row_increasing,
            left_to_right0: l2r,
            above: AdjacentRegion::None,
            below: AdjacentRegion::None,
        }
    }

    fn left_to_right_for_row(&self, subrow: usize) -> bool {
        ((subrow % 2 == 0) == self.row_increasing) == self.left_to_right0
    }

    fn first_stitch_point(&self, region: &FloodStitchRegion, plan: &CanyonParams) -> (f32, f32) {
        let subrow = if self.row_increasing {
            0
        } else {
            region.row_count - 1
        };
        let x_span = &region.x_spans[subrow];
        let col = if left_to_right_for_row(subrow, self.row_increasing, self.left_to_right0) {
            x_span.0
        } else {
            x_span.1
        };

        plan.xy_for(col, region.min_row + subrow as i32)
    }
}

//

struct TravelAccumulator {
    cursor: f32,
    log: Vec<PlanCostLog>,
}

impl TravelAccumulator {
    fn new(cursor: f32) -> TravelAccumulator {
        // println!("TravelAccumulator::new({})", cursor);
        TravelAccumulator {
            cursor,
            log: vec![],
        }
    }

    fn check_in(&mut self, location: f32) {
        // println!("TravelAccumulator::check_in({})", location);
        self.log
            .push(PlanCostLog::InterCrack((location - self.cursor).abs()));
        self.cursor = location;
    }
}

//

#[derive(Debug)]
enum PlanCostLog {
    Canyon(f32),
    CrackSum(Vec<PlanCostLog>),
    InterCrack(f32),
    Rollback(f32), // the value should probably be negative
}

impl From<&PlanCostLog> for f32 {
    fn from(arg: &PlanCostLog) -> Self {
        match arg {
            PlanCostLog::Canyon(val)
            | PlanCostLog::InterCrack(val)
            | PlanCostLog::Rollback(val) => *val,
            PlanCostLog::CrackSum(list) => list.iter().map(|x| -> f32 { x.into() }).sum(),
        }
    }
}

impl From<PlanCostLog> for f32 {
    fn from(arg: PlanCostLog) -> Self {
        Self::from(&arg)
    }
}

//

#[derive(Debug, Clone)]
pub enum AdjacentRegion<T> {
    None,
    FirstUncracked(Vec<T>),
    Regular(Vec<T>),
}

impl<T: Eq> Eq for AdjacentRegion<T> {}

impl<T: PartialEq> PartialEq for AdjacentRegion<T> {
    fn eq(&self, other: &Self) -> bool {
        match self {
            AdjacentRegion::None => matches!(other, AdjacentRegion::None),
            FirstUncracked(list1) => match other {
                AdjacentRegion::FirstUncracked(list2) => list1.eq(list2),
                _ => false,
            },
            Regular(list1) => match other {
                AdjacentRegion::Regular(list2) => list1.eq(list2),
                _ => false,
            },
        }
    }
}

impl<T: Hash> Hash for AdjacentRegion<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            AdjacentRegion::None => state.write_i8(42),
            FirstUncracked(list) => {
                state.write_i8(69);
                list.hash(state);
            }
            Regular(list) => {
                state.write_i8(7);
                list.hash(state);
            }
        }
    }
}

impl<T> AdjacentRegion<T>
where
    T: Clone,
{
    fn possible_appends(&self, val: T, first_may_uncrack: bool) -> Vec<AdjacentRegion<T>> {
        match self {
            AdjacentRegion::None => {
                if first_may_uncrack {
                    vec![FirstUncracked(vec![val.clone()]), Regular(vec![val])]
                } else {
                    vec![Regular(vec![val])]
                }
            }
            FirstUncracked(regions) => vec![FirstUncracked(Self::vec_plus_one(regions, val))],
            Regular(regions) => vec![Regular(Self::vec_plus_one(regions, val))],
        }
    }

    fn vec_plus_one(list: &[T], one: T) -> Vec<T> {
        let mut rval: Vec<T> = Vec::from(list);
        rval.push(one);
        rval
    }
}

impl<T> AdjacentRegion<T> {
    fn map<S, F>(&self, f: F) -> AdjacentRegion<S>
    where
        S: std::marker::Sized,
        T: Sized,
        F: FnMut(&T) -> S,
    {
        match self {
            AdjacentRegion::None => AdjacentRegion::None,
            FirstUncracked(list) => AdjacentRegion::FirstUncracked(list.iter().map(f).collect()),
            Regular(list) => AdjacentRegion::Regular(list.iter().map(f).collect()),
        }
    }

    fn last(&self) -> Option<&T> {
        match self {
            AdjacentRegion::None => None,
            FirstUncracked(list) | Regular(list) => list.last(),
        }
    }

    #[cfg(test)] // it happens to only be used by test code right now
    fn len(&self) -> usize {
        match self {
            AdjacentRegion::None => 0,
            FirstUncracked(list) | Regular(list) => list.len(),
        }
    }
}

impl<T> Index<usize> for AdjacentRegion<T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        match self {
            AdjacentRegion::None => panic!("index out of bounds, there are no elements"),
            FirstUncracked(list) | Regular(list) => &list[index],
        }
    }
}

//

#[derive(Debug)]
pub struct FloodStitchPlan2 {
    pub tag: usize,               // just used in debugging
    pub row0_left_to_right: bool, // what direction would a forward stitch of region.min_row go?
    pub row_increasing: bool,
    pub region: FloodStitchRegion,
    pub above: AdjacentRegion<FloodStitchPlan2>, // the stuff to stitch after we stitch our core, or maybe before if we're reversed.
    pub below: AdjacentRegion<FloodStitchPlan2>, // the stuff to stitch before we stitch our core
}

impl FloodStitchPlan2 {
    pub fn stitch(
        &self,
        canyon_pre: CanyonGeometryPlus,
        plan: &StitchFillPlan,
        params: &CanyonParams,
    ) -> StitchTreeNode {
        let mut pieces: Vec<StitchTreeNode> = vec![];

        let mut narrator = Narrator::new(&format!("/tmp/narrator{}.svg", self.tag));

        let canyon_pre2 = if self.row_increasing {
            canyon_pre.combine_canyon_prelude_forward(
                &mut narrator,
                &self.region,
                self.row_increasing,
                self.row0_left_to_right,
            )
        } else {
            canyon_pre.combine_canyon_prelude_backward(
                &mut narrator,
                &self.region,
                self.row_increasing,
                self.row0_left_to_right,
            )
        };

        if self.region.row_count > 1 {
            if self.row_increasing {
                self.stitch_cracks(
                    &mut pieces,
                    &self.above,
                    self.region.min_row,
                    true,
                    canyon_pre2,
                    params,
                    plan,
                    &mut narrator,
                );
                pieces.push(self.stitch_core(plan, params.scale_x, 1..self.region.row_count - 1));
                self.stitch_cracks(
                    &mut pieces,
                    &self.below,
                    self.region.min_row + self.region.row_count as i32 - 1,
                    false,
                    CanyonGeometryPlus::None,
                    params,
                    plan,
                    &mut narrator,
                );
            } else {
                self.stitch_cracks(
                    &mut pieces,
                    &self.below,
                    self.region.min_row + self.region.row_count as i32 - 1,
                    true,
                    canyon_pre2,
                    params,
                    plan,
                    &mut narrator,
                );
                pieces.push(self.stitch_core(
                    plan,
                    params.scale_x,
                    (1..self.region.row_count - 1).rev(),
                ));
                self.stitch_cracks(
                    &mut pieces,
                    &self.above,
                    self.region.min_row,
                    false,
                    CanyonGeometryPlus::None,
                    params,
                    plan,
                    &mut narrator,
                );
            }
        } else {
            self.stitch_cracks(
                &mut pieces,
                &self.above,
                self.region.min_row,
                true,
                canyon_pre2,
                params,
                plan,
                &mut narrator,
            );
        }

        StitchTreeNode::SubRegion(self.tag, StitchTree { nodes: pieces })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stitch_cracks(
        &self,
        sink: &mut Vec<StitchTreeNode>,
        children: &AdjacentRegion<FloodStitchPlan2>,
        world_row: i32,
        first_crack: bool,
        canyon_pre: CanyonGeometryPlus,
        params: &CanyonParams,
        stitch_plan: &StitchFillPlan,
        narrator: &mut Narrator,
    ) {
        let cracks = children.map(|plan2| {
            let backstitch_row_increasing = world_row > plan2.region.min_row;
            let tops = !backstitch_row_increasing;
            SearchContext::crack_for(
                &plan2.region,
                plan2.row_increasing,
                plan2.row0_left_to_right,
                backstitch_row_increasing,
                tops,
                params,
            )
        });

        let mut first_row_points: Vec<(f32, f32)> = Vec::new();
        self.stitch_a_row(
            (world_row - self.region.min_row) as usize,
            stitch_plan,
            params.scale_x,
            &mut first_row_points,
        );

        let diag = &mut SVGCanyonDiagram::none();

        match cracks {
            AdjacentRegion::None => {
                if let CanyonGeometryPlus::Complex(start_xy, geom) = canyon_pre {
                    sink.push(calculate_run(
                        start_xy,
                        params.scale_x,
                        params.scale_y,
                        &geom,
                        params.run_quantum,
                        narrator,
                        diag,
                    ));
                }

                sink.push(StitchTreeNode::Plain(first_row_points))
            }
            FirstUncracked(cracks) => {
                if !first_crack {
                    panic!(
                        "invalid state: cracks are FirstUncracked, but this is not the first crack"
                    );
                }
                let (_x, _dir) = &cracks[0];
                sink.push(children[0].stitch(canyon_pre, stitch_plan, params));

                let mut prev_cursor: usize = 0;
                for i in 1..cracks.len() {
                    let crack = &cracks[i];
                    let plan2 = &children[i];
                    let cursor = index_to_crack(&first_row_points, *crack);
                    let cursor = if cursor < 0 {
                        panic!("negative?!")
                    } else {
                        cursor as usize
                    };
                    sink.push(StitchTreeNode::Plain(FloodStitchPlan2::stitch_subset(
                        &first_row_points,
                        prev_cursor,
                        cursor,
                    )));

                    sink.push(plan2.stitch(
                        CanyonGeometryPlus::Start(first_row_points[cursor]),
                        stitch_plan,
                        params,
                    ));

                    prev_cursor = cursor
                }
                sink.push(StitchTreeNode::Plain(Vec::from(
                    &first_row_points[prev_cursor..],
                )))
            }
            Regular(cracks) => {
                if let CanyonGeometryPlus::Complex(start_xy, geom) = canyon_pre {
                    sink.push(calculate_run(
                        start_xy,
                        params.scale_x,
                        params.scale_y,
                        &geom,
                        params.run_quantum,
                        narrator,
                        diag,
                    ))
                }

                let mut prev_cursor = 0;
                for (i, crack) in cracks.iter().enumerate() {
                    let plan2 = &children[i];
                    let cursor = index_to_crack(&first_row_points, *crack);
                    let cursor = if cursor < 0 {
                        panic!("negative?!")
                    } else {
                        cursor as usize
                    };
                    sink.push(StitchTreeNode::Plain(FloodStitchPlan2::stitch_subset(
                        &first_row_points,
                        prev_cursor,
                        cursor,
                    )));

                    sink.push(plan2.stitch(
                        CanyonGeometryPlus::Start(first_row_points[cursor]),
                        stitch_plan,
                        params,
                    ));

                    prev_cursor = cursor
                }

                let ignore_tail = !first_crack
                    && prev_cursor + 1 >= first_row_points.len()
                    && match children.last() {
                        None => false,
                        Some(last) => last.row_increasing == self.row_increasing,
                    };

                if ignore_tail {
                    println!(
                        "ignoring final redundant stitch of last crack for {}",
                        self.tag
                    );
                } else {
                    println!(
                        "crack final stitches [{}..] of {}",
                        prev_cursor,
                        first_row_points.len()
                    );
                    sink.push(StitchTreeNode::Plain(Vec::from(
                        &first_row_points[prev_cursor..],
                    )))
                }
            }
        }
    }

    fn stitch_subset(points: &[(f32, f32)], start: usize, end_inclusive: usize) -> Vec<(f32, f32)> {
        match end_inclusive.cmp(&start) {
            Ordering::Less => {
                let mut rval = Vec::from(&points[end_inclusive..start + 1]);
                rval.reverse();
                rval
            }
            Ordering::Equal => vec![],
            Ordering::Greater => Vec::from(&points[start..end_inclusive + 1]),
        }
    }

    pub fn stitch_core<I>(&self, plan: &StitchFillPlan, x_scale: f32, range: I) -> StitchTreeNode
    where
        I: Iterator<Item = usize>,
    {
        let mut point_list = Vec::new();
        for i in range {
            self.stitch_a_row(i, plan, x_scale, &mut point_list);
        }

        StitchTreeNode::Plain(point_list)
    }

    pub fn stitch_a_row(
        &self,
        subrow: usize,
        plan: &StitchFillPlan,
        x_scale: f32,
        mut point_list: &mut Vec<(f32, f32)>,
    ) {
        use super::stitch_horiz_run2;

        let xspan = self.region.x_spans[subrow];

        let mut x1 = xspan.0 as f32 * x_scale;
        let mut x2 = (xspan.1 + 1) as f32 * x_scale;
        let left_to_right = self.row_left_to_right(subrow) == self.row_increasing;
        if !left_to_right {
            std::mem::swap(&mut x1, &mut x2);
        }
        let row = subrow as i32 + self.region.min_row;
        stitch_horiz_run2(&mut point_list, x1, x2, -row, plan, true, true);
    }

    pub fn row_left_to_right(&self, row: usize) -> bool {
        self.row0_left_to_right == (row % 2 == 0)
    }
}

//

fn first_neighbor(
    region: usize,
    region_count: usize,
    row_increasing: bool,
    left_to_right0: bool,
) -> Vec<Option<RegionPlanCandidate>> {
    (0..region_count)
        .map(|r| {
            if r == region {
                Some(RegionPlanCandidate::blank(
                    region,
                    row_increasing,
                    left_to_right0,
                ))
            } else {
                None
            }
        })
        .collect()
}

fn region_plan_candidates(idx: usize) -> Vec<RegionPlanCandidate> {
    vec![
        RegionPlanCandidate::blank(idx, false, false),
        RegionPlanCandidate::blank(idx, false, true),
        RegionPlanCandidate::blank(idx, true, false),
        RegionPlanCandidate::blank(idx, true, true),
    ]
}

//

pub fn optimize_stitches(regions: Vec<FloodStitchRegion>) -> Vec<FloodStitchPlan2> {
    let ctx = SearchContext::for_testing(regions);

    let (mut nodes, cost) = ctx.astar().unwrap();
    println!("{:?}", cost.val());
    let win = nodes.pop().unwrap();

    match win {
        Node::A(roots, plans) => {
            let mut tmp = zip_weirdly(&ctx.regions, plans);
            convert(&mut tmp, &roots)
        }
        _ => panic!("stitch optimize result is void ?"),
    }
}

fn zip_weirdly(
    regions: &[FloodStitchRegion],
    plans: Vec<Option<RegionPlanCandidate>>,
) -> Vec<Option<(RegionPlanCandidate, FloodStitchRegion)>> {
    plans
        .into_iter()
        .map(|o| o.unwrap_or_else(|| RegionPlanCandidate::blank(0, true, true)))
        .zip(regions.iter().cloned())
        .map(Some)
        .collect()
}

fn convert_one_contiguous(
    plan: &mut Vec<Option<(RegionPlanCandidate, FloodStitchRegion)>>,
    root_index: usize,
) -> FloodStitchPlan2 {
    let (rpc, region) = plan[root_index]
        .take()
        .unwrap_or_else(|| panic!("did region {} get converted already?", root_index));

    let above = rpc.above.map(|idx| convert_one_contiguous(plan, *idx));
    let below = rpc.below.map(|idx| convert_one_contiguous(plan, *idx));

    FloodStitchPlan2 {
        tag: root_index,
        region,
        row0_left_to_right: rpc.left_to_right0,
        row_increasing: rpc.row_increasing,
        above,
        below,
    }
}

fn convert(
    plan: &mut Vec<Option<(RegionPlanCandidate, FloodStitchRegion)>>,
    roots: &[usize],
) -> Vec<FloodStitchPlan2> {
    roots
        .iter()
        .map(|start_idx| convert_one_contiguous(plan, *start_idx))
        .collect()
}

#[cfg(test)]
mod test {
    use crate::canyon_navigator::{CanyonGeometryPlus, CanyonParams};
    use crate::flood_fill::test::{rectangular_pixel_run, tatami4};
    use crate::flood_fill::FloodStitchRegion;
    use crate::flood_stitch_plan::StitchTreeNode;
    use crate::optimize::search_context::SearchContext;
    use crate::optimize::{
        convert, left_to_right_for_row, optimize_stitches, zip_weirdly, AdjacentRegion, Cost,
        FloodStitchPlan2, Node, RegionPlanCandidate,
    };
    use crate::{StitchFillPattern, StitchFillPlan};
    use assert_approx_eq::assert_approx_eq;
    use embroidery_stitcher::{EmbroideryStitcher, StitchSink, ThreadColor};

    #[test]
    fn test1() {
        let regions = vec![FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10))];

        let plans = optimize_stitches(regions);
        println!("{:#?}", plans);

        let pitch = 0.27;
        let x_scale = pitch;
        let stitch_plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.0), 0.0);

        for x in plans {
            let node = x.stitch(
                CanyonGeometryPlus::None,
                &stitch_plan,
                &CanyonParams {
                    scale_x: x_scale,
                    scale_y: pitch,
                    run_quantum: 4.0,
                },
            );

            println!("stitches: {:#?}", node);
        }
    }

    #[test]
    fn test2() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(8, 15, 10, 20)),
        ];

        let x = optimize_stitches(regions);
        println!("{:#?}", x);
    }

    macro_rules! assert_xy_eq {
        ($actual:expr, $x:expr, $y:expr) => {
            assert_approx_eq!($actual.0, $x);
            assert_approx_eq!($actual.1, $y);
        };
    }

    #[test]
    fn test_cost_1() {
        let regions = vec![FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10))];

        let ctx = SearchContext::for_testing(regions);

        let plans = vec![Some(RegionPlanCandidate::blank(0, true, true))];
        {
            let (cost, end_xy) = ctx.cost_for_one(0, CanyonGeometryPlus::None, &plans);
            assert_xy_eq!(end_xy, 0.0, -0.9);
            let cost: f32 = cost.into();
            assert_eq!(cost, 0.0);
        }

        {
            let (cost, end_xy) = ctx.cost_for_one(0, CanyonGeometryPlus::Start((0.5, 1.0)), &plans);
            assert_xy_eq!(end_xy, 0.0, -0.9);
            let cost: f32 = cost.into();
            assert_approx_eq!(cost, 125.0f32.sqrt() * 0.1);
        }

        {
            let (cost, end_xy) =
                ctx.cost_for_one(0, CanyonGeometryPlus::Start((0.0, -0.1)), &plans);
            assert_xy_eq!(end_xy, 0.0, -0.9);
            let cost: f32 = cost.into();
            assert_approx_eq!(cost, 0.1);
        }
    }

    #[test]
    fn test_cost_2() {
        let regions = vec![FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10))];

        let ctx = SearchContext::for_testing(regions);

        let plans = vec![Some(RegionPlanCandidate::blank(0, false, true))];
        {
            let (cost, end_xy) = ctx.cost_for_one(0, CanyonGeometryPlus::None, &plans);
            assert_xy_eq!(end_xy, 0.0, 0.0);
            let cost: f32 = cost.into();
            assert_eq!(cost, 0.0);
        }

        {
            let (cost, end_xy) = ctx.cost_for_one(0, CanyonGeometryPlus::Start((0.5, 0.1)), &plans);
            assert_xy_eq!(end_xy, 0.0, 0.0);
            let cost: f32 = cost.into();
            assert_approx_eq!(cost, 125.0f32.sqrt() * 0.1);
        }

        {
            let (cost, end_xy) =
                ctx.cost_for_one(0, CanyonGeometryPlus::Start((0.0, -1.0)), &plans);
            assert_xy_eq!(end_xy, 0.0, 0.0);
            let cost: f32 = cost.into();
            assert_approx_eq!(cost, 0.10);
        }
    }

    fn assert_region_row_direction(
        neighbors: &[(Node, Cost)],
        region_index: usize,
        expected_row_increasing: bool,
    ) {
        for (candidate, _cost) in neighbors {
            match candidate {
                Node::A(_, plans) => {
                    let row_increasing = plans[region_index].as_ref().unwrap().row_increasing;
                    assert_eq!(row_increasing, expected_row_increasing);
                }
                _ => panic!("dammit"),
            }
        }
    }

    fn assert_region_both_directions(neighbors: &[(Node, Cost)], region_index: usize) {
        let mut mask = 0;
        for (candidate, _cost) in neighbors {
            match candidate {
                Node::A(_, plans) => {
                    let row_increasing = plans[region_index].as_ref().unwrap().row_increasing;
                    mask |= if row_increasing { 1 } else { 2 };
                    //assert_eq!(row_increasing, false);
                }
                _ => panic!("dammit"),
            }
        }
        assert_eq!(mask, 3);
    }

    #[test]
    fn test_neighbors_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let node1: Node = Node::A(
            vec![0],
            vec![Some(RegionPlanCandidate::blank(0, true, true)), None],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 4);

        assert_region_both_directions(&neighbors, 1);
    }

    #[test]
    fn test_neighbors_2() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let node1: Node = Node::A(
            vec![1],
            vec![None, Some(RegionPlanCandidate::blank(1, false, true))],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 4);

        assert_region_both_directions(&neighbors, 0);

        let mut mask = 0;
        for (candidate, _cost) in neighbors {
            match candidate {
                Node::A(_, plans) => {
                    let row_increasing = plans[0].as_ref().unwrap().row_increasing;
                    mask |= if row_increasing { 1 } else { 2 };
                }
                _ => panic!("dammit"),
            }
        }
        assert_eq!(mask, 3);
    }

    #[test]
    fn test_neighbors_3() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let node1: Node = Node::A(
            vec![0],
            vec![Some(RegionPlanCandidate::blank(0, false, true)), None],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 4);

        assert_region_row_direction(&neighbors, 1, false);
    }

    #[test]
    fn test_neighbors_4() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let node1: Node = Node::A(
            vec![1],
            vec![None, Some(RegionPlanCandidate::blank(1, true, true))],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 4);

        assert_region_row_direction(&neighbors, 1, true);
    }

    /// scenario:
    /// r0 is row-increasing.
    /// r1 is below, and is also row-increasing, so a stitch-out.
    /// That means no other regions below can be stitched.
    #[test]
    fn test_neighbors_5() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 1, 10, 12)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let node1: Node = Node::A(
            vec![0],
            vec![
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, true, true)),
                None,
            ],
        );
        let neighbors = ctx.neighbors_of(&node1);

        // region 2 counts as discontiguous, this is going to cause problems

        for (node, _cost) in neighbors {
            if let Node::Illegal = node {
                // hooray
            } else {
                panic!("was not Node::Illegal")
            }
        }
    }

    /// scenario:
    /// r0 is row-increasing.
    /// r1 is below, and is row-decreasing, so not a stitch-out.
    /// That means r2 can be stitched either way
    #[test]
    fn test_neighbors_6() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 1, 10, 12)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let node1: Node = Node::A(
            vec![0],
            vec![
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
                None,
            ],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 4);

        assert_region_both_directions(&neighbors, 2);
    }

    /// scenario:
    /// r1 is row-decreasing.
    /// r0 is above, and is also row-decreasing, so a stitch-out.
    /// That means no other regions above can be stitched.
    #[test]
    fn test_neighbors_7() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
            FloodStitchRegion::new(&rectangular_pixel_run(13, 15, 7, 10)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let node1: Node = Node::A(
            vec![0],
            vec![
                Some(RegionPlanCandidate::blank(0, false, true)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: true,
                    above: AdjacentRegion::Regular(vec![0]),
                    below: AdjacentRegion::None,
                }),
                None,
            ],
        );
        let neighbors = ctx.neighbors_of(&node1);

        // region 2 counts as discontiguous, this is going to cause problems

        for (node, _cost) in neighbors {
            if let Node::Illegal = node {
                // hooray
            } else {
                panic!("was not Node::Illegal")
            }
        }
    }

    /// scenario:
    /// r1 is row-decreasing.
    /// r0 is above, and is row-increasing, so not a stitch-out.
    /// That means r2 can be stitched either way
    #[test]
    fn test_neighbors_8() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
            FloodStitchRegion::new(&rectangular_pixel_run(13, 15, 7, 10)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let node1: Node = Node::A(
            vec![0],
            vec![
                Some(RegionPlanCandidate::blank(0, true, true)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: true,
                    above: AdjacentRegion::Regular(vec![0]),
                    below: AdjacentRegion::None,
                }),
                None,
            ],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 4);

        assert_region_both_directions(&neighbors, 2);
    }

    #[test]
    fn test_crack_cost_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let (cost, end_xy) = ctx.cost_for_one(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
            ],
        );
        assert_xy_eq!(end_xy, 0.0, -0.9);
        println!("crack cost 1 is {:#?}", cost);
        let cost: f32 = cost.into();

        assert_eq!(cost, 1.0)
    }

    #[test]
    fn test_crack_cost_2() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let (cost, end_xy) = ctx.cost_for_one(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, false, false)),
            ],
        );
        assert_xy_eq!(end_xy, 0.0, -0.9);
        let cost: f32 = cost.into();

        assert_approx_eq!(cost, 1.0 + 1.0)
    }

    #[test]
    fn test_crack_cost_3() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let (cost, end_xy) = ctx.cost_for_one(
            1,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::None,
                }),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: true,
                    above: AdjacentRegion::Regular(vec![0]),
                    below: AdjacentRegion::None,
                }),
            ],
        );
        assert_xy_eq!(end_xy, 0.5, -1.0);
        let cost: f32 = cost.into();

        assert_eq!(cost, 1.0)
    }

    #[test]
    fn test_crack_cost_4() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let (cost, end_xy) = ctx.cost_for_one(
            1,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::None,
                }),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: true,
                    above: AdjacentRegion::Regular(vec![0]),
                    below: AdjacentRegion::None,
                }),
            ],
        );
        assert_xy_eq!(end_xy, 0.5, -1.0);
        let cost: f32 = cost.into();

        assert_approx_eq!(cost, 2.0)
    }

    #[test]
    fn test_cracks_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &AdjacentRegion::Regular(vec![1]),
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, false, false)),
            ],
            9,
        );

        assert_eq!(cracks.len(), 1);
        assert_approx_eq!((cracks[0].0).0, 1.0);
    }

    #[test]
    fn test_cracks_2() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &AdjacentRegion::Regular(vec![1]),
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
            ],
            9,
        );

        assert_eq!(cracks.len(), 1);
        assert_approx_eq!((cracks[0].0).0, 0.0);
    }

    /// this is a stitch-out.  make sure the crack is at the start of the successor region
    #[test]
    fn test_cracks_3() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &AdjacentRegion::Regular(vec![1]),
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, true, false)),
            ],
            9,
        );

        assert_eq!(cracks.len(), 1);
        assert_approx_eq!((cracks[0].0).0, 1.0);
    }

    /// this is a stitch-out.  make sure the crack is at the start of the successor region
    #[test]
    fn test_cracks_4() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &AdjacentRegion::Regular(vec![1]),
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, true, true)),
            ],
            9,
        );

        assert_eq!(cracks.len(), 1);
        assert_approx_eq!((cracks[0].0).0, 0.0);
    }

    #[test]
    fn test_cracks_5() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &AdjacentRegion::Regular(vec![0]),
            &[
                Some(RegionPlanCandidate::blank(0, true, true)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: false,
                    above: AdjacentRegion::Regular(vec![0]),
                    below: AdjacentRegion::None,
                }),
            ],
            10,
        );

        assert_eq!(cracks.len(), 1);
        assert_approx_eq!((cracks[0].0).0, 0.0);
    }

    #[test]
    fn test_cracks_6() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &AdjacentRegion::Regular(vec![0]),
            &[
                Some(RegionPlanCandidate::blank(0, true, false)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: false,
                    above: AdjacentRegion::Regular(vec![0]),
                    below: AdjacentRegion::None,
                }),
            ],
            10,
        );

        assert_eq!(cracks.len(), 1);
        assert_approx_eq!((cracks[0].0).0, 1.0);
    }

    #[test]
    fn test_cracks_7() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &AdjacentRegion::Regular(vec![0]),
            &[
                Some(RegionPlanCandidate::blank(0, false, true)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: false,
                    above: AdjacentRegion::Regular(vec![0]),
                    below: AdjacentRegion::None,
                }),
            ],
            10,
        );

        assert_eq!(cracks.len(), 1);
        assert_approx_eq!((cracks[0].0).0, 0.0);
    }

    #[test]
    fn test_cracks_8() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &AdjacentRegion::Regular(vec![0]),
            &[
                Some(RegionPlanCandidate::blank(0, false, false)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: false,
                    above: AdjacentRegion::Regular(vec![0]),
                    below: AdjacentRegion::None,
                }),
            ],
            10,
        );

        assert_eq!(cracks.len(), 1);
        assert_approx_eq!((cracks[0].0).0, 1.0);
    }

    #[test]
    fn test_escape_cost_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let (cost, end_xy) = ctx.cost_for_one(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, true, false)),
            ],
        );
        assert_xy_eq!(end_xy, 1.0, -1.9);
        let cost: f32 = cost.into();

        assert_approx_eq!(cost, 0.1);
    }

    #[test]
    fn test_escape_cost_2() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 8, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let (cost, end_xy) = ctx.cost_for_one(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, true, false)),
            ],
        );
        assert_xy_eq!(end_xy, 0.8, -1.9);
        println!("cost {:#?}", cost);
        let cost: f32 = cost.into();

        assert_approx_eq!(cost, 0.3);
    }

    #[test]
    fn test_escape_cost_3() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 8, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let (cost, end_xy) = ctx.cost_for_one(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1]),
                }),
                Some(RegionPlanCandidate::blank(1, true, false)),
            ],
        );
        assert_xy_eq!(end_xy, 0.8, -1.9);
        println!("cost {:#?}", cost);
        let cost: f32 = cost.into();

        assert_approx_eq!(cost, 0.9);
    }

    #[test]
    fn test_canyon_chain_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 14)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 12, 14, 19)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let plans = [
            Some(RegionPlanCandidate {
                this_region: 0,
                row_increasing: true,
                left_to_right0: true,
                above: AdjacentRegion::None,
                below: AdjacentRegion::Regular(vec![1]),
            }),
            Some(RegionPlanCandidate {
                this_region: 1,
                row_increasing: false,
                left_to_right0: true,
                above: AdjacentRegion::None,
                below: AdjacentRegion::FirstUncracked(vec![2]),
            }),
            Some(RegionPlanCandidate::blank(2, false, true)),
        ];
        let (cost, end_xy) = ctx.cost_for_one(0, CanyonGeometryPlus::None, &plans);
        assert_xy_eq!(end_xy, 0.0, -0.9);
        println!("canyon chain 1 cost is {:#?}", cost);
        let cost: f32 = cost.into();

        assert_approx_eq!(cost, 1.5);

        {
            println!(
                "l2r(0,false,true) = {}",
                left_to_right_for_row(4, false, true)
            );
            let xy = &plans[2]
                .as_ref()
                .unwrap()
                .first_stitch_point(&ctx.regions[2], &ctx.params);
            println!("first for 2 = {:?}", xy);
            assert_xy_eq!(xy, 1.2, -1.8);
        }
        {
            let xy = ctx.first_stitch_point(1, &plans);
            println!("first for 1 = {:?}", xy);
            assert_xy_eq!(xy, 1.2, -1.8);
        }
    }

    #[test]
    fn test_l2r_calc() {
        {
            let plan1 = RegionPlanCandidate::blank(0, true, true);
            assert_eq!(plan1.left_to_right_for_row(0), true);
            assert_eq!(plan1.left_to_right_for_row(1), false);
            assert_eq!(plan1.left_to_right_for_row(3), false);
        }
        {
            let plan2 = RegionPlanCandidate::blank(0, true, false);
            assert_eq!(plan2.left_to_right_for_row(0), false);
            assert_eq!(plan2.left_to_right_for_row(1), true);
            assert_eq!(plan2.left_to_right_for_row(3), true);
        }
        {
            let plan3 = RegionPlanCandidate::blank(0, false, true);
            assert_eq!(plan3.left_to_right_for_row(0), false);
            assert_eq!(plan3.left_to_right_for_row(1), true);
            assert_eq!(plan3.left_to_right_for_row(3), true);
        }
        {
            let plan4 = RegionPlanCandidate::blank(0, false, false);
            assert_eq!(plan4.left_to_right_for_row(0), true);
            assert_eq!(plan4.left_to_right_for_row(1), false);
            assert_eq!(plan4.left_to_right_for_row(3), false);
        }
    }

    #[test]
    fn test_exclusive_first_uncracked_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let ns = ctx.neighbors_of(&Node::A(
            vec![0],
            vec![Some(RegionPlanCandidate::blank(0, true, true)), None],
        ));

        let mut mask = 0;
        for (node, _cost) in ns {
            let uncracked = if let Node::A(_, plans) = node {
                match plans[0].as_ref().unwrap().below {
                    AdjacentRegion::None => panic!("there should be at least one neighbor"),
                    AdjacentRegion::FirstUncracked(_) => true,
                    AdjacentRegion::Regular(_) => false,
                }
            } else {
                panic!("not A Node");
            };

            mask = mask | if uncracked { 1 } else { 2 };
        }

        assert_eq!(mask, 2);
    }

    #[test]
    fn test_exclusive_first_uncracked_2() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let ns = ctx.neighbors_of(&Node::A(
            vec![0],
            vec![Some(RegionPlanCandidate::blank(0, false, true)), None],
        ));

        let mut mask = 0;
        for (node, _cost) in ns {
            let uncracked = if let Node::A(_, plans) = node {
                match plans[0].as_ref().unwrap().below {
                    AdjacentRegion::None => panic!("there should be at least one neighbor"),
                    AdjacentRegion::FirstUncracked(_) => true,
                    AdjacentRegion::Regular(_) => false,
                }
            } else {
                panic!("not A Node");
            };

            mask = mask | if uncracked { 1 } else { 2 };
        }

        assert_eq!(mask, 3);
    }

    #[test]
    fn test_exclusive_first_uncracked_3() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let ns = ctx.neighbors_of(&Node::A(
            vec![1],
            vec![None, Some(RegionPlanCandidate::blank(1, true, true))],
        ));

        let mut mask = 0;
        for (node, _cost) in ns {
            let uncracked = if let Node::A(_, plans) = node {
                match plans[1].as_ref().unwrap().above {
                    AdjacentRegion::None => panic!("there should be at least one neighbor"),
                    AdjacentRegion::FirstUncracked(_) => true,
                    AdjacentRegion::Regular(_) => false,
                }
            } else {
                panic!("not A Node");
            };

            mask = mask | if uncracked { 1 } else { 2 };
        }

        assert_eq!(mask, 3);
    }

    #[test]
    fn test_exclusive_first_uncracked_4() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let ns = ctx.neighbors_of(&Node::A(
            vec![1],
            vec![None, Some(RegionPlanCandidate::blank(1, false, true))],
        ));

        let mut mask = 0;
        for (node, _cost) in ns {
            let uncracked = if let Node::A(_, plans) = node {
                match plans[1].as_ref().unwrap().above {
                    AdjacentRegion::None => panic!("there should be at least one neighbor"),
                    AdjacentRegion::FirstUncracked(_) => true,
                    AdjacentRegion::Regular(_) => false,
                }
            } else {
                panic!("not A Node");
            };

            mask = mask | if uncracked { 1 } else { 2 };
        }

        assert_eq!(mask, 2);
    }

    #[test]
    fn exp1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 1, 10, 12)),
        ];

        //let ctx = SearchContext::for_testing(regions);

        let x = optimize_stitches(regions);
        println!("{:#?}", x);
    }

    #[test]
    fn exp2() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 1, 10, 12)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let (c1, end_xy) = ctx.cost_for_one(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1, 2]),
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
                Some(RegionPlanCandidate::blank(2, false, false)),
            ],
        );
        assert_xy_eq!(end_xy, 0.0, -0.9);
        let c1: f32 = c1.into();

        println!("\n\n#\n#\n#\n\n\n");
        let (c2, end_xy) = ctx.cost_for_one(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![1, 2]),
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
                Some(RegionPlanCandidate::blank(2, false, false)),
            ],
        );
        assert_xy_eq!(end_xy, 1.0, -0.9);
        let c2: f32 = c2.into();
        println!("\n\n#\n#\n#\n\n\n");

        let (c3, end_xy) = ctx.cost_for_one(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::Regular(vec![2, 1]),
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
                Some(RegionPlanCandidate::blank(2, false, false)),
            ],
        );
        assert_xy_eq!(end_xy, 1.0, -0.9);
        let c3: f32 = c3.into();

        println!("\n\n#\n#\n#\n\n\n");

        println!("costs {} , {} , {}", c1, c2, c3);
    }

    #[test]
    fn test_stitch_subset() {
        let points: Vec<(f32, f32)> = (0..8)
            .map(|i| ((i * 2) as f32, (i * 2 + 1) as f32))
            .collect();
        {
            let x = FloodStitchPlan2::stitch_subset(&points, 2, 4);

            assert_eq!(x.len(), 3);
            assert_eq!(x[0], (4.0, 5.0));
            assert_eq!(x[1], (6.0, 7.0));
            assert_eq!(x[2], (8.0, 9.0));
        }
        {
            let x = FloodStitchPlan2::stitch_subset(&points, 3, 1);

            assert_eq!(x.len(), 3);
            assert_eq!(x[0], (6.0, 7.0));
            assert_eq!(x[1], (4.0, 5.0));
            assert_eq!(x[2], (2.0, 3.0));
        }
        {
            let x = FloodStitchPlan2::stitch_subset(&points, 3, 3);

            assert_eq!(x.len(), 0);
        }
    }

    #[test]
    fn mission_backfill_exp_4() -> Result<(), std::io::Error> {
        let csv_fname = "/tmp/backfill4.csv";
        let svg_fname = "/tmp/backfill4.svg";
        let mut es: EmbroideryStitcher = EmbroideryStitcher::new(
            vec![
                ThreadColor::new(1, 255, 0, 0, "red"),
                ThreadColor::new(1, 0, 255, 0, "green"),
            ],
            csv_fname,
        )?;

        es.set_svg(svg_fname)?;
        es.stroke_width = 0.1;

        let r0 = FloodStitchRegion::new(&rectangular_pixel_run(20, 30, 0, 10));
        let r1 = FloodStitchRegion::new(&rectangular_pixel_run(0, 30, 10, 20));
        let r2 = FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10));

        let plan = convert(
            &mut vec![
                Some((
                    RegionPlanCandidate {
                        this_region: 0,
                        row_increasing: false,
                        left_to_right0: false,
                        above: AdjacentRegion::None,
                        below: AdjacentRegion::FirstUncracked(vec![1]),
                    },
                    r0,
                )),
                Some((
                    RegionPlanCandidate {
                        this_region: 1,
                        row_increasing: false,
                        left_to_right0: false,
                        above: AdjacentRegion::Regular(vec![2]),
                        below: AdjacentRegion::None,
                    },
                    r1,
                )),
                Some((RegionPlanCandidate::blank(2, true, true), r2)),
            ],
            &[0],
        );

        let pitch = 0.27;
        let stitch_plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.), 0.);

        let param = CanyonParams {
            scale_x: pitch,
            scale_y: stitch_plan.pitch,
            run_quantum: 4.0,
        };

        assert_eq!(plan.len(), 1);

        let node = plan[0].stitch(CanyonGeometryPlus::None, &stitch_plan, &param);

        println!("node = {:#?}", node);

        if let StitchTreeNode::SubRegion(tag0, tree0) = &node {
            assert_eq!(*tag0, 0);

            if let StitchTreeNode::SubRegion(tag1, tree1) = &tree0.nodes[0] {
                assert_eq!(*tag1, 1);
                if let StitchTreeNode::SubRegion(tag2, _tree2) = &tree1.nodes[3] {
                    assert_eq!(*tag2, 2);
                }
            } else {
                panic!("was not a SubRegion");
            }
        } else {
            panic!("was not a SubRegion");
        }

        for xy in node.into_point_list() {
            es.stitch(xy)?;
        }

        Ok(())
    }

    #[test]
    fn test_unconnected_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 14, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let neighbors = ctx.neighbors_of(&Node::A(
            vec![0],
            vec![Some(RegionPlanCandidate::blank(0, true, true)), None],
        ));

        assert_eq!(neighbors.len(), 4);

        let solution = ctx.astar();

        if let Some((seq, cost)) = solution {
            let plan = seq.last().unwrap();

            println!("optimized {:#?}", plan);

            assert_approx_eq!(cost.val(), 0.5);

            if let Node::A(roots, _bruh) = plan {
                assert_eq!(roots.len(), 2);
            } else {
                panic!("what, no Node::A?")
            }
        } else {
            panic!("did not find a solution");
        }
    }

    #[test]
    fn test_sliver_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 11)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 11, 21)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let plans = vec![
            Some(RegionPlanCandidate::blank(0, true, true)),
            Some(RegionPlanCandidate {
                this_region: 1,
                row_increasing: true,
                left_to_right0: true,
                above: AdjacentRegion::Regular(vec![0, 2]),
                below: AdjacentRegion::None,
            }),
            Some(RegionPlanCandidate::blank(2, false, true)),
        ];
        let (cost, end_xy) = ctx.cost_for_one(1, CanyonGeometryPlus::None, &plans);
        assert_xy_eq!(end_xy, 1.0, -1.0);

        println!("cost {:#?}", cost);

        let cost: f32 = cost.into();
        assert_approx_eq!(cost, 2.0);

        let mut x: Vec<Option<(RegionPlanCandidate, FloodStitchRegion)>> =
            zip_weirdly(&ctx.regions, plans);

        let stitch_plan = convert(&mut x, &[1]);
        println!("stitch plan {:#?}", stitch_plan);
    }

    #[test]
    fn test_sliver_neighbor_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 11)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 11, 21)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let node1 = vec![
            None,
            Some(RegionPlanCandidate {
                this_region: 1,
                row_increasing: true,
                left_to_right0: true,
                above: AdjacentRegion::None,
                below: AdjacentRegion::None,
            }),
            None,
        ];

        let neighbors = ctx.neighbors_of(&Node::A(vec![1], node1));

        let mut mask = 0;

        for (n2, _c2) in neighbors {
            if let Node::A(roots, node2) = n2 {
                assert_eq!(roots, vec![1]);
                assert_eq!(node2[1].as_ref().unwrap().below, AdjacentRegion::None);

                for n3 in node2 {
                    if let Some(candidate) = n3 {
                        mask |= 1 << candidate.this_region;
                    }
                }
            } else {
                panic!("not Node::A")
            }
        }

        assert_eq!(mask, 7); // all the regions were detected as connecting to 1
    }

    #[test]
    fn test_sliver_sliver_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 50, 0, 4)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 4, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(20, 50, 4, 5)),
            FloodStitchRegion::new(&rectangular_pixel_run(20, 30, 5, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(40, 50, 5, 10)),
        ];

        //let ctx = SearchContext::for_testing(regions);

        let mut x = zip_weirdly(
            &regions,
            vec![
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: false,
                    left_to_right0: true,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::FirstUncracked(vec![2, 1]),
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
                Some(RegionPlanCandidate {
                    this_region: 2,
                    row_increasing: false,
                    left_to_right0: true,
                    above: AdjacentRegion::Regular(vec![3, 4]),
                    below: AdjacentRegion::None,
                }),
                Some(RegionPlanCandidate::blank(3, false, false)),
                Some(RegionPlanCandidate::blank(4, false, false)),
            ],
        );

        let stitch_plans = convert(&mut x, &[0]);

        let pitch = 0.27;
        let pattern = tatami4(pitch);
        let params = CanyonParams {
            scale_x: pitch,
            scale_y: pitch,
            run_quantum: 4.0,
        };

        for (i, stitch_plan) in stitch_plans.iter().enumerate() {
            let node = stitch_plan.stitch(CanyonGeometryPlus::None, &pattern, &params);
            println!("contiguous #{} {:#?}", i, node);
        }
    }

    #[test]
    fn test_problem_1() {
        let regions = vec![
            FloodStitchRegion {
                min_row: 150,
                row_count: 19,
                x_spans: vec![
                    (183, 187),
                    (176, 193),
                    (173, 196),
                    (170, 199),
                    (169, 201),
                    (167, 202),
                    (166, 204),
                    (164, 205),
                    (163, 207),
                    (162, 208),
                    (160, 209),
                    (159, 211),
                    (158, 211),
                    (158, 212),
                    (157, 213),
                    (156, 213),
                    (155, 214),
                    (155, 215),
                    (154, 215),
                ],
            },
            FloodStitchRegion {
                min_row: 169,
                row_count: 37,
                x_spans: vec![
                    (153, 180),
                    (153, 177),
                    (152, 176),
                    (151, 174),
                    (151, 173),
                    (151, 171),
                    (150, 171),
                    (150, 170),
                    (150, 169),
                    (149, 169),
                    (149, 168),
                    (149, 167),
                    (149, 167),
                    (149, 167),
                    (149, 166),
                    (149, 166),
                    (148, 166),
                    (148, 166),
                    (148, 166),
                    (148, 166),
                    (148, 166),
                    (149, 166),
                    (149, 167),
                    (149, 167),
                    (149, 167),
                    (149, 168),
                    (149, 168),
                    (150, 169),
                    (150, 170),
                    (150, 170),
                    (151, 171),
                    (151, 172),
                    (151, 173),
                    (152, 175),
                    (152, 176),
                    (153, 178),
                    (154, 183),
                ],
            },
            FloodStitchRegion {
                min_row: 206,
                row_count: 18,
                x_spans: vec![
                    (154, 215),
                    (155, 214),
                    (156, 214),
                    (156, 213),
                    (157, 212),
                    (158, 212),
                    (159, 211),
                    (159, 210),
                    (161, 209),
                    (162, 207),
                    (164, 206),
                    (165, 204),
                    (167, 203),
                    (168, 201),
                    (170, 200),
                    (171, 198),
                    (175, 195),
                    (178, 192),
                ],
            },
            FloodStitchRegion {
                min_row: 169,
                row_count: 37,
                x_spans: vec![
                    (189, 216),
                    (192, 217),
                    (194, 217),
                    (195, 218),
                    (197, 219),
                    (198, 219),
                    (199, 219),
                    (200, 219),
                    (200, 220),
                    (201, 220),
                    (202, 220),
                    (202, 221),
                    (203, 221),
                    (203, 221),
                    (203, 221),
                    (203, 221),
                    (203, 221),
                    (204, 221),
                    (204, 221),
                    (204, 221),
                    (203, 221),
                    (203, 221),
                    (203, 221),
                    (203, 221),
                    (203, 221),
                    (202, 221),
                    (201, 220),
                    (201, 220),
                    (200, 220),
                    (199, 219),
                    (199, 219),
                    (198, 219),
                    (196, 218),
                    (195, 218),
                    (193, 217),
                    (192, 216),
                    (187, 216),
                ],
            },
        ];

        let ctx = SearchContext::for_testing(regions);

        let (mut nodes, _cost) = ctx.astar().unwrap();

        let win = nodes.pop().unwrap();

        let scale_x = 0.27;
        let scale_y = 0.27;
        let stitch_fill_plan: StitchFillPlan = tatami4(scale_y);

        match win {
            Node::A(roots, plans) => {
                // println!("candidates {:#?}", &plans);
                let mut tmp = zip_weirdly(&ctx.regions, plans);
                let answer = convert(&mut tmp, &roots);

                // println!("plan2s {:#?}", answer);

                assert_eq!(1, answer.len());

                let plan = &answer[0];

                let node = plan.stitch(
                    CanyonGeometryPlus::None,
                    &stitch_fill_plan,
                    &CanyonParams {
                        scale_x,
                        scale_y,
                        run_quantum: 4.0,
                    },
                );
                println!(" stitches {:#?}", node);

                match node {
                    StitchTreeNode::SubRegion(root, tree) => {
                        assert_eq!(3, root);
                        //assert_eq!(6, tree.nodes.len());
                        let tail = tree.nodes.last().unwrap();

                        match tail {
                            StitchTreeNode::SubRegion(root2, _tree2) => {
                                assert_eq!(2, *root2);
                            }
                            _ => {
                                println!("BAD stitch tree tail is {:#?}", tail);
                                panic!("should have been a SubRegion")
                            }
                        }
                    }
                    _ => panic!("should have been a SubRegion"),
                }
            }
            _ => panic!("stitch optimize result is void?"),
        };
    }
}
