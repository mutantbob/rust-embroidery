use crate::canyon_navigator::{calculate_run, CanyonGeometryPlus};
use crate::canyon_params::CanyonParams;
use crate::cracked_row::{index_to_crack, CrackDirection};
use crate::flood_fill::FloodStitchRegion;
use crate::flood_stitch_plan::{StitchTree, StitchTreeNode};
use crate::optimize::search_context::SearchContext;
use crate::optimize::AdjacentRegion::Regular;
use crate::svg_diag::SVGCanyonDiagram;
use crate::{Narrator, StitchFillPlan};
use pathfinding::num_traits::Zero;
use std::cmp::Ordering;
use std::fmt::{Debug, Display, Formatter};
use std::hash::{Hash, Hasher};
use std::ops::Index;

pub mod dual_key_hash_map;
pub mod search_context;

//

/// Since rust *really* doesn't want you to treat f32 as Eq,
/// I must engage in some unsightly shenanigans
#[derive(Eq, Clone, Copy)]
pub struct Cost {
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

    pub fn val(&self) -> f32 {
        let ptr = &self.really_a_float as *const i32;
        let ptr = ptr as *const f32;
        unsafe { *ptr }
    }
}

impl Ord for Cost {
    fn cmp(&self, other: &Self) -> Ordering {
        self.partial_cmp(other).unwrap()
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

impl Display for Cost {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        writeln!(f, "Cost {{ {} ( {} ) }}", self.val(), self.really_a_float)
    }
}

impl Debug for Cost {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        f.debug_struct("Cost")
            .field("really_a_float", &self.really_a_float)
            .field("cost", &self.val())
            .finish()
    }
}

//

#[derive(Eq, Hash, PartialEq, Clone, Debug)]
pub enum Node {
    Void,
    // the first element is the index of the stitch root
    A(Vec<usize>, Vec<Option<RegionPlanCandidate>>),
    /// this represents a situation where a contiguous region was excluded due to a stitch-out condition,
    Illegal,
}

//

#[derive(Eq, Hash, PartialEq, Clone, Debug)]
pub struct RegionPlanCandidate {
    this_region: usize,
    row_increasing: bool,
    left_to_right0: bool,
    above: AdjacentRegion<usize>,
    below: AdjacentRegion<usize>,
    tail_escape_forbidden: bool,
    first_uncracked: bool,
}

pub fn left_to_right_for_row(subrow: usize, row_increasing: bool, left_to_right0: bool) -> bool {
    ((subrow % 2 == 0) == row_increasing) == left_to_right0
}

impl RegionPlanCandidate {
    pub fn blank(
        idx: usize,
        row_increasing: bool,
        left_to_right0: bool,
        tail_escape_forbidden: bool,
    ) -> RegionPlanCandidate {
        RegionPlanCandidate {
            this_region: idx,
            row_increasing,
            left_to_right0,
            above: AdjacentRegion::None,
            below: AdjacentRegion::None,
            tail_escape_forbidden,
            first_uncracked: false,
        }
    }

    pub fn with_first_uncracked(mut self) -> Self {
        self.first_uncracked = true;
        self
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

#[derive(Debug, Clone)]
pub enum PlanCostLog {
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
    /*    /// The first element of the vector does not participate in the cracking of the row of adjacent stitches.
        /// Instead it is stitched before any of the adjacent row.
        FirstUncracked(Vec<T>),
    */
    // The adjacent row of stitches will be cracked to accommodate these connected regions.
    Regular(Vec<T>),
}

impl<T: Eq> Eq for AdjacentRegion<T> {}

impl<T: PartialEq> PartialEq for AdjacentRegion<T> {
    fn eq(&self, other: &Self) -> bool {
        match self {
            AdjacentRegion::None => matches!(other, AdjacentRegion::None),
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
    fn possible_appends(&self, val: T) -> Vec<AdjacentRegion<T>> {
        match self {
            AdjacentRegion::None => {
                vec![Regular(vec![val])]
            }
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
            Regular(list) => AdjacentRegion::Regular(list.iter().map(f).collect()),
        }
    }

    fn last(&self) -> Option<&T> {
        match self {
            AdjacentRegion::None => None,
            Regular(list) => list.last(),
        }
    }

    fn len(&self) -> usize {
        match self {
            AdjacentRegion::None => 0,
            Regular(list) => list.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            AdjacentRegion::None => true,
            Regular(list) => list.is_empty(),
        }
    }

    pub fn iter(&'_ self) -> impl Iterator<Item = &'_ T> + '_ {
        self.as_slice().iter()
    }

    pub fn as_slice(&'_ self) -> &'_ [T] {
        match self {
            AdjacentRegion::None => <&[T]>::default(),
            Regular(regions) => regions,
        }
    }
}

impl<T> Index<usize> for AdjacentRegion<T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        &self.as_slice()[index]
    }
}

impl<'a, T> IntoIterator for &'a AdjacentRegion<T> {
    type Item = &'a T;
    type IntoIter = Box<dyn Iterator<Item = &'a T> + 'a>;

    fn into_iter(self) -> <Self as IntoIterator>::IntoIter {
        Box::new(self.iter())
    }
}

//

#[derive(Debug, Clone)]
pub struct FloodStitchPlan2 {
    pub tag: usize,               // just used in debugging
    pub row0_left_to_right: bool, // what direction would a forward stitch of region.min_row go?
    pub row_increasing: bool,
    pub region: FloodStitchRegion,
    pub above: AdjacentRegion<FloodStitchPlan2>, // the stuff to stitch after we stitch our core, or maybe before if we're reversed.
    pub below: AdjacentRegion<FloodStitchPlan2>, // the stuff to stitch before we stitch our core
    pub first_uncracked: bool,
}

impl FloodStitchPlan2 {
    pub fn stitch(
        &self,
        canyon_pre: CanyonGeometryPlus,
        plan: &StitchFillPlan,
        params: &CanyonParams,
    ) -> StitchTreeNode {
        let mut pieces: Vec<StitchTreeNode> = vec![];

        let mut narrator = Narrator::new(&format!("/tmp/narrator{}.txt", self.tag));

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
                    false,
                    self.first_uncracked,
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
                    true,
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
                    false,
                    self.first_uncracked,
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
                    true,
                    false,
                    CanyonGeometryPlus::None,
                    params,
                    plan,
                    &mut narrator,
                );
            }
        } else {
            let mut children = self.above.as_slice().to_vec();
            children.extend(self.below.as_slice().iter().cloned());
            children.sort_by(Self::sliver_child_comparator(self.region.min_row));
            println!("SORT ME");
            self.stitch_cracks(
                &mut pieces,
                &AdjacentRegion::Regular(children),
                self.region.min_row,
                true,
                true,
                self.first_uncracked,
                canyon_pre2,
                params,
                plan,
                &mut narrator,
            );
        }

        StitchTreeNode::SubRegion(self.tag, StitchTree { nodes: pieces })
    }

    pub fn sliver_child_comparator(
        parent_min_row: i32,
    ) -> impl Fn(&FloodStitchPlan2, &FloodStitchPlan2) -> Ordering {
        move |a, b| {
            let end_a = if a.is_tail_escape(parent_min_row) {
                a.first_stitch_col()
            } else {
                a.last_stitch_col()
            };
            let end_b = if b.is_tail_escape(parent_min_row) {
                b.first_stitch_col()
            } else {
                b.last_stitch_col()
            };

            end_a.cmp(&end_b)
        }
    }

    pub fn first_stitch_col(&self) -> i32 {
        let first_subrow = if self.row_increasing {
            0
        } else {
            self.region.row_count - 1
        };
        let left_to_right = self.row_left_to_right(first_subrow) == self.row_increasing;

        let span = self.region.x_spans[first_subrow];

        //println!("first_stitch_col; subrow {}; left_to_right {}; span {:?}", subrow, left_to_right, span);

        if left_to_right {
            span.0
        } else {
            span.1
        }
    }

    pub fn last_stitch_col(&self) -> i32 {
        let last_subrow = if self.row_increasing {
            self.region.row_count - 1
        } else {
            0
        };
        let left_to_right = self.row_left_to_right(last_subrow) == self.row_increasing;

        let span = self.region.x_spans[last_subrow];

        //println!("last_stitch_col; subrow {}; left_to_right {}; span {:?}", subrow, left_to_right, span);

        if left_to_right {
            span.1
        } else {
            span.0
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stitch_cracks(
        &self,
        sink: &mut Vec<StitchTreeNode>,
        children: &AdjacentRegion<FloodStitchPlan2>,
        world_row: i32,
        first_crack: bool,
        tail_escape_permitted: bool,
        first_uncrack: bool,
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
            /* FirstUncracked(cracks) => {
                if !first_crack {
                    panic!(
                        "invalid state: cracks are FirstUncracked, but this is not the first crack"
                    );
                }
                let (_x, _dir) = &cracks[0];
                sink.push(children[0].stitch(canyon_pre, stitch_plan, params));

                self.stitch_remaining_cracks(
                    sink,
                    &(children.as_slice()[1..]),
                    first_crack,
                    tail_escape_permitted,
                    params,
                    stitch_plan,
                    &mut first_row_points,
                    &cracks[1..],
                );
            }*/
            Regular(cracks) => {
                let start_idx = if first_uncrack && !cracks.is_empty() {
                    // rustify this a little better
                    if !first_crack {
                        panic!(
                            "invalid state: cracks are FirstUncracked, but this is not the first crack"
                        );
                    }
                    let (_x, _dir) = &cracks[0];
                    sink.push(children[0].stitch(canyon_pre, stitch_plan, params));
                    1
                } else {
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
                    0
                };

                self.stitch_remaining_cracks(
                    sink,
                    &children.as_slice()[start_idx..],
                    first_crack,
                    tail_escape_permitted,
                    params,
                    stitch_plan,
                    &mut first_row_points,
                    &cracks[start_idx..],
                )
            }
        }
    }

    fn stitch_remaining_cracks(
        &self,
        sink: &mut Vec<StitchTreeNode>,
        children: &[FloodStitchPlan2],
        first_crack: bool,
        tail_escape_permitted: bool,
        params: &CanyonParams,
        stitch_plan: &StitchFillPlan,
        first_row_points: &mut Vec<(f32, f32)>,
        cracks: &[(f32, CrackDirection)],
    ) {
        let mut prev_cursor = 0;

        let tail_escape = tail_escape_permitted
            && if let Some(last_child) = children.last() {
                last_child.is_tail_escape(self.region.min_row)
            } else {
                false
            };

        println!(
            "tail escape for r{} -> r {:?} = {}",
            self.tag,
            children.last().map(|r| r.tag),
            tail_escape
        );

        let normal_cracks = if tail_escape {
            cracks.split_last().unwrap().1
        } else {
            cracks
        };
        for (i, crack) in normal_cracks.iter().enumerate() {
            let plan2 = &children[i];
            let cursor = index_to_crack(first_row_points, *crack);
            let cursor = if cursor < 0 {
                panic!("negative?!")
            } else {
                cursor as usize
            };
            sink.push(StitchTreeNode::Plain(FloodStitchPlan2::stitch_subset(
                first_row_points,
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

        if tail_escape {
            let crack_tail = &first_row_points[prev_cursor..];
            sink.push(StitchTreeNode::Plain(Vec::from(crack_tail)));

            let last_crack = cracks.last().unwrap();
            let idx =
                index_to_crack(first_row_points, (last_crack.0, last_crack.1.flip())) as usize;


            let retro = first_row_points[idx..]
                .iter()
                .rev()
                .skip(1)
                .copied()
                .collect::<Vec<_>>();
            let entry = first_row_points[idx];
            sink.push(StitchTreeNode::Plain(retro));
            sink.push(children.last().unwrap().stitch(
                CanyonGeometryPlus::Start(entry),
                stitch_plan,
                params,
            ));
            //println!("tail escape results {:#?}", &sink);
        } else {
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

    pub fn is_tail_escape(&self, parent_min_row: i32) -> bool {
        if self.region.x_spans.len() <= 1 {
            // degenerate region, 1 stitch row
            let last_subregion = self.above.as_slice().last();
            match last_subregion {
                Some(last_subregion) => {
                    let last_subregion_above = last_subregion.region.min_row < self.region.min_row;
                    last_subregion_above != last_subregion.row_increasing
                }
                None => false,
            }
        } else {
            let parent_above = parent_min_row < self.region.min_row;

            let row_increasing = self.row_increasing;
            let final_subregions = if self.row_increasing {
                &self.below
            } else {
                &self.above
            };
            let last_subregion_row_increasing =
                final_subregions.as_slice().last().map(|r| r.row_increasing);

            (match last_subregion_row_increasing {
                None => false,
                Some(lsri) => row_increasing == lsri,
            }) || row_increasing == parent_above
        }
    }
}

//

fn first_neighbor(
    region: usize,
    region_count: usize,
    row_increasing: bool,
    left_to_right0: bool,
    first_uncracked: bool,
) -> Vec<Option<RegionPlanCandidate>> {
    (0..region_count)
        .map(|r| {
            if r == region {
                Some(RegionPlanCandidate {
                    this_region: region,
                    row_increasing,
                    left_to_right0,
                    above: AdjacentRegion::None,
                    below: AdjacentRegion::None,
                    tail_escape_forbidden: false,
                    first_uncracked,
                })
            } else {
                None
            }
        })
        .collect()
}

fn region_plan_candidates<'a, I>(
    idx: usize,
    tail_escape_forbidden: bool,
    left_to_right_options: I,
) -> impl Iterator<Item = RegionPlanCandidate> + 'a
where
    I: 'a + IntoIterator<Item = bool>,
{
    left_to_right_options
        .into_iter()
        .map(move |left_to_right0| {
            vec![
                RegionPlanCandidate::blank(idx, false, left_to_right0, tail_escape_forbidden),
                RegionPlanCandidate::blank(idx, true, left_to_right0, tail_escape_forbidden),
                RegionPlanCandidate::blank(idx, false, left_to_right0, tail_escape_forbidden)
                    .with_first_uncracked(),
                RegionPlanCandidate::blank(idx, true, left_to_right0, tail_escape_forbidden)
                    .with_first_uncracked(),
            ]
        })
        .flatten()
}

//

pub fn optimize_stitches(
    regions: Vec<FloodStitchRegion>,
    prev_xy: Option<(f32, f32)>,
    scale: (f32, f32),
    restrict_l2r: Option<bool>,
) -> Vec<FloodStitchPlan2> {
    let mut ctx = SearchContext::new(
        regions,
        CanyonParams {
            scale_x: scale.0,
            scale_y: scale.1,
            run_quantum: 4., // XXX improve this
        },
        prev_xy,
    );

    if let Some(l2r) = restrict_l2r {
        ctx.left_to_right_options = vec![l2r];
    }

    let (mut nodes, cost) = ctx.astar().unwrap();
    println!("stitch routing cost {:?}", cost.val());
    let win = nodes.pop().unwrap();

    match win {
        Node::A(roots, plans) => {
            let mut tmp = zip_weirdly(&ctx.regions, plans);
            convert(&mut tmp, &roots)
        }
        _ => panic!("stitch optimize result is void ?"),
    }
}

pub fn zip_weirdly(
    regions: &[FloodStitchRegion],
    plans: Vec<Option<RegionPlanCandidate>>,
) -> Vec<Option<(RegionPlanCandidate, FloodStitchRegion)>> {
    plans
        .into_iter()
        .map(|o| o.unwrap_or_else(|| RegionPlanCandidate::blank(0, true, true, false)))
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
        first_uncracked: rpc.first_uncracked,
    }
}

pub fn convert(
    plan: &mut Vec<Option<(RegionPlanCandidate, FloodStitchRegion)>>,
    roots: &[usize],
) -> Vec<FloodStitchPlan2> {
    roots
        .iter()
        .map(|start_idx| convert_one_contiguous(plan, *start_idx))
        .collect()
}

#[cfg(test)]
mod test;
