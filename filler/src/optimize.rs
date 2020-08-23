use canyon_navigator::{CanyonGeometryPlus, CanyonParams};
use cracked_row::{CrackDirection, CrackedRowBuilder};
use flood_fill::{FloodStitchRegion, L2};
use flood_stitch_plan::touching;
use pathfinding::directed::astar::astar;
use pathfinding::num_traits::Zero;
use std::cmp::Ordering;
use std::fmt::Write;
use svg_diag::SVGCanyonDiagram;
use Narrator;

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
    A(usize, Vec<Option<RegionPlanCandidate>>),
}

//

#[derive(Eq, Hash, PartialEq, Clone, Debug)]
struct RegionPlanCandidate {
    this_region: usize,
    row_increasing: bool,
    left_to_right0: bool,
    above: Vec<usize>,
    below: Vec<usize>,
}

impl RegionPlanCandidate {
    fn blank(idx: usize, row_increasing: bool, l2r: bool) -> RegionPlanCandidate {
        RegionPlanCandidate {
            this_region: idx,
            row_increasing,
            left_to_right0: l2r,
            above: vec![],
            below: vec![],
        }
    }

    fn left_to_right_for_row(&self, subrow: usize) -> bool {
        ((subrow % 2 == 0) == self.row_increasing) == self.left_to_right0
    }
}

//

#[derive(Debug)]
enum PlanCostLog {
    Canyon(f32),
    CrackSum(f32),
}

impl Into<f32> for &PlanCostLog {
    fn into(self) -> f32 {
        match self {
            PlanCostLog::Canyon(val) | PlanCostLog::CrackSum(val) => *val,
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
    pub above: Vec<FloodStitchPlan2>, // the stuff to stitch after we stitch our core, or maybe before if we're reversed.
    pub below: Vec<FloodStitchPlan2>, // the stuff to stitch before we stitch our core
}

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

fn region_plan_candidates(idx: usize) -> [RegionPlanCandidate; 4] {
    [
        RegionPlanCandidate::blank(idx, false, false),
        RegionPlanCandidate::blank(idx, false, true),
        RegionPlanCandidate::blank(idx, true, false),
        RegionPlanCandidate::blank(idx, true, true),
    ]
}

/// returns `(col,row)` for the exit point of the specified subrow of the stitch region.
fn region_exit_col_row(
    plan: &RegionPlanCandidate,
    region: &FloodStitchRegion,
    subrow: usize,
) -> (i32, i32) {
    let x_span = region.x_spans[subrow];
    let x = if plan.left_to_right_for_row(subrow) {
        x_span.1
    } else {
        x_span.0
    };
    (x, region.min_row + subrow as i32)
}

//

struct SearchContext {
    regions: Vec<FloodStitchRegion>,
    params: CanyonParams,
}

impl SearchContext {
    fn for_testing(regions: Vec<FloodStitchRegion>) -> SearchContext {
        SearchContext {
            regions,
            params: CanyonParams {
                scale_x: 0.1,
                scale_y: 0.1,
                run_quantum: 0.4,
            },
        }
    }

    fn neighbors_of(&self, node: &Node) -> Vec<(Node, Cost)> {
        //println!("neighbors_of() {{");
        let rval = match node {
            Node::Void => {
                let mut rval: Vec<(Node, Cost)> = Vec::with_capacity(self.regions.len() * 4);

                for region in 0..self.regions.len() {
                    for row_increasing in [false, true].iter() {
                        for l2r in [false, true].iter() {
                            let plans: Vec<Option<RegionPlanCandidate>> =
                                first_neighbor(region, self.regions.len(), *row_increasing, *l2r);
                            rval.push((Node::A(region, plans), Cost::zero()));
                        }
                    }
                }
                rval
            }
            Node::A(root_index, things) => {
                let mut rval: Vec<(Node, Cost)> = Vec::new();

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
                                    self.maybe_add_below(
                                        root_index,
                                        things,
                                        region,
                                        other_idx,
                                        |nc| rval.push(nc),
                                    )
                                } else if touching(other, &curr) {
                                    // println!("above");
                                    self.maybe_add_above(
                                        root_index,
                                        things,
                                        region,
                                        other_idx,
                                        |nc| rval.push(nc),
                                    )
                                } else {
                                    // println!("no");
                                }
                            }
                        }
                    }
                }

                rval
            }
        };
        if false {
            println!("}}");
        }
        rval
    }

    fn maybe_add_below<F>(
        &self,
        root_index: &usize,
        things: &[Option<RegionPlanCandidate>],
        region: usize,
        other_idx: usize,
        mut sink: F,
    ) where
        F: FnMut((Node, Cost)),
    {
        for other_candidate in region_plan_candidates(other_idx).iter() {
            println!(
                "candidate.row_increasing={}",
                other_candidate.row_increasing
            );
            let parent = things[region].as_ref().unwrap();
            println!("parent.row_increasing={}", parent.row_increasing);

            let already_tail_escape = if let Some(&last_idx_below) = parent.below.last() {
                let last_below: &RegionPlanCandidate = things[last_idx_below].as_ref().unwrap();
                println!("last_below.row_increasing={}", last_below.row_increasing);
                last_below.row_increasing
            } else {
                false
            };

            let impossible = already_tail_escape
                || (
                    other_candidate.row_increasing && !parent.row_increasing
                    // if parent is row decreasing, below gets stitched before core, so can't be a tail escape
                );
            println!(
                "forbid_tail_escape={} = {} || ({} && !{})",
                impossible,
                already_tail_escape,
                other_candidate.row_increasing,
                parent.row_increasing
            );
            if !impossible {
                let mut tmp = Vec::from(things); //things.clone();
                tmp[other_idx] = Some(other_candidate.clone());
                let parent = tmp[region].as_mut().unwrap();
                // XXX what if multiple regions stitch out instead of the final one stitching out?
                parent.below.push(other_idx);

                let cost_orig = self.cost_for(*root_index, CanyonGeometryPlus::None, &things);
                let cost_new = self.cost_for(*root_index, CanyonGeometryPlus::None, &tmp);
                let cost = (cost_new - cost_orig).into();
                sink((Node::A(*root_index, tmp), cost));
            }
        }
    }

    fn maybe_add_above<F>(
        &self,
        root_index: &usize,
        things: &[Option<RegionPlanCandidate>],
        region: usize,
        other_idx: usize,
        mut sink: F,
    ) where
        F: FnMut((Node, Cost)),
    {
        for other_candidate in region_plan_candidates(other_idx).iter() {
            let parent = things[region].as_ref().unwrap();

            let already_tail_escape = if let Some(&last_idx_above) = parent.above.last() {
                let last_above: &RegionPlanCandidate = things[last_idx_above].as_ref().unwrap();
                println!("last_above.row_increasing={}", last_above.row_increasing);
                !last_above.row_increasing
            } else {
                false
            };

            let impossible =
                already_tail_escape || (!other_candidate.row_increasing && parent.row_increasing);

            if !impossible {
                let mut tmp = Vec::from(things); //things.clone();
                tmp[other_idx] = Some(other_candidate.clone());
                let parent = tmp[region].as_mut().unwrap();
                // XXX what if multiple regions stitch out instead of the final one stitching out?
                parent.above.push(other_idx);

                let cost_orig = self.cost_for(*root_index, CanyonGeometryPlus::None, &things);
                let cost_new = self.cost_for(*root_index, CanyonGeometryPlus::None, &tmp);
                let cost = (cost_new - cost_orig).into();
                sink((Node::A(*root_index, tmp), cost));
            }
        }
    }

    fn finished(&self, node: &Node) -> bool {
        match node {
            Node::A(_, regions) => {
                let unfinished = regions.iter().any(|r| r.is_none());
                !unfinished
            }
            Node::Void => self.regions.is_empty(),
        }
    }

    fn cost_for(
        &self,
        start_index: usize,
        mut canyon_pre: CanyonGeometryPlus,
        regions: &[Option<RegionPlanCandidate>],
    ) -> f32 {
        let curr_region = &self.regions[start_index];

        let curr_plan = regions[start_index].as_ref().unwrap();

        let narrator = &mut Narrator::stdout();
        let mut diag = SVGCanyonDiagram::none();
        if curr_plan.row_increasing {
            canyon_pre = canyon_pre.combine_canyon_prelude_forward(
                narrator,
                curr_region,
                curr_plan.row_increasing,
                curr_plan.left_to_right0,
            )
        } else {
            canyon_pre = canyon_pre.combine_canyon_prelude_backward(
                narrator,
                curr_region,
                curr_plan.row_increasing,
                curr_plan.left_to_right0,
            )
        }

        let mut cost_log = Vec::new();

        cost_log.push(Self::cost_for_canyon(
            &canyon_pre,
            narrator,
            &mut diag,
            &self.params,
        ));

        cost_log.push(self.cost_for_cracks(
            &curr_plan.above,
            curr_plan.left_to_right_for_row(0),
            curr_region.x_spans[0],
            &regions,
            |ctx, plan| {
                let region = &ctx.regions[plan.this_region];
                region_exit_col_row(plan, region, region.row_count - 1)
            },
            false,
            true,
        ));

        {
            let r9 = curr_region.row_count - 1;
            cost_log.push(self.cost_for_cracks(
                &curr_plan.below,
                curr_plan.left_to_right_for_row(r9),
                curr_region.x_spans[r9],
                &regions,
                |ctx, plan| {
                    let region = &ctx.regions[plan.this_region];
                    region_exit_col_row(plan, region, 0)
                },
                true,
                false,
            ));
        }

        //canyon_pre.combine

        // costs:
        // canyon stitch
        // crack backtrack
        // crack forward track (stitches needed to go from the region exit to the crack location on the parent
        // backstitch (satin push)

        println!("cost = sum( {:?} )", cost_log);

        cost_log.iter().map(|x| -> f32 { x.into() }).sum()
    }

    fn cost_for_canyon(
        canyon_pre: &CanyonGeometryPlus,
        narrator: &mut Narrator,
        diag: &mut SVGCanyonDiagram,
        params: &CanyonParams,
    ) -> PlanCostLog {
        let cost = match canyon_pre {
            CanyonGeometryPlus::None => 0.0,
            CanyonGeometryPlus::Start(_) => unimplemented!(),
            CanyonGeometryPlus::Complex(start_xy, geom) => {
                let node = params.calculate_run(*start_xy, geom, narrator, diag);
                let stitches = node.into_point_list();
                let stitches = Self::first_list_and_last(
                    *start_xy,
                    stitches,
                    geom.first_stitch_point(|row| params.y_for_row(row), params.scale_x),
                );
                println!("stitches = {:?}", stitches);
                Self::cost_for_stitches(&stitches)
            }
        };
        PlanCostLog::Canyon(cost)
    }

    /// # Arguments
    ///
    /// * `others` - the region indices for the regions that will cause the stitch row to crack
    /// * `left_to_right` - is this crack row stitched left-to-right?
    /// * `x_span` - a tuple (start_col , end_col) for the current stitch row that is being cracked
    /// * `exit_point_for` - a function to compute the crack point for the region; probably defective XXX remove me
    /// * `tops` - is this crack on the top of the other region?
    /// * `backstitch_row_increasing` - what value of row_increasing for the other region represents a backstitch (as opposed to a tail escape)
    fn cost_for_cracks<E>(
        &self,
        others: &[usize],
        left_to_right: bool,
        x_span: (i32, i32),
        plans: &[Option<RegionPlanCandidate>],
        exit_point_for: E,
        tops: bool,
        backstitch_row_increasing: bool,
    ) -> PlanCostLog
    where
        E: Fn(&SearchContext, &RegionPlanCandidate) -> (i32, i32),
    {
        // println!("cost_for_cracks() {{");

        let cracks = self.cracks_for(others, plans, tops, backstitch_row_increasing);

        let mut msg = String::from("(");
        let (start_col, end_col) = if left_to_right {
            x_span
        } else {
            (x_span.1, x_span.0)
        };

        let mut x_cursor = self.params.x_for_col(start_col);
        let scale_x = self.params.scale_x;
        let dc2dx = |dc: i32| -> f32 { dc as f32 * scale_x };
        let mut sum: f32 = 0.0;
        for ((x, _dir), plan2) in &cracks.cracks {
            let other_idx = plan2.this_region;
            let other_plan = &plans[other_idx].as_ref().unwrap();

            let row = {
                let other_region = &self.regions[other_idx];
                if tops {
                    other_region.min_row - 1
                } else {
                    other_region.min_row + other_region.row_count as i32
                }
            };
            let d2 = self.cost_for(
                other_idx,
                CanyonGeometryPlus::Start((*x, self.params.y_for_row(row))),
                plans,
            );
            write!(msg, "cyn{}+", d2).unwrap();
            sum += d2;

            let d1 = if true {
                (x - x_cursor).abs()
            } else {
                let (col, _row) = exit_point_for(self, other_plan);
                // println!("r{} exit = {},{}", other_idx, col, row);
                (self.params.x_for_col(col) - x_cursor).abs()
            };
            write!(msg, "k{} + ", d1).unwrap();
            sum += d1 as f32;
            x_cursor = *x;
        }
        let d1 = (self.params.x_for_col(end_col) - x_cursor).abs();
        write!(msg, "{}", d1).unwrap();
        sum += d1 as f32;

        let d1 = dc2dx(x_span.1 - x_span.0);
        write!(msg, " - {} ) ", d1).unwrap();
        sum -= d1 as f32;

        if false {
            let mut x_report = format!("columns for crack estimate {}", start_col);
            for ((_x, _dir), plan2) in cracks.cracks {
                let other_idx = plan2.this_region;
                let other_plan = &plans[other_idx].as_ref().unwrap();
                let (col, row) = exit_point_for(self, other_plan);
                write!(x_report, ", r{}={}", other_idx, col).unwrap();
            }
            write!(x_report, ", {}", end_col).unwrap();
            println!("{}", x_report);
        }

        // println!("{}\n}}", msg);

        PlanCostLog::CrackSum(sum)
    }

    fn first_list_and_last<T>(first: T, mut list: Vec<T>, last: T) -> Vec<T> {
        list.insert(0, first);
        list.push(last);
        list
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

    fn cracks_for(
        &self,
        others: &[usize],
        plans: &[Option<RegionPlanCandidate>],
        tops: bool,
        backstitch_row_increasing: bool,
    ) -> CrackedRowBuilder<RegionPlanCandidate> {
        let cracks = others
            .iter()
            .map(|&other_idx| {
                let other_region = &self.regions[other_idx];
                let other_plan = plans[other_idx].as_ref().unwrap();
                let exit = backstitch_row_increasing == other_plan.row_increasing;
                let subrow = if tops == exit {
                    0
                } else {
                    other_region.row_count - 1
                };
                let l2r = other_plan.left_to_right_for_row(subrow);
                let x_spans = other_region.x_spans[subrow];
                let col = if l2r { x_spans.1 } else { x_spans.0 };
                let exit_x = self.params.x_for_col(col);
                let dir = if l2r {
                    CrackDirection::OrLesser
                } else {
                    CrackDirection::OrGreater
                };
                ((exit_x as f32, dir), other_plan.clone())
            })
            .collect();

        CrackedRowBuilder { cracks }
    }
}

pub fn optimize_stitches(regions: Vec<FloodStitchRegion>) -> FloodStitchPlan2 {
    let ctx = SearchContext::for_testing(regions);

    let x = astar(
        &Node::Void,
        |n| ctx.neighbors_of(n),
        |_| 0.0.into(),
        |n| ctx.finished(n),
    );

    let (mut nodes, x) = x.unwrap();
    println!("{:?}", x.val());
    let win = nodes.pop().unwrap();

    match win {
        Node::A(root_idx, plans) => {
            let mut tmp: Vec<Option<(RegionPlanCandidate, FloodStitchRegion)>> = plans
                .into_iter()
                .map(|o| o.unwrap())
                .zip(ctx.regions.iter().cloned())
                .map(Some)
                .collect();
            convert(&mut tmp, root_idx)
        }
        _ => panic!("stitch optimize result is void ?"),
    }
}

fn convert(
    plan: &mut Vec<Option<(RegionPlanCandidate, FloodStitchRegion)>>,
    root_index: usize,
) -> FloodStitchPlan2 {
    let (rpc, region) = plan[root_index]
        .take()
        .unwrap_or_else(|| panic!("did region {} get converted already?", root_index));

    let above = rpc.above.iter().map(|idx| convert(plan, *idx)).collect();
    let below = rpc.below.iter().map(|idx| convert(plan, *idx)).collect();

    FloodStitchPlan2 {
        tag: root_index,
        region,
        row0_left_to_right: rpc.left_to_right0,
        row_increasing: rpc.row_increasing,
        above,
        below,
    }
}

#[cfg(test)]
mod test {
    use assert_approx_eq::assert_approx_eq;
    use canyon_navigator::CanyonGeometryPlus;
    use flood_fill::test::rectangular_pixel_run;
    use flood_fill::FloodStitchRegion;
    use optimize::{optimize_stitches, Cost, Node, RegionPlanCandidate, SearchContext};

    #[test]
    fn test1() {
        let regions = vec![FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10))];

        let x = optimize_stitches(regions);
        println!("{:#?}", x);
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

    #[test]
    fn test_cost_1() {
        let regions = vec![FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10))];

        let ctx = SearchContext::for_testing(regions);

        let plans = vec![Some(RegionPlanCandidate::blank(0, true, true))];
        {
            let cost = ctx.cost_for(0, CanyonGeometryPlus::None, &plans);
            assert_eq!(cost, 0.0);
        }

        {
            let cost = ctx.cost_for(0, CanyonGeometryPlus::Start((0.5, 1.0)), &plans);
            assert_approx_eq!(cost, 125.0f32.sqrt() * 0.1);
        }

        {
            let cost = ctx.cost_for(0, CanyonGeometryPlus::Start((0.0, -0.1)), &plans);
            assert_eq!(cost, 0.1);
        }
    }

    #[test]
    fn test_cost_2() {
        let regions = vec![FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10))];

        let ctx = SearchContext::for_testing(regions);

        let plans = vec![Some(RegionPlanCandidate::blank(0, false, true))];
        {
            let cost = ctx.cost_for(0, CanyonGeometryPlus::None, &plans);
            assert_eq!(cost, 0.0);
        }

        {
            let cost = ctx.cost_for(0, CanyonGeometryPlus::Start((0.5, 0.1)), &plans);
            assert_approx_eq!(cost, 125.0f32.sqrt() * 0.1);
        }

        {
            let cost = ctx.cost_for(0, CanyonGeometryPlus::Start((0.0, -1.0)), &plans);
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
                Node::Void => assert!(false, "dammit"),
                Node::A(_, plans) => {
                    let row_increasing = plans[region_index].as_ref().unwrap().row_increasing;
                    assert_eq!(row_increasing, expected_row_increasing);
                }
            }
        }
    }

    fn assert_region_both_directions(neighbors: &[(Node, Cost)], region_index: usize) {
        let mut mask = 0;
        for (candidate, _cost) in neighbors {
            match candidate {
                Node::Void => assert!(false, "dammit"),
                Node::A(_, plans) => {
                    let row_increasing = plans[region_index].as_ref().unwrap().row_increasing;
                    mask |= if row_increasing { 1 } else { 2 };
                    //assert_eq!(row_increasing, false);
                }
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
            0,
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
            1,
            vec![None, Some(RegionPlanCandidate::blank(1, false, true))],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 4);

        assert_region_both_directions(&neighbors, 0);

        let mut mask = 0;
        for (candidate, _cost) in neighbors {
            match candidate {
                Node::Void => assert!(false, "dammit"),
                Node::A(_, plans) => {
                    let row_increasing = plans[0].as_ref().unwrap().row_increasing;
                    mask |= if row_increasing { 1 } else { 2 };
                }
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
            0,
            vec![Some(RegionPlanCandidate::blank(0, false, true)), None],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 2);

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
            1,
            vec![None, Some(RegionPlanCandidate::blank(1, true, true))],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 2);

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
            0,
            vec![
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: vec![],
                    below: vec![1],
                }),
                Some(RegionPlanCandidate::blank(1, true, true)),
                None,
            ],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 0);

        assert_region_row_direction(&neighbors, 1, false)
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
            0,
            vec![
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: vec![],
                    below: vec![1],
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
            0,
            vec![
                Some(RegionPlanCandidate::blank(0, false, true)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: true,
                    above: vec![0],
                    below: vec![],
                }),
                None,
            ],
        );
        let neighbors = ctx.neighbors_of(&node1);

        assert_eq!(neighbors.len(), 0);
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
            0,
            vec![
                Some(RegionPlanCandidate::blank(0, true, true)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: true,
                    above: vec![0],
                    below: vec![],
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

        let cost = ctx.cost_for(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: vec![],
                    below: vec![1],
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
            ],
        );

        assert_eq!(cost, 1.0)
    }

    #[test]
    fn test_crack_cost_2() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cost = ctx.cost_for(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: vec![],
                    below: vec![1],
                }),
                Some(RegionPlanCandidate::blank(1, false, false)),
            ],
        );

        assert_approx_eq!(cost, 1.0 + 1.0)
    }

    #[test]
    fn test_crack_cost_3() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cost = ctx.cost_for(
            1,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: vec![],
                    below: vec![],
                }),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: true,
                    above: vec![0],
                    below: vec![],
                }),
            ],
        );

        assert_eq!(cost, 1.0)
    }

    #[test]
    fn test_crack_cost_4() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(5, 15, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cost = ctx.cost_for(
            1,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: vec![],
                    below: vec![],
                }),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: true,
                    above: vec![0],
                    below: vec![],
                }),
            ],
        );

        assert_eq!(cost, 2.0)
    }

    #[test]
    fn test_cracks_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &[1],
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: vec![],
                    below: vec![1],
                }),
                Some(RegionPlanCandidate::blank(1, false, false)),
            ],
            true,
            false,
        );

        assert_eq!(cracks.cracks.len(), 1);
        assert_approx_eq!((cracks.cracks[0].0).0, 1.0);
    }

    #[test]
    fn test_cracks_2() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &[1],
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: vec![],
                    below: vec![1],
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
            ],
            true,
            false,
        );

        assert_eq!(cracks.cracks.len(), 1);
        assert_approx_eq!((cracks.cracks[0].0).0, 0.0);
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
            &[1],
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: vec![],
                    below: vec![1],
                }),
                Some(RegionPlanCandidate::blank(1, true, false)),
            ],
            true,
            false,
        );

        assert_eq!(cracks.cracks.len(), 1);
        assert_approx_eq!((cracks.cracks[0].0).0, 1.0);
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
            &[1],
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: vec![],
                    below: vec![1],
                }),
                Some(RegionPlanCandidate::blank(1, true, true)),
            ],
            true,
            false,
        );

        assert_eq!(cracks.cracks.len(), 1);
        assert_approx_eq!((cracks.cracks[0].0).0, 0.0);
    }

    #[test]
    fn test_cracks_5() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &[0],
            &[
                Some(RegionPlanCandidate::blank(0, true, true)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: false,
                    above: vec![0],
                    below: vec![],
                }),
            ],
            false,
            true,
        );

        assert_eq!(cracks.cracks.len(), 1);
        assert_approx_eq!((cracks.cracks[0].0).0, 0.0);
    }

    #[test]
    fn test_cracks_6() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &[0],
            &[
                Some(RegionPlanCandidate::blank(0, true, false)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: false,
                    above: vec![0],
                    below: vec![],
                }),
            ],
            false,
            true,
        );

        assert_eq!(cracks.cracks.len(), 1);
        assert_approx_eq!((cracks.cracks[0].0).0, 1.0);
    }

    #[test]
    fn test_cracks_7() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &[0],
            &[
                Some(RegionPlanCandidate::blank(0, false, true)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: false,
                    above: vec![0],
                    below: vec![],
                }),
            ],
            false,
            true,
        );

        assert_eq!(cracks.cracks.len(), 1);
        assert_approx_eq!((cracks.cracks[0].0).0, 0.0);
    }

    #[test]
    fn test_cracks_8() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cracks = ctx.cracks_for(
            &[0],
            &[
                Some(RegionPlanCandidate::blank(0, false, false)),
                Some(RegionPlanCandidate {
                    this_region: 1,
                    row_increasing: false,
                    left_to_right0: false,
                    above: vec![0],
                    below: vec![],
                }),
            ],
            false,
            true,
        );

        assert_eq!(cracks.cracks.len(), 1);
        assert_approx_eq!((cracks.cracks[0].0).0, 1.0);
    }

    #[test]
    fn test_escape_cost_1() {
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 0, 10)),
            FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20)),
        ];

        let ctx = SearchContext::for_testing(regions);

        let cost = ctx.cost_for(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: vec![],
                    below: vec![1],
                }),
                Some(RegionPlanCandidate::blank(1, true, false)),
            ],
        );

        assert_approx_eq!(cost, 0.1);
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

        let c1 = ctx.cost_for(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: true,
                    above: vec![],
                    below: vec![1, 2],
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
                Some(RegionPlanCandidate::blank(2, false, false)),
            ],
        );

        println!("\n\n#\n#\n#\n\n\n");
        let c2 = ctx.cost_for(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: vec![],
                    below: vec![1, 2],
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
                Some(RegionPlanCandidate::blank(2, false, false)),
            ],
        );
        println!("\n\n#\n#\n#\n\n\n");

        let c3 = ctx.cost_for(
            0,
            CanyonGeometryPlus::None,
            &[
                Some(RegionPlanCandidate {
                    this_region: 0,
                    row_increasing: true,
                    left_to_right0: false,
                    above: vec![],
                    below: vec![2, 1],
                }),
                Some(RegionPlanCandidate::blank(1, false, true)),
                Some(RegionPlanCandidate::blank(2, false, false)),
            ],
        );

        println!("\n\n#\n#\n#\n\n\n");

        println!("costs {} , {} , {}", c1, c2, c3);
    }
}
