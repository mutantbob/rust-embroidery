use crate::canyon_navigator::{calculate_run, CanyonGeometryPlus};
use crate::canyon_params::CanyonParams;
use crate::cracked_row::{index_to_crack, CrackDirection};
use crate::flood_fill::FloodStitchRegion;
use crate::flood_stitch_plan::{StitchTree, StitchTreeNode};
use crate::optimize::search_context::SearchContext;
use crate::optimize::AdjacentRegion::{FirstUncracked, Regular};
use crate::svg_diag::SVGCanyonDiagram;
use crate::{Narrator, StitchFillPlan};
use pathfinding::num_traits::Zero;
use std::cmp::Ordering;
use std::convert::TryFrom;
use std::fmt::{Debug, Display, Formatter};
use std::hash::{Hash, Hasher};
use std::time::Instant;

pub mod astar_abortable;
pub mod dual_key_hash_map;
pub mod search_context;

//

/// Since rust *really* doesn't want you to treat f32 as Eq,
/// I must engage in some unsightly shenanigans
#[derive(Eq, Clone, Copy)]
#[must_use]
pub struct Cost {
    really_a_float: i32,
}

impl Cost {
    /// # Panics
    /// if `val` is NaN
    pub fn new(val: f32) -> Cost {
        assert!(!val.is_nan(), "NaNs can't be Ord");

        let ptr = std::ptr::addr_of!(val);
        let ptr = ptr.cast::<i32>();
        Cost {
            really_a_float: unsafe { *ptr },
        }
    }

    #[must_use]
    pub fn val(&self) -> f32 {
        let ptr = std::ptr::addr_of!(self.really_a_float);
        let ptr = ptr.cast::<f32>();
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
    #[allow(clippy::non_canonical_partial_ord_impl)] // because floats don't implement Ord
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
#[must_use]
pub enum Node {
    Void,
    // the first element is the index of the stitch root
    A(Vec<usize>, Vec<Option<RegionPlanCandidate>>),
    /// this represents a situation where a contiguous region was excluded due to a stitch-out condition,
    Illegal,
}

//

#[derive(Eq, Hash, PartialEq, Clone, Debug)]
pub struct StitchNeighbors<T> {
    pub above: Vec<T>,
    pub below: Vec<T>,
}

impl<T> StitchNeighbors<T> {
    pub fn for_each<F>(&self, mut f: F)
    where
        F: FnMut(&T),
    {
        for x in &self.above {
            f(x);
        }
        for x in &self.below {
            f(x);
        }
    }
}

//

#[derive(Eq, Hash, PartialEq, Clone, Debug)]
#[must_use]
pub struct RegionPlanCandidate {
    this_region: usize,
    row_increasing: bool,
    left_to_right0: bool,
    children: AdjacentRegion<StitchNeighbors<usize>>,
    tail_escape_forbidden: bool,
}

#[must_use]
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
            children: AdjacentRegion::None,
            tail_escape_forbidden,
        }
    }

    fn left_to_right_for_row(&self, subrow: usize) -> bool {
        left_to_right_for_row(subrow, self.row_increasing, self.left_to_right0)
    }

    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[must_use]
    pub fn first_stitch_point(
        &self,
        region: &FloodStitchRegion,
        plan: &CanyonParams,
    ) -> (f32, f32) {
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

        plan.xy_for(col, region.min_row + i32::try_from(subrow).expect("wrap"))
    }

    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[must_use]
    pub fn last_stitch_point(&self, region: &FloodStitchRegion, plan: &CanyonParams) -> (f32, f32) {
        let last_subrow = if self.row_increasing {
            region.row_count - 1
        } else {
            0
        };
        let x_span = &region.x_spans[last_subrow];
        /*println!(
            "last_stitch_point; subrow={}; ri {}; l2r0 {}; l2r {}",
            last_subrow,
            self.row_increasing,
            self.left_to_right0,
            left_to_right_for_row(last_subrow, self.row_increasing, self.left_to_right0)
        );*/
        let col = if left_to_right_for_row(last_subrow, self.row_increasing, self.left_to_right0) {
            x_span.1 + 1
        } else {
            x_span.0
        };

        plan.xy_for(
            col,
            region.min_row + i32::try_from(last_subrow).expect("wrap"),
        )
    }

    #[must_use]
    pub fn first_uncracked(&self) -> bool {
        matches!(self.children, AdjacentRegion::FirstUncracked(_))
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
    Region(i32, Vec<PlanCostLog>),
    InterCrack(f32),
    CrackReturn(f32),
    Prefix(f32),
    Rollback(f32), // the value should probably be negative
}

impl From<&PlanCostLog> for f32 {
    fn from(arg: &PlanCostLog) -> Self {
        match arg {
            PlanCostLog::Canyon(val)
            | PlanCostLog::InterCrack(val)
            | PlanCostLog::CrackReturn(val)
            | PlanCostLog::Prefix(val)
            | PlanCostLog::Rollback(val) => *val,
            PlanCostLog::CrackSum(list) | PlanCostLog::Region(_, list) => {
                list.iter().map(|x| -> f32 { x.into() }).sum()
            }
        }
    }
}

impl From<PlanCostLog> for f32 {
    fn from(arg: PlanCostLog) -> Self {
        Self::from(&arg)
    }
}

impl From<PlanCostLog> for Cost {
    fn from(arg: PlanCostLog) -> Self {
        let cost: f32 = arg.into();
        Self::new(cost)
    }
}

//

#[derive(Debug, Clone)]
pub enum AdjacentRegion<T> {
    None,
    /// The first element of the vector does not participate in the cracking of the row of adjacent stitches.
    /// Instead it is stitched before any of the adjacent row.
    FirstUncracked(T),
    // The adjacent row of stitches will be cracked to accommodate these connected regions.
    Regular(T),
}

impl<T> AdjacentRegion<T> {
    pub fn unpacked(&'_ self) -> (bool, Option<&'_ T>) {
        match self {
            AdjacentRegion::None => (false, None),
            AdjacentRegion::FirstUncracked(inner) => (true, Some(inner)),
            AdjacentRegion::Regular(inner) => (false, Some(inner)),
        }
    }

    pub fn map<F, S>(&self, mut f: F) -> AdjacentRegion<S>
    where
        F: FnMut(&T) -> S,
    {
        match self {
            AdjacentRegion::None => AdjacentRegion::None,
            AdjacentRegion::FirstUncracked(inner) => AdjacentRegion::FirstUncracked(f(inner)),
            AdjacentRegion::Regular(inner) => AdjacentRegion::Regular(f(inner)),
        }
    }

    pub fn as_option(&'_ self) -> Option<&'_ T> {
        match self {
            AdjacentRegion::None => None,
            AdjacentRegion::FirstUncracked(inner) | AdjacentRegion::Regular(inner) => Some(inner),
        }
    }

    pub fn as_mut_option(&'_ mut self) -> Option<&'_ mut T> {
        match self {
            AdjacentRegion::None => None,
            AdjacentRegion::FirstUncracked(inner) | AdjacentRegion::Regular(inner) => Some(inner),
        }
    }
}

impl<T: Eq> Eq for AdjacentRegion<T> {}

impl<T: PartialEq> PartialEq for AdjacentRegion<T> {
    fn eq(&self, other: &Self) -> bool {
        match self {
            AdjacentRegion::None => matches!(other, AdjacentRegion::None),
            FirstUncracked(list1) => match other {
                FirstUncracked(list2) => list1.eq(list2),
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
            FirstUncracked(elt) => {
                state.write_i8(69);
                elt.hash(state);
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
    fn vec_plus_one(list: &[T], one: T) -> Vec<T> {
        let mut rval: Vec<T> = Vec::from(list);
        rval.push(one);
        rval
    }
}

//

#[derive(Debug, Clone)]
pub struct FloodStitchPlan2 {
    pub tag: usize,               // just used in debugging
    pub row0_left_to_right: bool, // what direction would a forward stitch of region.min_row go?
    pub row_increasing: bool,
    pub region: FloodStitchRegion,
    pub children: AdjacentRegion<StitchNeighbors<FloodStitchPlan2>>,
}

impl FloodStitchPlan2 {
    /// # Panics
    ///
    /// if scalar value conversions malfunction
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
            narrator.maybe_log_str("self.row_increasing = false");
            canyon_pre.combine_canyon_prelude_backward(
                &mut narrator,
                &self.region,
                self.row_increasing,
                self.row0_left_to_right,
            )
        };

        let (first_uncracked, children) = self.children.unpacked();

        if self.region.row_count > 1 {
            if self.row_increasing {
                self.stitch_cracks(
                    &mut pieces,
                    children.map_or(&[], |children| &children.above),
                    self.region.min_row,
                    true,
                    false,
                    first_uncracked,
                    canyon_pre2,
                    params,
                    plan,
                    &mut narrator,
                );
                pieces.push(self.stitch_core(plan, params.scale_x, 1..self.region.row_count - 1));
                self.stitch_cracks(
                    &mut pieces,
                    children.map_or(&[], |children| &children.below),
                    self.region.min_row + i32::try_from(self.region.row_count).expect("wrap") - 1,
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
                    children.map_or(&[], |children| &children.below),
                    self.region.min_row + i32::try_from(self.region.row_count).expect("wrap") - 1,
                    true,
                    false,
                    first_uncracked,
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
                    children.map_or(&[], |children| &children.above),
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
            let children = self.sorted_children_for_sliver();
            self.stitch_cracks(
                &mut pieces,
                &children,
                self.region.min_row,
                true,
                true,
                first_uncracked,
                canyon_pre2,
                params,
                plan,
                &mut narrator,
            );
        }

        StitchTreeNode::SubRegion(self.tag, StitchTree { nodes: pieces })
    }

    #[must_use]
    pub fn sorted_children_for_sliver(&self) -> Vec<FloodStitchPlan2> {
        match &self.children {
            AdjacentRegion::None => vec![],
            AdjacentRegion::FirstUncracked(children) | AdjacentRegion::Regular(children) => {
                let mut rval = children.above.clone();
                rval.extend(children.below.iter().cloned());
                rval.sort_by(Self::sliver_child_comparator(self.region.min_row));
                rval
            }
        }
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

    #[must_use]
    pub fn first_stitch_col(&self) -> i32 {
        let first_subrow = if self.row_increasing {
            0
        } else {
            self.region.row_count - 1
        };
        let left_to_right = self.row_left_to_right(first_subrow);

        let span = self.region.x_spans[first_subrow];

        /*println!(
            "first_stitch_col; subrow {}; left_to_right {}; span {:?}",
            first_subrow, left_to_right, span
        );*/

        if left_to_right {
            span.0
        } else {
            span.1 + 1
        }
    }

    #[must_use]
    pub fn last_stitch_col(&self) -> i32 {
        let last_subrow = if self.row_increasing {
            self.region.row_count - 1
        } else {
            0
        };
        let left_to_right = self.row_left_to_right(last_subrow);

        let span = self.region.x_spans[last_subrow];

        //println!("last_stitch_col; subrow {}; left_to_right {}; span {:?}", subrow, left_to_right, span);

        if left_to_right {
            span.1 + 1
        } else {
            span.0
        }
    }

    /// # Panics
    /// ? if `first_crack` but children are `FirstUncracked`
    #[allow(clippy::too_many_arguments)]
    pub fn stitch_cracks(
        &self,
        sink: &mut Vec<StitchTreeNode>,
        children: &[FloodStitchPlan2],
        world_row: i32,
        first_crack: bool,
        tail_escape_permitted: bool,
        first_uncrack: bool,
        canyon_pre: CanyonGeometryPlus,
        params: &CanyonParams,
        stitch_plan: &StitchFillPlan,
        narrator: &mut Narrator,
    ) {
        let cracks = children
            .iter()
            .map(|plan2| {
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
            })
            .collect::<Vec<_>>();

        let mut first_row_points: Vec<(f32, f32)> = Vec::new();
        self.stitch_a_row(
            usize::try_from(world_row - self.region.min_row).expect("wrap"),
            stitch_plan,
            params.scale_x,
            &mut first_row_points,
        );

        let diag = &mut SVGCanyonDiagram::none();

        if cracks.is_empty() {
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

            sink.push(StitchTreeNode::Plain(first_row_points));
        } else {
            let start_idx = if first_uncrack
                && !cracks.is_empty()
                // a sliver can cause a direction change, which makes canyon chaining too complicated
                && children[0].row_increasing == self.row_increasing
            {
                // rustify this a little better
                assert!(
                    first_crack,
                    "invalid state: cracks are FirstUncracked, but this is not the first crack"
                );

                narrator
                    .maybe_log(|| format!("stitch() first uncracked region {}", children[0].tag));
                let (_x, _dir) = &cracks[0];
                sink.push(children[0].stitch(canyon_pre, stitch_plan, params));
                1
            } else {
                if let CanyonGeometryPlus::Complex(start_xy, geom) = canyon_pre {
                    narrator.maybe_log(|| {
                        format!(
                            "canyon_pre first {:?}; first col {}; first x {}",
                            geom.first_stitch_point(|row| params.y_for_row(row), params.scale_x),
                            self.first_stitch_col(),
                            params.x_for_col(self.first_stitch_col())
                        )
                    });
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
                0
            };

            narrator.maybe_log(|| {
                format!(
                    "stitching cracks from {} : {:?}",
                    start_idx,
                    &cracks[start_idx..]
                )
            });
            self.stitch_remaining_cracks(
                sink,
                &children[start_idx..],
                first_crack,
                tail_escape_permitted,
                params,
                stitch_plan,
                &mut first_row_points,
                &cracks[start_idx..],
                narrator,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stitch_remaining_cracks(
        &self,
        sink: &mut Vec<StitchTreeNode>,
        children: &[FloodStitchPlan2],
        first_crack: bool,
        tail_escape_permitted: bool,
        params: &CanyonParams,
        stitch_plan: &StitchFillPlan,
        first_row_points: &mut [(f32, f32)],
        cracks: &[(f32, CrackDirection)],
        narrator: &mut Narrator,
    ) {
        let mut prev_cursor = 0;

        let tail_escape = tail_escape_permitted
            && if let Some(last_child) = children.last() {
                last_child.is_tail_escape(self.region.min_row)
            } else {
                false
            };

        narrator.maybe_log(|| {
            format!(
                "tail escape for r{} -> r {:?} = {}",
                self.tag,
                children.last().map(|r| r.tag),
                tail_escape
            )
        });

        let normal_cracks = if tail_escape {
            cracks.split_last().unwrap().1
        } else {
            cracks
        };
        /*println!(
            " stitch_remaining_cracks; tail-escape {}; normal_cracks[{}]; children[{}]",
            tail_escape,
            normal_cracks.len(),
            children.len()
        );*/

        for (i, crack) in normal_cracks.iter().enumerate() {
            let plan2 = &children[i];
            let cursor = index_to_crack(first_row_points, *crack);
            let cursor = usize::try_from(cursor).expect("negative?!");
            narrator.maybe_log(|| {
                format!(
                    "inter-crack stitch {}..{} ; crack x {}; stitch {:?}",
                    prev_cursor, cursor, crack.0, first_row_points[cursor]
                )
            });
            // XXX should I make multiple stitches from last region to the crack?
            sink.push(StitchTreeNode::Plain(FloodStitchPlan2::stitch_subset(
                first_row_points,
                prev_cursor,
                cursor,
            )));

            narrator.maybe_log(|| format!("stitch child region {}", plan2.tag));

            sink.push(plan2.stitch(
                CanyonGeometryPlus::Start(first_row_points[cursor]),
                stitch_plan,
                params,
            ));

            prev_cursor = cursor;
        }

        if tail_escape {
            let crack_tail = &first_row_points[prev_cursor..];
            sink.push(StitchTreeNode::Plain(Vec::from(crack_tail)));

            let last_crack = cracks.last().unwrap();
            let idx = usize::try_from(index_to_crack(
                first_row_points,
                (last_crack.0, last_crack.1.flip()),
            ))
            .expect("wrap");

            //println!("tail escape last crack {:?}", last_crack);
            //println!("tail escape crack from {}..{}", first_row_points.len(), idx);

            let retro = first_row_points[idx..]
                .iter()
                .rev()
                .skip(1)
                .copied()
                .collect::<Vec<_>>();
            let entry = first_row_points[idx];
            sink.push(StitchTreeNode::Plain(retro));
            let last_child = children.last().unwrap();
            narrator.maybe_log(|| format!("stitch tail escape region {}", last_child.tag));
            sink.push(last_child.stitch(CanyonGeometryPlus::Start(entry), stitch_plan, params));
            //println!("tail escape results {:#?}", &sink);
        } else {
            let ignore_tail = !first_crack
                && prev_cursor + 1 >= first_row_points.len()
                && match children.last() {
                    None => false,
                    Some(last) => last.row_increasing == self.row_increasing,
                };

            if ignore_tail {
                log::debug!(
                    "ignoring final redundant stitch of last crack for {}",
                    self.tag
                );
            } else {
                log::debug!(
                    "crack final stitches [{}..] of {}",
                    prev_cursor,
                    first_row_points.len()
                );
                sink.push(StitchTreeNode::Plain(Vec::from(
                    &first_row_points[prev_cursor..],
                )));
            }
        }
    }

    fn stitch_subset(points: &[(f32, f32)], start: usize, end_inclusive: usize) -> Vec<(f32, f32)> {
        match end_inclusive.cmp(&start) {
            Ordering::Less => {
                let mut rval = Vec::from(&points[end_inclusive..=start]);
                rval.reverse();
                rval
            }
            Ordering::Equal => vec![points[start]],
            Ordering::Greater => Vec::from(&points[start..=end_inclusive]),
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

    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[allow(clippy::cast_precision_loss)]
    pub fn stitch_a_row(
        &self,
        subrow: usize,
        plan: &StitchFillPlan,
        x_scale: f32,
        point_list: &mut Vec<(f32, f32)>,
    ) {
        use super::stitch_horiz_run2;

        let xspan = self.region.x_spans[subrow];

        let mut x1 = xspan.0 as f32 * x_scale;
        let mut x2 = (xspan.1 + 1) as f32 * x_scale;
        let left_to_right = self.row_left_to_right(subrow);
        if !left_to_right {
            std::mem::swap(&mut x1, &mut x2);
        }
        let row = i32::try_from(subrow).expect("wrap") + self.region.min_row;
        stitch_horiz_run2(point_list, x1, x2, -row, plan, true, true);
    }

    #[must_use]
    pub fn row_left_to_right(&self, row: usize) -> bool {
        left_to_right_for_row(row, self.row_increasing, self.row0_left_to_right)
    }

    #[must_use]
    pub fn is_tail_escape(&self, parent_min_row: i32) -> bool {
        if self.region.x_spans.len() <= 1 {
            // degenerate region, 1 stitch row
            let last_subregion = self.sorted_children_for_sliver().last().cloned();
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
            let last_subregion_row_increasing = self.children.as_option().and_then(|children| {
                let final_subregions = if self.row_increasing {
                    &children.below
                } else {
                    &children.above
                };
                let last_subregion_row_increasing =
                    final_subregions.as_slice().last().map(|r| r.row_increasing);
                last_subregion_row_increasing
            });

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
) -> Vec<Option<RegionPlanCandidate>> {
    (0..region_count)
        .map(|r| {
            if r == region {
                Some(RegionPlanCandidate::blank(
                    region,
                    row_increasing,
                    left_to_right0,
                    false,
                ))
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
        .flat_map(move |left_to_right0| {
            vec![
                RegionPlanCandidate::blank(idx, false, left_to_right0, tail_escape_forbidden),
                RegionPlanCandidate::blank(idx, true, left_to_right0, tail_escape_forbidden),
            ]
        })
}

//

/// # Panics
/// if A* search fails to come up with a stitch plan
#[allow(clippy::module_name_repetitions)]
#[must_use]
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
        ctx.algo.left_to_right_options = vec![l2r];
    }

    let start = Instant::now();
    let (mut nodes, cost) = ctx.astar().unwrap();
    let elapsed = start.elapsed();
    println!("stitch routing cost {:?}", cost.val());
    println!("stitch optimization elapsed {} sec", elapsed.as_secs_f32());
    let win = nodes.pop().unwrap();

    ctx.node_to_plan(win)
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

fn convert_neighbors(
    children: &StitchNeighbors<usize>,
    plan: &mut Vec<Option<(RegionPlanCandidate, FloodStitchRegion)>>,
) -> StitchNeighbors<FloodStitchPlan2> {
    StitchNeighbors {
        above: children
            .above
            .iter()
            .map(|idx| convert_one_contiguous(plan, *idx))
            .collect(),
        below: children
            .below
            .iter()
            .map(|idx| convert_one_contiguous(plan, *idx))
            .collect(),
    }
}

fn convert_one_contiguous(
    plan: &mut Vec<Option<(RegionPlanCandidate, FloodStitchRegion)>>,
    root_index: usize,
) -> FloodStitchPlan2 {
    let (rpc, region) = plan[root_index]
        .take()
        .unwrap_or_else(|| panic!("did region {} get converted already?", root_index));

    let children = rpc
        .children
        .map(|children| convert_neighbors(children, plan));

    FloodStitchPlan2 {
        tag: root_index,
        region,
        row0_left_to_right: rpc.left_to_right0,
        row_increasing: rpc.row_increasing,
        children,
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
