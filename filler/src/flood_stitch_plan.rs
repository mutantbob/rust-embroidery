use canyon_navigator::{CanyonGeometry, CanyonGeometryPlus, CanyonPrelude};
use cracked_row::{Crack, CrackDirection, CrackedRow, CrackedRowBuilder};
use flood_fill::{FloodStitchRegion, ScaleInfo};
use std::cmp::{max, min, Ordering};
use std::fmt::{Debug, Formatter};
use svg_diag::{SVGCanyonDiagram, SVGRegionDebug};
use {Narrator, StitchFillPlan};

pub enum StitchTreeNode {
    Empty,
    Plain(Vec<(f32, f32)>),
    Canyon(Vec<(f32, f32)>),
    SubRegion(usize, StitchTree),
}

impl StitchTreeNode {
    pub fn count_points(&self) -> usize {
        match self {
            StitchTreeNode::Empty => 0,
            StitchTreeNode::Plain(points) | StitchTreeNode::Canyon(points) => points.len(),
            StitchTreeNode::SubRegion(_, tree) => tree.nodes.iter().map(|n| n.count_points()).sum(),
        }
    }

    pub fn ref_last_point(&self) -> Option<&(f32, f32)> {
        match self {
            StitchTreeNode::Empty => None,
            StitchTreeNode::Plain(points) | StitchTreeNode::Canyon(points) => points.last(),
            StitchTreeNode::SubRegion(_, tree) => {
                for node in &tree.nodes {
                    if let Some(p) = node.ref_last_point() {
                        return Some(p);
                    }
                }
                None
            }
        }
    }

    pub fn last_point(&self) -> Option<(f32, f32)> {
        self.ref_last_point().copied()
    }

    pub fn transfer(self, dst: &mut Vec<(f32, f32)>) {
        match self {
            StitchTreeNode::Empty => {}
            StitchTreeNode::Plain(mut points) | StitchTreeNode::Canyon(mut points) => {
                dst.append(&mut points)
            }
            StitchTreeNode::SubRegion(_tag, tree) => tree.transfer(dst),
        }
    }

    pub fn as_subregion(&self) -> Option<(usize, &StitchTree)> {
        match self {
            StitchTreeNode::SubRegion(tag, tree) => Some((*tag, tree)),
            _ => None,
        }
    }

    /*
       pub fn iter(&self)
           -> StitchTreeNodeIter
       {
           StitchTreeNodeIter::new(&self)
       }

    */
}

impl Debug for StitchTreeNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            StitchTreeNode::Empty => f.write_str("Empty"),
            StitchTreeNode::Plain(points) => f.write_fmt(format_args!("Plain({:?})", points)),
            StitchTreeNode::Canyon(points) => f.write_fmt(format_args!("Canyon({:?})", points)),
            StitchTreeNode::SubRegion(tag, tree) => {
                f.debug_tuple("SubRegion").field(tag).field(tree).finish()
            }
        }
    }
}

//
/*
pub struct StitchTreeNodeIter<'a>
{
    base: &'a StitchTreeNode,
    cursor:usize,
    sub: Option<Box<dyn Iterator<Item=&'a(f32,f32)>>>,
}

impl<'a> StitchTreeNodeIter<'a>
{
    pub fn new(node:&'a StitchTreeNode)
        ->StitchTreeNodeIter<'a>
    {
        StitchTreeNodeIter {
            base: node,
            cursor:0,
            sub: None,
        }
    }
}

impl<'a> Iterator for StitchTreeNodeIter<'a>
{
    type Item=&'a (f32,f32);

    fn next(&mut self)
        -> Option<Self::Item>
    {
        loop {
            if let Some(mut sub) = &self.sub {
                if let Some(rval) = sub.next() {
                    return Some(rval)
                } else {
                    self.sub = None;
                }
            }

            match self.base {
                StitchTreeNode::Empty => return None,
                StitchTreeNode::Plain(points)
                |StitchTreeNode::Canyon(points)=> {
                    if self.cursor==0 {
                        self.sub = Some(Box::new(points.iter()));
                        self.cursor=1;
                    } else {
                        return None;
                    }
                },
                StitchTreeNode::SubRegion(_, nodes) => {
                    if self.cursor < nodes.nodes.len() {
                        self.sub = Some(Box::new(nodes.nodes[self.cursor].iter()));
                        self.cursor += 1;
                    } else {
                        return None;
                    }
                }
            }
        }
    }
}

 */

//

#[derive(Debug, Default)]
pub struct StitchTree {
    pub nodes: Vec<StitchTreeNode>,
}

impl StitchTree {
    pub fn push(&mut self, elt: StitchTreeNode) {
        self.nodes.push(elt);
    }

    pub fn last(&self) -> Option<(f32, f32)> {
        for node in self.nodes.iter().rev() {
            if let Some(p) = node.last_point() {
                return Some(p);
            }
        }
        None
    }

    pub fn last_from2(nodes: &[StitchTreeNode]) -> Option<(f32, f32)>
// where
     // I:IntoIterator<Item=StitchTreeFlavor>,
     // <I as std::iter::IntoIterator>::IntoIter: std::iter::DoubleEndedIterator
    {
        let iter = nodes.iter();
        for node in iter.rev() {
            if let Some(p) = node.last_point() {
                return Some(p);
            }
        }
        None
    }

    pub fn transfer(self, dst: &mut Vec<(f32, f32)>) {
        for node in self.nodes {
            node.transfer(dst);
        }
    }

    pub fn count_points(&self) -> usize {
        self.nodes.iter().map(|n| n.count_points()).sum()
    }
}

//

pub fn assert_increasing_minx(ideas: &[FloodStitchIdea], anchor_row: i32) {
    if ideas.is_empty() {
        return;
    }

    fn relevant_span(other: &FloodStitchIdea, anchor_row: i32) -> (i32, i32) {
        let subrow = if other.region.min_row < anchor_row {
            other.region.row_count - 1
        } else {
            0
        };
        other.region.x_spans[subrow]
    }

    let x_starts: Vec<i32> = ideas
        .iter()
        .map(|idea| relevant_span(idea, anchor_row).0)
        .collect();
    for i in 1..ideas.len() {
        if x_starts[i - 1] > x_starts[i] {
            panic!("nested stitch regions are not in increasing X order")
        }
    }
}

//

#[derive(Debug, Clone)]
pub struct FloodStitchIdea {
    pub tag: usize, // just used in debugging
    pub region: FloodStitchRegion,
    pub successors: Vec<FloodStitchIdea>, // the stuff to stitch after we stitch our core, or maybe before if we're reversed.
    pub predecessors: Vec<FloodStitchIdea>, // the stuff to stitch before we stitch our core
}

impl FloodStitchIdea {
    pub fn new(
        region: FloodStitchRegion,
        successors: Vec<FloodStitchIdea>,
        predecessors: Vec<FloodStitchIdea>,
        tag: usize,
    ) -> FloodStitchIdea {
        assert_increasing_minx(&successors, region.min_row);
        assert_increasing_minx(&predecessors, region.min_row);
        FloodStitchIdea {
            region,
            successors,
            predecessors,
            tag,
        }
    }

    pub fn crack<F, T>(&self, x_mapping: F, row: usize, right_side: bool) -> (T, CrackDirection)
    where
        F: Fn(i32) -> T,
    {
        let span = self.region.x_spans[row];

        let (col, dir) = if right_side {
            (span.1 + 1, CrackDirection::OrLesser)
        } else {
            (span.0, CrackDirection::OrGreater)
        };
        //println!(" crack: top row {} goes from {} to {}", row, span.0, span.1);

        println!(
            " crack = {} for plan tag={:?}; row{:?}; right_side={:?}",
            col, self.tag, row, right_side
        );
        (x_mapping(col), dir)
    }

    pub fn into_plan(self, row0_left_to_right: bool, row_increasing: bool) -> FloodStitchPlan {
        FloodStitchPlan::new(self, row0_left_to_right, row_increasing)
    }
}

//
//
//

#[derive(Debug)]
pub struct FloodStitchPlan {
    pub tag: usize, // just used in debugging
    pub region: FloodStitchRegion,
    pub row0_left_to_right: bool, // what direction would a forward stitch of region.min_row go?
    pub row_increasing: bool,
    pub successors: Vec<FloodStitchIdea>, // the stuff to stitch after we stitch our core, or maybe before if we're reversed.
    pub predecessors: Vec<FloodStitchIdea>, // the stuff to stitch before we stitch our core
}

impl FloodStitchPlan {
    pub fn new(
        base: FloodStitchIdea,
        row0_left_to_right: bool,
        row_increasing: bool,
    ) -> FloodStitchPlan {
        FloodStitchPlan {
            region: base.region,
            successors: base.successors,
            predecessors: base.predecessors,
            tag: base.tag,
            row0_left_to_right,
            row_increasing,
        }
    }

    pub fn ends_left_to_right(&self) -> bool {
        let nrows = self.region.row_count;
        self.row_left_to_right(nrows - 1)
    }

    pub fn row_left_to_right(&self, row: usize) -> bool {
        self.row0_left_to_right == (row % 2 == 0)
    }

    pub fn crack_top<F>(&self, x_mapping: F) -> (f32, CrackDirection)
    where
        F: Fn(i32) -> f32,
    {
        self.crack(x_mapping, 0)
    }

    pub fn crack<F, T>(&self, x_mapping: F, row: usize) -> (T, CrackDirection)
    where
        F: Fn(i32) -> T,
    {
        let l2r = self.row_left_to_right(row);
        let span = self.region.x_spans[row];

        let (col, dir) = if self.row_increasing == l2r {
            (span.1 + 1, CrackDirection::OrLesser)
        } else {
            (span.0, CrackDirection::OrGreater)
        };
        //println!(" crack: top row {} goes from {} to {}", row, span.0, span.1);

        println!(
            " crack = {} for plan tag={:?}; row{:?}; l2r={:?}, row_increasing={}",
            col, self.tag, row, l2r, self.row_increasing
        );
        (x_mapping(col), dir)
    }

    fn combine_canyon_prelude_forward(
        &self,
        canyon_pre: CanyonGeometryPlus,
        narrator: &mut Narrator,
    ) -> CanyonGeometryPlus {
        match canyon_pre {
            CanyonGeometryPlus::None => {
                narrator.maybe_log("no canyon_pre");
                CanyonGeometryPlus::None
            }
            CanyonGeometryPlus::Start(xy) => {
                narrator.maybe_log(&format!(
                    "canyon_pre := ({:?}, from_root_region({:#?})",
                    xy, self
                ));
                CanyonGeometryPlus::Complex(xy, CanyonGeometry::from_root_region(&self))
            }
            CanyonGeometryPlus::Complex(start_xy, canyon_pre) => {
                narrator.maybe_log(&format!("canyon_pre is {:#?}", canyon_pre));
                narrator.maybe_log(&format!(
                    "canyon_pre := ({:?}, canyon_pre.preconcatenated({:#?}) )",
                    start_xy, self.region
                ));

                CanyonGeometryPlus::Complex(start_xy, canyon_pre.preconcatenated(self))
            }
        }
    }

    fn combine_canyon_prelude_backward(
        &self,
        canyon_pre: CanyonGeometryPlus,
        narrator: &mut Narrator,
    ) -> CanyonGeometryPlus {
        match canyon_pre {
            CanyonGeometryPlus::None => {
                narrator.maybe_log("no canyon_pre");
                CanyonGeometryPlus::None
            }
            CanyonGeometryPlus::Start(xy) => {
                narrator.maybe_log(&format!(
                    "canyon_pre := ({:?}, from_root_region({:#?})",
                    xy, self
                ));
                CanyonGeometryPlus::Complex(xy, CanyonGeometry::from_root_region(&self))
            }
            CanyonGeometryPlus::Complex(start_xy, canyon_pre) => {
                narrator.maybe_log(&format!("canyon_pre is {:#?}", canyon_pre));
                narrator.maybe_log(&format!(
                    "canyon_pre := ({:?}, canyon_pre.concatenated({:#?}) )",
                    start_xy, self.region
                ));

                CanyonGeometryPlus::Complex(start_xy, canyon_pre.concatenated(self))
            }
        }
    }

    pub fn stitch(
        &self,
        point_list: &mut Vec<(f32, f32)>,
        plan: &super::StitchFillPlan,
        x_scale: f32,
        canyon_pre: CanyonGeometryPlus,
        diag: &mut SVGCanyonDiagram,
    ) {
        let tree = self.stitch_(plan, x_scale, canyon_pre, diag);
        tree.transfer(point_list);
    }

    pub fn stitch_(
        &self,
        plan: &StitchFillPlan,
        x_scale: f32,
        canyon_pre: CanyonGeometryPlus,
        diag: &mut SVGCanyonDiagram,
    ) -> StitchTreeNode {
        println!(
            "stitch_(\n    {:?},\n     {}, {:?}, ) for {}",
            plan, x_scale, canyon_pre, self.tag
        );

        let nodes: Vec<StitchTreeNode> = if !self.row_increasing {
            self.stitch_backward(plan, x_scale, canyon_pre, diag)
        } else {
            self.stitch_forward(plan, x_scale, canyon_pre, diag)
        };

        StitchTreeNode::SubRegion(self.tag, StitchTree { nodes })
    }

    pub fn stitch_forward(
        &self,
        plan: &super::StitchFillPlan,
        x_scale: f32,
        canyon_pre: CanyonGeometryPlus,
        diag: &mut SVGCanyonDiagram,
    ) -> Vec<StitchTreeNode> {
        let mut narrator: Narrator =
            Narrator::new(&format!("/tmp/narrator_region{}.txt", self.tag));

        narrator.maybe_log(&format!("forward_{} {{", self.tag));
        narrator.maybe_log(&format!(
            "  row0_left_to_right = {}",
            self.row0_left_to_right
        ));
        narrator.maybe_log(&format!("  canyon_pre = {:?}", canyon_pre.simple_summary()));
        narrator.maybe_log(&format!("  self = {:#?}", self));

        {
            let (x, y) = self.region.debug_diagram_middle();
            narrator.maybe_log(&format!("region {},{}", x, y));
        }

        let mut canyon_pre = self.combine_canyon_prelude_forward(canyon_pre, &mut narrator);

        let mut rval = Vec::<StitchTreeNode>::new();
        /*if let Some(prev) = prev_stitch_point {
            rval.push( self.stitch_cracked_pre_run(plan, row_increasing, x_scale, prev.0, prev.1) );
        }*/

        if self.region.row_count > 1 {
            {
                let cracked_runs =
                    self.cracked_runs_for_row(0, x_scale, false, plan, &mut narrator);

                narrator.maybe_log(&format!("cracked_runs_for_row(0,...) = {:?}", cracked_runs));
                let mut points = self.stitch_cracked_and_others(
                    plan,
                    x_scale,
                    cracked_runs,
                    &mut narrator,
                    canyon_pre,
                    diag,
                );
                narrator.maybe_log(&format!("stitches = {:?}", points));
                rval.append(&mut points);
                canyon_pre = CanyonGeometryPlus::None;
            }
            // XXX what if there is only one row, and there are successors and predecessors?
            narrator.maybe_log(&format!("stitch_core ..{}", self.region.row_count - 1));
            rval.push(self.stitch_core(plan, x_scale, 1..(self.region.row_count - 1)));

            narrator.maybe_log(&format!(
                "ends_left_to_right={};\t row[{}].left_to_right={}",
                self.ends_left_to_right(),
                self.region.row_count - 1,
                self.row_left_to_right(self.region.row_count - 1)
            ));
            {
                let cracked_runs = self.cracked_runs_for_row(
                    self.region.row_count - 1,
                    x_scale,
                    true,
                    plan,
                    &mut narrator,
                );

                rval.append(&mut self.stitch_cracked_and_others(
                    plan,
                    x_scale,
                    cracked_runs,
                    &mut narrator,
                    canyon_pre,
                    diag,
                ));
            }
        } else {
            let cracked_runs = self.cracked_runs_for_row(0, x_scale, true, plan, &mut narrator);

            rval.append(&mut self.stitch_cracked_and_others(
                plan,
                x_scale,
                cracked_runs,
                &mut narrator,
                canyon_pre,
                diag,
            ));
        }

        narrator.maybe_log(&format!("}}{}", self.tag));

        rval
    }

    ///
    /// `prev_stitch_point` the last point that was stitched before we entered this function, helps us figure out canyon runs.
    pub fn stitch_backward(
        &self,
        plan: &super::StitchFillPlan,
        x_scale: f32,
        canyon_pre: CanyonGeometryPlus,
        diag: &mut SVGCanyonDiagram,
    ) -> Vec<StitchTreeNode> {
        let mut narrator: Narrator =
            Narrator::new(&format!("/tmp/narrator_region{}.txt", self.tag));

        narrator.maybe_log(&format!("backward_{} {{", self.tag));
        narrator.maybe_log(&format!(
            "  row0_left_to_right = {}",
            self.row0_left_to_right
        ));
        narrator.maybe_log(&format!("  canyon_pre = {}", canyon_pre.simple_summary()));
        narrator.maybe_log(&format!("  self = {:#?}", self));

        let cracked_runs = self.cracked_runs_for_row(
            self.region.row_count - 1,
            x_scale,
            false,
            plan,
            &mut narrator,
        );

        let canyon_pre: CanyonGeometryPlus =
            self.combine_canyon_prelude_backward(canyon_pre, &mut narrator);

        let mut rval: Vec<StitchTreeNode> = Vec::new();
        if self.region.row_count > 1 {
            rval.append(&mut self.stitch_cracked_and_others(
                plan,
                x_scale,
                cracked_runs,
                &mut narrator,
                canyon_pre,
                diag,
            ));

            rval.push(self.stitch_core(plan, x_scale, (1..self.region.row_count - 1).rev()));
            narrator.maybe_log(&format!("stitched core of region tag={}", self.tag));

            narrator.maybe_log(&format!(
                "crack_top = {:?}; \tlast stich = {:?}",
                self.crack_top(|x| x as f32 * x_scale),
                StitchTree::last_from2(&rval)
            ));

            {
                narrator.maybe_log(&format!(
                    "ends_left_to_right={};\t row[{}].left_to_right={}",
                    self.ends_left_to_right(),
                    0,
                    self.row_left_to_right(0)
                ));
                let cracked_runs = self.cracked_runs_for_row(0, x_scale, true, plan, &mut narrator);

                rval.append(&mut self.stitch_cracked_and_others(
                    plan,
                    x_scale,
                    cracked_runs,
                    &mut narrator,
                    CanyonGeometryPlus::None,
                    diag,
                ));
            }
        } else {
            //panic!("some reason");
            let cracked_runs = self.cracked_runs_for_row(0, x_scale, true, plan, &mut narrator);

            rval.append(&mut self.stitch_cracked_and_others(
                plan,
                x_scale,
                cracked_runs,
                &mut narrator,
                canyon_pre,
                diag,
            ));
        }

        narrator.maybe_log(&format!("}}{}", self.tag));

        rval
    }

    pub fn first_stitch_point<F>(&self, y_mapping: F, x_scale: f32) -> (f32, f32)
    where
        F: Fn(usize) -> f32,
    {
        let row = if self.row_increasing {
            0
        } else {
            self.region.row_count - 1
        };
        let left_to_right = self.row_left_to_right(row);
        let x = if left_to_right {
            self.region.x_spans[row].0
        } else {
            self.region.x_spans[row].1
        };
        let x = x as f32 * x_scale;

        let y = y_mapping(row + self.region.min_row as usize);

        println!("first_stitch_point = {},{}; row={}", x, y, row);

        (x, y)
    }

    pub fn cracked_runs_for_row(
        &self,
        subrow: usize,
        x_scale: f32,
        can_be_final: bool,
        plan: &super::StitchFillPlan,
        narrator: &mut Narrator,
    ) -> CrackedRow {
        println!(
            "cracked_runs_for_row({},...);  [{}+{}) in region {}",
            subrow, self.region.min_row, self.region.row_count as i32, self.tag
        );
        let cracks = self.cracks_for_row(subrow, x_scale, narrator);

        if true {
            let plan_row = self.region.min_row + subrow as i32; // the row relative to the stitch plan
            println!("cracks for row {} = {:?}", plan_row, &cracks);
        }

        let mut first_row_points = Vec::new();
        self.stitch_a_row(subrow, plan, x_scale, &mut first_row_points);

        let l2r = self.row_left_to_right(subrow) == self.row_increasing;

        let rval = cracks.finish(&first_row_points, l2r, can_be_final);

        println!("result = {:#?}", rval);

        rval
    }

    #[allow(clippy::collapsible_if)]
    pub fn cracks_for_row(
        &self,
        subrow: usize,
        x_scale: f32,
        narrator: &mut Narrator,
    ) -> CrackedRowBuilder {
        let at_first_row = subrow == 0;
        let at_final_row = subrow + 1 == self.region.row_count;
        let others: &[FloodStitchIdea] = if at_final_row {
            // this also triggers if there is only one row
            &self.successors
        } else if at_first_row {
            &self.predecessors
        } else {
            panic!("cracking in the middle makes no sense")
        };
        let others: Vec<FloodStitchPlan> = others
            .iter()
            .map(|idea| {
                let child_y_greater = idea.region.min_row > self.region.min_row + subrow as i32;
                // XXX too simple; plenty of room to improve
                idea.clone().into_plan(true, !child_y_greater)
            })
            .collect();

        // if self.row_increasing == self.row_left_to_right(subrow) {
        //     others.reverse();
        // }
        println!(
            "row_left_to_right({}) = {}; row_increasing={}; others = {:?}",
            subrow,
            self.row_left_to_right(subrow),
            self.row_increasing,
            &others
        );

        let row_a = subrow as i32 + self.region.min_row;
        let cracks: Vec<(Crack, FloodStitchPlan)> = others
            .into_iter()
            .map(|subplan| {
                let subplan_y_greater = row_a < subplan.region.min_row;
                let other_row = if subplan_y_greater {
                    0
                } else {
                    subplan.region.row_count - 1
                };
                narrator.maybe_log(&format!("row={}; other_row={}", subrow, other_row));
                let rval = subplan.crack(|col| col as f32 * x_scale, other_row);
                narrator.maybe_log(&format!("crack for #{} is {:?}", subplan.tag, rval));

                (rval, subplan)
            })
            .collect();

        println!("cracks={:?}", &cracks);

        CrackedRow::builder(cracks)
    }

    fn stitch_cracked_and_others(
        &self,
        plan: &StitchFillPlan,
        x_scale: f32,
        mut cracked_runs: CrackedRow,
        narrator: &mut Narrator,
        canyon_pre: CanyonGeometryPlus,
        diag: &mut SVGCanyonDiagram,
    ) -> Vec<StitchTreeNode> {
        narrator.maybe_log(&format!(
            "stitch_cracked_and_others(plan{},,,{:?}, )",
            self.tag, canyon_pre
        ));
        narrator.maybe_log(&format!("cracked_runs = {:#?}", cracked_runs));
        narrator.maybe_log(&format!("canyon_pre = {}", canyon_pre.simple_summary()));
        let others = &cracked_runs.subregions;
        if cracked_runs.runs.len() != others.len() + 1 {
            panic!(
                "cracked_runs.len() != others.len()+1 ; {} != {}+1",
                cracked_runs.runs.len(),
                others.len()
            );
        }

        let mut canyon_prelude = CanyonPrelude::new(x_scale, plan.pitch, canyon_pre);

        let mut rval = Vec::new();

        narrator.maybe_log(&format!(
            "others.len()={}; cracked_runs.len()={}",
            others.len(),
            cracked_runs.runs.len()
        ));
        for (si, succ) in others.iter().enumerate() {
            let partial = cracked_runs.runs.remove(0);
            narrator.maybe_log(&format!(
                "others[{}] = p{} : cracked run {:?}",
                si, succ.tag, partial
            ));
            if canyon_prelude.incompatible(&succ) {
                if canyon_prelude.canyon_pre.is_some() && si > 0 {
                    panic!("i need to understand how this is possible");
                }
                if let Some(tree) =
                    canyon_prelude.maybe_consume_canyon_pre(narrator, diag, partial.first())
                {
                    rval.push(tree);
                }
            }
            let prev_stitch = partial.last().copied();
            if si > 0 || partial.len() > 1 {
                rval.push(StitchTreeNode::Plain(partial))
            }

            narrator.maybe_log(&format!("other.tag = {}", succ.tag));

            narrator.maybe_log(&format!(
                "child region {} stitch; {}",
                succ.tag,
                if succ.row_increasing {
                    "increasing"
                } else {
                    "decreasing"
                }
            ));

            let cp2 = canyon_prelude.canyon_pre.take().or(prev_stitch.unwrap());

            let node = succ.stitch_(plan, x_scale, cp2, diag);
            rval.push(node);
            narrator.maybe_log(&format!(
                "last stitch of region{} = {:?}",
                succ.tag,
                StitchTree::last_from2(&rval).expect("impossible?")
            ));
        }
        {
            narrator.maybe_log(&format!(
                " cracked_runs.len() = {}",
                cracked_runs.runs.len()
            ));
            let partial = cracked_runs.runs.remove(0);
            if partial.len() > 1 {
                narrator.maybe_log(&format!("after cracks : cracked run {:?}", partial));

                if let Some(tree) =
                    canyon_prelude.maybe_consume_canyon_pre(narrator, diag, partial.first())
                {
                    rval.push(tree);
                }

                rval.push(StitchTreeNode::Plain(partial));
            }
        }

        rval
    }

    pub fn stitch_core<I>(
        &self,
        plan: &super::StitchFillPlan,
        x_scale: f32,
        range: I,
    ) -> StitchTreeNode
    where
        I: Iterator<Item = usize>,
    {
        /*
                {
                    let (x,y) = self.region.debug_diagram_middle();
                    println!("region {},{} ; row_increasing? {}", x, y, self.row_increasing);
                }
        */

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
}

//

pub fn find_index_of_least<T, F>(list: &[T], excluded: &[bool], cmp: F) -> Option<usize>
where
    F: Fn(&T, &T) -> Ordering,
{
    if list.is_empty() {
        return None;
    }
    let mut rval = None;

    for i in 0..list.len() {
        if excluded[i] {
            continue;
        }

        match rval {
            Some(other) => {
                if Ordering::Less == cmp(&list[i], &list[other]) {
                    rval = Some(i)
                }
            }
            None => rval = Some(i),
        }
    }

    rval
}

fn spans_touching(before: &FloodStitchRegion, after: &FloodStitchRegion) -> bool {
    let first_after = after.x_spans[0];
    let last_before = before.x_spans[before.x_spans.len() - 1];

    max(first_after.0, last_before.0) <= min(first_after.1, last_before.1)
}

pub fn touching(before: &FloodStitchRegion, after: &FloodStitchRegion) -> bool {
    before.min_row+before.row_count as i32 == after.min_row && spans_touching(before, after)
}

pub fn degenerate(idea: &FloodStitchIdea) -> bool {
    if idea.region.row_count != 1 {
        return false;
    }

    let x0 = idea.region.x_spans[0];
    if x0.0 < x0.1 {
        return false;
    }

    idea.successors.is_empty() && idea.predecessors.is_empty()
}

pub fn region_comparator_startx_rev0(
    left_to_right: bool,
) -> Box<dyn Fn(&FloodStitchIdea, &FloodStitchIdea) -> Ordering> {
    if !left_to_right {
        Box::new(move |a: &FloodStitchIdea, b: &FloodStitchIdea| {
            let ax = a.region.x_spans[0].0;
            let bx = b.region.x_spans[0].0;
            ax.cmp(&bx)
        })
    } else {
        Box::new(move |a: &FloodStitchIdea, b: &FloodStitchIdea| {
            let ax = a.region.x_spans[0].0;
            let bx = b.region.x_spans[0].0;
            bx.cmp(&ax)
        })
    }
}

pub fn region_comparator_startx_rev<'a>(
    regions: &'a [FloodStitchRegion],
    left_to_right: bool,
) -> Box<dyn Fn(&usize, &usize) -> Ordering + 'a> {
    if !left_to_right {
        Box::new(move |a: &usize, b: &usize| {
            let ax = regions[*a].x_spans[0].0;
            let bx = regions[*b].x_spans[0].0;
            ax.cmp(&bx)
        })
    } else {
        Box::new(move |a: &usize, b: &usize| {
            let ax = regions[*a].x_spans[0].0;
            let bx = regions[*b].x_spans[0].0;
            bx.cmp(&ax)
        })
    }
}

pub fn assemble_contiguous_regions(
    regions: &mut Vec<FloodStitchRegion>,
    region_debug: &mut Option<SVGRegionDebug>,
    scale_info: &Option<ScaleInfo>,
) -> Vec<FloodStitchIdea> {
    let mut handled = vec![false; regions.len()];
    let mut ideas: Vec<FloodStitchIdea> = Vec::new();
    loop {
        let first_idx = find_index_of_least(&regions, &handled, |a, b| a.min_row.cmp(&b.min_row));
        if let Some(first_idx) = first_idx {
            let idea = recurse_region_sequence(&regions, &mut handled, first_idx);
            if !degenerate(&idea) {
                ideas.push(idea)
            } else {
                println!("skipping degenerate region {:?}", idea);
            }
        } else {
            break;
        }
    }

    if let Some(svg) = region_debug.as_mut() {
        for (i, region) in regions.iter().enumerate() {
            let _ = svg.dump_region(region, Some(&format!("{}", i)), scale_info);
        }

        for idea in &ideas {
            let _ = svg.dump_flood_plan(&idea, scale_info);
        }
    }
    ideas
}

pub fn recurse_region_sequence(
    regions: &[FloodStitchRegion],
    handled: &mut Vec<bool>,
    target_idx: usize,
) -> FloodStitchIdea {
    let curr = &regions[target_idx];
    handled[target_idx] = true;

    //let cmp :Box<dyn Fn(&usize,&usize)->Ordering> = region_comparator_startx_rev(regions, true);

    let mut successors: Vec<FloodStitchIdea> = Vec::new();
    {
        let y1 = curr.min_row + curr.row_count as i32;
        let mut successor_indices: Vec<usize> = (0..regions.len())
            .filter(|i: &usize| {
                let r2 = &regions[*i];
                !handled[*i] && r2.min_row == y1 && spans_touching(curr, r2)
            })
            .collect();

        //println!("recurse_region_sequence( #{} )", target_idx);
        if !successor_indices.is_empty() {
            //println!("  successor planning for #{} [{}]", target_idx, successor_indices.len());

            //successor_indices.sort_by(&cmp);

            /*
            println!("  successors:\t{:?})", successor_indices);
            for idx2 in successor_indices.iter() {
                println!("    successor #{} xspan[0].x={}", idx2, regions[*idx2].x_spans[0].0);
            }
            */

            successors.push(recurse_region_sequence(
                regions,
                handled,
                successor_indices.remove(0),
            ));
            while !successor_indices.is_empty() {
                let child_idx = successor_indices.remove(0);
                if !handled[child_idx] {
                    successors.push(recurse_region_sequence(regions, handled, child_idx));
                }
            }
            //successors.reverse();
        }
    }

    let mut predecessors: Vec<FloodStitchIdea> = Vec::new();
    {
        // XXX insufficiently tested code
        let y1 = curr.min_row;
        let mut predecessor_indices: Vec<usize> = (0..regions.len())
            .filter(|&i| {
                let r2 = &regions[i];
                let y2 = r2.min_row + r2.row_count as i32;
                !handled[i] && y2 == y1 && spans_touching(r2, curr)
            })
            .collect();

        if !predecessor_indices.is_empty() {
            println!(
                "  predecessor planning for #{} [{}]",
                target_idx,
                predecessor_indices.len()
            );

            //predecessor_indices.sort_by(&cmp);

            println!("  predecessors:\t{:?}", predecessor_indices);

            for idx2 in predecessor_indices.iter() {
                println!(
                    "    predecessor #{} xspan[0].x={}",
                    idx2, regions[*idx2].x_spans[0].0
                );
            }

            while !predecessor_indices.is_empty() {
                let child_idx = predecessor_indices.remove(0);
                if !handled[child_idx] {
                    predecessors.push(recurse_region_sequence(regions, handled, child_idx));
                }
            }
            //predecessors.reverse();

            if curr.row_count < 2 {
                // XXX ugh
                let row0 = curr.min_row;
                successors.append(&mut predecessors);
                //successors.sort_by(region_comparator_startx_rev0(true));

                if false {
                    let crack_for = |a: &FloodStitchIdea| {
                        let subplan_y_greater = a.region.min_row >= row0;
                        let row9 = if subplan_y_greater {
                            0
                        } else {
                            a.region.row_count - 1
                        };
                        a.crack(|x| x, row9, true)
                    };
                    for x in &successors {
                        println!("crack is {:?} for {:?}", crack_for(x), x)
                    }
                }

                if !predecessors.is_empty() {
                    panic!("I don't know how append() works");
                }
            }
        }
    }

    FloodStitchIdea {
        region: curr.clone(),
        successors,
        predecessors,
        tag: target_idx,
    }
}

/// @deprecated
pub fn sequence_regions(
    regions: Vec<FloodStitchRegion>,
    scale_info: &Option<ScaleInfo>,
    region_debug: &mut Option<SVGRegionDebug>,
) -> Option<(FloodStitchIdea, Vec<FloodStitchRegion>)> {
    let mut handled = vec![false; regions.len()];

    let first_idx = find_index_of_least(&regions, &handled, |a, b| a.min_row.cmp(&b.min_row))?;

    let rval = recurse_region_sequence(&regions, &mut handled, first_idx);

    let n = handled.iter().filter(|&h| !h).count();
    if n > 0 {
        println!("ugh, did not sequence all the regions ({} remaining)", n);
        println!("handled = {:?}", handled);
    }

    if let Some(svg) = region_debug.as_mut() {
        for (i, region) in regions.iter().enumerate() {
            let _ = svg.dump_region(region, Some(&format!("{}", i)), scale_info);
        }

        let _ = svg.dump_flood_plan(&rval, scale_info);
    }

    let orphans = regions
        .into_iter()
        .enumerate()
        .filter(|(i, _r)| !handled[*i])
        .map(|(_i, r)| r)
        .collect();

    Some((rval, orphans))
}

#[cfg(test)]
mod test {
    use crate::flood_fill::test::tatami4;
    use canyon_navigator::CanyonGeometryPlus;
    use flood_fill::FloodStitchRegion;
    use flood_stitch_plan::{recurse_region_sequence, spans_touching};
    use pixel_run::PixelRun;
    use svg_diag::SVGCanyonDiagram;
    use tests::{dump_stitches, rectangular_pixel_run};
    use Narrator;

    #[test]
    fn test_touching_1() {
        let pr1 = PixelRun {
            row: 0,
            min_x: 10,
            max_x: 20,
        };
        let pr2 = PixelRun {
            row: 1,
            min_x: 9,
            max_x: 9,
        };
        let pr3 = PixelRun {
            row: 1,
            min_x: 10,
            max_x: 10,
        };
        let pr4 = PixelRun {
            row: 1,
            min_x: 20,
            max_x: 20,
        };
        let pr5 = PixelRun {
            row: 1,
            min_x: 21,
            max_x: 21,
        };

        assert_eq!(
            spans_touching(
                &FloodStitchRegion::new(&[pr1]),
                &FloodStitchRegion::new(&[pr2])
            ),
            false
        );
        assert_eq!(
            spans_touching(
                &FloodStitchRegion::new(&[pr1]),
                &FloodStitchRegion::new(&[pr3])
            ),
            true
        );
        assert_eq!(
            spans_touching(
                &FloodStitchRegion::new(&[pr1]),
                &FloodStitchRegion::new(&[pr4])
            ),
            true
        );
        assert_eq!(
            spans_touching(
                &FloodStitchRegion::new(&[pr1]),
                &FloodStitchRegion::new(&[pr5])
            ),
            false
        );
    }

    #[test]
    fn test_successor_tail_1() {
        let r0 = FloodStitchRegion::new(&rectangular_pixel_run(10, 20, 0, 10));
        let r1 = FloodStitchRegion::new(&rectangular_pixel_run(10, 15, 10, 20));

        let regions = [r0, r1];
        let mut handled = vec![false; regions.len()];
        let idea = recurse_region_sequence(&regions, &mut handled, 0);

        assert_eq!(idea.tag, 0);
        assert_eq!(idea.successors.len(), 1);

        let plan = idea.into_plan(true, true);

        let pitch = 1.0;
        let cracks = plan.cracked_runs_for_row(
            plan.region.row_count - 1,
            pitch,
            true,
            &tatami4(pitch),
            &mut Narrator::new("/tmp/narrator_test_successor_tail.txt"),
        );

        assert_eq!(cracks.subregions.len(), 1);
        assert_eq!(cracks.subregions[0].row_increasing, true);

        let node = plan.stitch_(
            &tatami4(pitch),
            pitch,
            CanyonGeometryPlus::None,
            &mut SVGCanyonDiagram::none(),
        );

        dump_stitches(node);
    }

    /* not yet smart enough to tail this case
    #[test]
    fn test_successor_tail_2()
    {
        let r0 = FloodStitchRegion::new(&rectangular_pixel_run(10, 20, 0, 10));
        let r1 = FloodStitchRegion::new(&rectangular_pixel_run(10, 15, 10, 20));

        let regions = [r0, r1];
        let mut handled = vec![false; regions.len()];
        let idea = recurse_region_sequence(&regions, &mut handled, 0);

        assert_eq!(idea.tag, 0);
        assert_eq!(idea.successors.len(), 1);

        let plan = idea.into_plan(false, true);

        let pitch = 1.0;
        let cracks = plan.cracked_runs_for_row(plan.region.row_count-1, pitch, true, &tatami4(pitch), &mut Narrator::new("/tmp/narrator_test_successor_tail.txt"));

        assert_eq!(cracks.subregions.len(), 1);
        assert_eq!(cracks.subregions[0].row_increasing, true);

        let node = plan.stitch_(None, &tatami4(pitch), pitch, None, &mut SVGCanyonDiagram::none());

        dump_stitches(node);
    }
    */
}
