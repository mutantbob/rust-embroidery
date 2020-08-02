use std::fmt::{Debug, Formatter};
use std::cmp::{max,min,Ordering};
use flood_fill::{L2, ScaleInfo, FloodStitchRegion};
use ::{Narrator, StitchFillPlan};
use canyon_navigator::{CanyonGeometry, CanyonPrelude};
use svg_diag::{SVGCanyonDiagram, SVGRegionDebug};
use ImageToWorld;

pub enum StitchTreeNode
{
    Empty,
    Plain(Vec<(f32,f32)>),
    Canyon(Vec<(f32,f32)>),
    SubRegion(usize, StitchTree),
}

impl StitchTreeNode
{
    pub fn count_points(&self)
        ->usize
    {
        match self {
            StitchTreeNode::Empty => 0,
            StitchTreeNode::Plain(points)
            |StitchTreeNode::Canyon(points) => points.len(),
            StitchTreeNode::SubRegion(_, tree) => {
                tree.nodes.iter()
                    .map(|n| n.count_points())
                    .sum()
            }
        }
    }

    pub fn ref_last_point(&self)
        ->Option<&(f32,f32)>
    {
        match self {
            StitchTreeNode::Empty => None,
            StitchTreeNode::Plain(points)
            |StitchTreeNode::Canyon(points) => points.last(),
            StitchTreeNode::SubRegion(_, tree) => {
                for node in &tree.nodes {
                    if let Some(p) = node.ref_last_point() {
                        return Some(p)
                    }
                }
                None
            }
        }
    }

    pub fn last_point(&self)
        ->Option<(f32,f32)>
    {
        self.ref_last_point().map(|&xy| xy)
    }

    pub fn transfer(self, dst: &mut Vec<(f32,f32)> )
    {
        match self {
            StitchTreeNode::Empty => {},
            StitchTreeNode::Plain(mut points)
            |StitchTreeNode::Canyon(mut points) => {
                dst.append(&mut points)
            },
            StitchTreeNode::SubRegion(_tag, tree)  => {
                tree.transfer(dst)
            },
        }
    }

    pub fn as_subregion(&self) -> Option<(usize, &StitchTree)>
    {
        match self {
            StitchTreeNode::SubRegion(tag, tree) => Some( (*tag, tree) ),
            _ => None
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

impl Debug for StitchTreeNode
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            StitchTreeNode::Empty => {f.write_str("Empty")},
            StitchTreeNode::Plain(points) => {f.write_fmt(format_args!("Plain({:?})", points))},
            StitchTreeNode::Canyon(points) => {f.write_fmt(format_args!("Canyon({:?})", points))},
            StitchTreeNode::SubRegion(tag, tree) => {
                f.debug_tuple("SubRegion").field(tag).field(tree).finish()
            },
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

#[derive(Debug)]
pub struct StitchTree
{
    pub nodes: Vec<StitchTreeNode>,
}

impl StitchTree
{
    pub fn new()
        ->StitchTree
    {
        StitchTree {
            nodes: Vec::new(),
        }
    }

    pub fn push(&mut self, elt: StitchTreeNode)
    {
        self.nodes.push(elt);
    }

    pub fn last(&self)
        -> Option<(f32,f32)>
    {
        for node in self.nodes.iter().rev() {
            if let Some(p) = node.last_point() {
                return Some(p)
            }
        }
        None
    }

    pub fn last_from2(nodes: &Vec<StitchTreeNode>)
        ->Option<(f32,f32)>
         // where
     // I:IntoIterator<Item=StitchTreeFlavor>,
     // <I as std::iter::IntoIterator>::IntoIter: std::iter::DoubleEndedIterator

    {
        let iter = nodes.into_iter();
        for node in iter.rev() {
            if let Some(p) = node.last_point() {
                return Some(p)
            }
        }
        None
    }

    pub fn transfer(self, dst: &mut Vec<(f32,f32)>)
    {
        for node in self.nodes {
            node.transfer(dst);
        }
    }

    pub fn count_points(&self)
        -> usize
    {
        self.nodes.iter()
            .map(|n| n.count_points())
            .sum()
    }
}

//

#[derive(Debug)]
pub struct FloodStitchPlan
{
    pub region: FloodStitchRegion,
    pub row0_left_to_right: bool, // what direction would a forward stitch of region.min_row go?
    pub successors: Vec<FloodStitchPlan>, // the stuff to stitch after we stitch our core, or maybe before if we're reversed.
    pub predecessors: Vec<FloodStitchPlan>, // the stuff to stitch before we stitch our core
    pub tag: usize, // just used in debugging
}

impl FloodStitchPlan
{
    pub fn new(region:FloodStitchRegion, row0_left_to_right: bool, tag: usize) -> FloodStitchPlan
    {
        FloodStitchPlan {
            region,
            row0_left_to_right,
            successors: Vec::new(),
            predecessors: Vec::new(),
            tag,
        }
    }

    pub fn ends_left_to_right(&self) -> bool
    {
        let nrows = self.region.row_count;
        self.row_left_to_right(nrows-1)
    }

    pub fn row_left_to_right(&self, row:usize) ->bool
    {
        self.row0_left_to_right == (row%2==0)
    }

    pub fn crack_top<F>(&self, x_mapping: F, row_increasing:bool) -> (f32, CrackDirection)
        where F:Fn(i32)->f32
    {
        self.crack(x_mapping, row_increasing, 0)
    }

    pub fn crack<F, T>(&self, x_mapping: F, row_increasing:bool, row: usize) -> (T, CrackDirection)
        where F:Fn(i32)->T
    {
        let l2r = self.row_left_to_right(row);
        let span = self.region.x_spans[row];

        let (col,dir) = if row_increasing != l2r {
            (span.1+1, CrackDirection::OrLesser)
        } else {
            (span.0, CrackDirection::OrGreater)
        };
        //println!(" crack: top row {} goes from {} to {}", row, span.0, span.1);

        println!(" crack = {} for plan tag={:?}; row{:?}; l2r={:?}, row_increasing={}", col, self.tag, row, l2r, row_increasing);
        (x_mapping(col), dir)
    }

    pub fn stitch(&self, point_list: &mut Vec<(f32,f32)>, plan: &super::StitchFillPlan, row_increasing: bool, x_scale:f32,
                  canyon_pre: Option<((f32,f32),CanyonGeometry)>,
                  diag:&mut SVGCanyonDiagram)
    {
        let tree = self.stitch_(point_list.last().map(|&xy|xy), plan, row_increasing, x_scale, canyon_pre, diag);
        tree.transfer(point_list);
    }

    pub fn stitch_(&self, prev_stitch_point: Option<(f32, f32)>, plan: &StitchFillPlan, row_increasing: bool, x_scale: f32, canyon_pre: Option<((f32, f32), CanyonGeometry)>, diag: &mut SVGCanyonDiagram)
        -> StitchTreeNode
    {
        println!("stitch_({:?},\n    {:?},\n    {}, {}, {:?}, ) for {}",
                 prev_stitch_point, plan, row_increasing, x_scale, canyon_pre, self.tag);

        let nodes: Vec<StitchTreeNode> = if !row_increasing {
            self.stitch_backward(prev_stitch_point, plan, x_scale, canyon_pre, diag)
        } else {
            self.stitch_forward(prev_stitch_point, plan, x_scale, canyon_pre, diag)
        };

        StitchTreeNode::SubRegion(self.tag, StitchTree {
            nodes,
        })
    }

    pub fn first_stitch_point<F>(&self, y_mapping:F, x_scale:f32, row_increasing: bool) -> (f32,f32)
        where F: Fn(usize) -> f32
    {
        let row =
            if row_increasing {
                0
            } else {
                self.region.row_count-1
            };
        let left_to_right = self.row_left_to_right(row);
        let x = if left_to_right {
            self.region.x_spans[row].0
        } else {
            self.region.x_spans[row].1
        };
        let x = x as f32*x_scale;

        let y = y_mapping(row + self.region.min_row as usize);

        println!("first_stitch_point = {},{}; row={}", x,y, row);

        (x, y)
    }

    pub fn stitch_forward(&self, prev_stitch_point: Option<(f32,f32)>, plan: &super::StitchFillPlan, x_scale:f32,
                          canyon_pre: Option<((f32,f32),CanyonGeometry)>,
                          diag:&mut SVGCanyonDiagram)
                          ->Vec<StitchTreeNode>
    {
        let row_increasing=true;
        let mut narrator:Narrator = Narrator::new(&format!("/tmp/narrator_region{}.txt", self.tag));

        narrator.maybe_log(&format!("forward_{} {{", self.tag));
        narrator.maybe_log(&format!("  prev_stitch_point = {:?}", prev_stitch_point));

        {
            let (x,y) = self.region.debug_diagram_middle();
            narrator.maybe_log(&format!("region {},{}", x, y));
        }

        let mut canyon_pre = self.combine_canyon_prelude_forward(prev_stitch_point, canyon_pre, &mut narrator, &ImageToWorld::new(x_scale, plan.pitch));


        let mut rval = Vec::<StitchTreeNode>::new();
        /*if let Some(prev) = prev_stitch_point {
            rval.push( self.stitch_cracked_pre_run(plan, row_increasing, x_scale, prev.0, prev.1) );
        }*/

        if self.region.row_count>1 {
            {
                let cracked_runs = self.cracked_runs_for_row(0, x_scale, plan, row_increasing, &mut narrator);

                narrator.maybe_log(&format!("cracked_runs_for_row(0,...) = {:?}", cracked_runs));
                let mut points = self.stitch_cracked_and_others(plan, x_scale, cracked_runs, &mut narrator, canyon_pre, diag, &self.predecessors,
                                                                row_increasing == self.row_left_to_right(0));
                narrator.maybe_log(&format!("stitches = {:?}", points));
                rval.append(&mut points);
                canyon_pre = None;
            }
            // XXX what if there is only one row, and there are successors and predecessors?
            narrator.maybe_log(&format!("stitch_core ..{}", self.region.row_count - 1));
            rval.push(self.stitch_core(plan, x_scale, 1..(self.region.row_count - 1), row_increasing));

            narrator.maybe_log(&format!("ends_left_to_right={};\t row[{}].left_to_right={}",
                                        self.ends_left_to_right(), self.region.row_count - 1, self.row_left_to_right(self.region.row_count - 1)));
            {
                let cracked_runs = self.cracked_runs_for_row(self.region.row_count - 1, x_scale, plan, row_increasing, &mut narrator);

                rval.append(&mut self.stitch_cracked_and_others(plan, x_scale, cracked_runs, &mut narrator, canyon_pre, diag,
                                                                &self.successors, row_increasing == self.row_left_to_right(self.region.row_count-1)));
            }
        } else {

            let cracked_runs = self.cracked_runs_for_row(0, x_scale, plan, row_increasing, &mut narrator);

            rval.append(&mut self.stitch_cracked_and_others(plan, x_scale, cracked_runs, &mut narrator, canyon_pre, diag, &self.successors,
                                                            row_increasing== self.row_left_to_right(0)));
        }

        narrator.maybe_log(&format!("}}{}", self.tag));

        rval
    }

    pub fn cracked_runs_for_row(&self, row: usize, x_scale:f32, plan: &super::StitchFillPlan, row_increasing:bool, narrator: &mut Narrator) -> Vec<Vec<(f32,f32)>>
    {
        println!("cracked_runs_for_row({},...);  [{}+{}) in region {}", row, self.region.min_row, self.region.row_count as i32, self.tag);
        let cracks = self.cracks_for_row(row, x_scale, row_increasing, narrator);

        self.cracked_runs_for_row_2(row, x_scale, plan, &cracks, row_increasing)
    }

    #[allow(clippy::collapsible_if)]
    pub fn cracks_for_row(&self, subrow: usize, x_scale: f32, row_increasing: bool, narrator: &mut Narrator) -> Vec<(f32, CrackDirection)> {
        let at_final_row = subrow + 1;
        let at_first_row = subrow == 0;
        let others:Box<dyn Iterator<Item=&FloodStitchPlan>> = if at_final_row == self.region.row_count {
            if at_first_row {
                //panic!("I don't handle the 1-line case yet")
                Box::new(self.predecessors.iter().chain(self.successors.iter()))
            } else {
                Box::new(self.successors.iter())
            }
        } else {
            if at_first_row {
                Box::new(self.predecessors.iter())
            } else {
                panic!("cracking in the middle makes no sense")
            }
        };

        let mut cracks: Vec<(f32, CrackDirection)> = others
            .map(|subplan| {
                let row_a = subrow as i32+self.region.min_row;
                let subplan_y_greater = row_a < subplan.region.min_row;
                let other_row = if subplan_y_greater { 0 } else { subplan.region.row_count - 1 };
                narrator.maybe_log(&format!("row={}; other_row={}", subrow, other_row));
                let rval = subplan.crack(|col| col as f32 * x_scale, row_increasing!=subplan_y_greater, other_row);
                narrator.maybe_log(&format!("crack_top for #{} is {:?}", subplan.tag, rval));

                rval
            }
            )
            .collect();

        if !row_increasing {
            cracks.reverse();
        }

        println!("row_increasing={}; cracks={:?}", row_increasing, &cracks);
        audit_directions(&cracks.iter()
                             .map(|(x, _cd)| (*x,0.0)).collect(), &cracks);

        cracks
    }

    pub fn cracked_runs_for_row_2(&self, row: usize, x_scale:f32, plan: &super::StitchFillPlan, cracks:&[(f32,CrackDirection)], row_increasing:bool)
        ->Vec<Vec<(f32,f32)>>
    {
        use super::stitch_horiz_run2;

        let mut first_row_points = Vec::new();
        let plan_row = self.region.min_row + row as i32; // the row relative to the stitch plan
        if true {
            self.stitch_a_row(row, plan, x_scale, row_increasing, &mut first_row_points);
        } else {
            let first_left_to_right = self.row_left_to_right(row as usize) == row_increasing;
            println!("region{} : row[{}].left_to_right = {}", self.tag, row, first_left_to_right);
            let (x1, x2) = self.region.x_spans[row];
            let x2 = 1 + x2;
            let (x1, x2) = if first_left_to_right { (x1, x2) } else { (x2, x1) };
            let (x1, x2) = (x1 as f32 * x_scale, x2 as f32 * x_scale);
            stitch_horiz_run2(&mut first_row_points, x1, x2, -plan_row, plan, true, true);
        }

        let rval = crack_stitch_points(&first_row_points, &cracks);

        if true {
            println!("cracks for row {} = {:?}", plan_row, cracks);
            println!("result = {:?}", rval);
        }

        if rval.len() != cracks.len()+1 {
            panic!("wrong cracks ; {} != {}+1", rval.len(), cracks.len())
        }

        rval
    }

    pub fn stitch_backward(&self, prev_stitch_point: Option<(f32, f32)>, plan: &super::StitchFillPlan, x_scale:f32,
                           canyon_pre: Option<((f32,f32),CanyonGeometry)>,
                           diag:&mut SVGCanyonDiagram)
        ->Vec<StitchTreeNode>
    {
        let row_increasing = false;

        let mut narrator: Narrator = Narrator::new(&format!("/tmp/narrator_region{}.txt", self.tag));

        narrator.maybe_log(&format!("backward_{} {{", self.tag));
        narrator.maybe_log(&format!("  prev_stitch_point = {:?}", prev_stitch_point));

        let cracked_runs = self.cracked_runs_for_row(self.region.row_count - 1, x_scale, plan, row_increasing, &mut narrator);

        let canyon_pre: Option<((f32, f32), CanyonGeometry)> = self.combine_canyon_prelude_backward(prev_stitch_point, canyon_pre, &mut narrator, &ImageToWorld::new(x_scale, plan.pitch));

        let mut rval: Vec<StitchTreeNode> = Vec::new();
        if self.region.row_count>1 {
            rval.append(&mut self.stitch_cracked_and_others(plan, x_scale, cracked_runs, &mut narrator, canyon_pre, diag,
                                                            &self.successors, row_increasing == self.row_left_to_right(self.region.row_count-1)));

            rval.push(self.stitch_core(plan, x_scale, (1..self.region.row_count - 1).rev(), row_increasing));
            narrator.maybe_log(&format!("stitched core of region tag={}", self.tag));

            narrator.maybe_log(&format!("crack_top = {:?} , crack mirror={:?}; \tlast stich = {:?}",
                                        self.crack_top(|x| x as f32 * x_scale, row_increasing),
                                        self.crack_top(|x| x as f32 * x_scale, !row_increasing),
                                        StitchTree::last_from2(&rval)
            ));

            {
                narrator.maybe_log(&format!("ends_left_to_right={};\t row[{}].left_to_right={}",
                                            self.ends_left_to_right(), 0, self.row_left_to_right(0)));
                let cracked_runs = self.cracked_runs_for_row(0, x_scale, plan, row_increasing, &mut narrator);

                rval.append(&mut self.stitch_cracked_and_others(plan, x_scale, cracked_runs, &mut narrator, None, diag, &self.predecessors,
                                                                row_increasing == self.row_left_to_right(0)));
            }
        } else {
            //panic!("some reason");
            let cracked_runs = self.cracked_runs_for_row(0, x_scale, plan, row_increasing, &mut narrator);

            rval.append(&mut self.stitch_cracked_and_others(plan, x_scale, cracked_runs, &mut narrator, canyon_pre, diag, &self.successors,
                                                            row_increasing == self.row_left_to_right(0)));
        }

        narrator.maybe_log(&format!("}}{}", self.tag));

        rval
    }

    fn combine_canyon_prelude_forward(&self, prev_stitch_point: Option<(f32, f32)>, canyon_pre: Option<((f32, f32), CanyonGeometry)>, narrator: &mut Narrator, scale:&ImageToWorld) -> Option<((f32, f32), CanyonGeometry)> {
        match canyon_pre {
            None => match prev_stitch_point {
                None => {
                    narrator.maybe_log("no canyon_pre");
                    None
                },
                Some(xy) => {
                    narrator.maybe_log(&format!("canyon_pre := ({:?}, from_root_region({:?})", xy, self.region));
                    let region = &self.region;
                    let y2 = scale.y_for(-region.min_row);
                    narrator.maybe_log(&format!(" compare {} to {}", xy.1, y2));
                    let increasing = xy.1 < y2 as f32;
                    Some((xy, CanyonGeometry::from_root_region(&self, increasing)))
                },
            },
            Some((start_xy, canyon_pre)) => {
                narrator.maybe_log(&format!("canyon_pre := ({:?}, canyon_pre.concatenated(from_root_region({:?})) )", start_xy, self.region));

                Some((start_xy, canyon_pre.concatenated(self)))
            },
        }
    }

    fn combine_canyon_prelude_backward(&self, prev_stitch_point: Option<(f32, f32)>, canyon_pre: Option<((f32, f32), CanyonGeometry)>, narrator: &mut Narrator, scale:&ImageToWorld) -> Option<((f32, f32), CanyonGeometry)> {
        match canyon_pre {
            None => match prev_stitch_point {
                None => {
                    narrator.maybe_log("no canyon_pre");
                    None
                },
                Some(xy) => {
                    narrator.maybe_log(&format!("canyon_pre := ({:?}, from_root_region({:?})", xy, self.region));
                    let increasing = xy.0 <= scale.y_for(self.region.min_row);
                    Some((xy, CanyonGeometry::from_root_region(&self, increasing)))
                },
            },
            Some((start_xy, canyon_pre)) => {
                narrator.maybe_log(&format!("canyon_pre := ({:?}, canyon_pre.preconcatenated(from_root_region({:?})) )", start_xy, self.region));

                Some((start_xy, canyon_pre.preconcatenated(self)))
            },
        }
    }

/*
    fn stitch_cracked_and_successors(&self, plan: &StitchFillPlan, row_increasing: bool, x_scale: f32, mut cracked_runs: Vec<Vec<(f32,f32)>>,
                                     narrator: & mut Narrator, canyon_pre : Option<((f32,f32),CanyonGeometry)>, diag: &mut SVGCanyonDiagram)
        ->Vec<StitchTreeNode>
    {
        if row_increasing {
            // see if we can fudge the crack list to prevent a backstitch
            self.maybe_fudge_final_crack(row_increasing, x_scale, &mut cracked_runs, narrator)
        }

        let mut canyon_prelude = CanyonPrelude::new(x_scale, plan.pitch, canyon_pre);

        let mut rval = Vec::new();

        narrator.maybe_log(&format!("stitch_cracked_and_successors(..., canyon_pre = {:?} )", &canyon_prelude.canyon_pre));
        for si in 0..self.successors.len() {
            let partial = cracked_runs.remove(0);
            narrator.maybe_log(&format!("successor#{} : cracked run {:?}", si, partial));
            if si > 0 || partial.len() > 1 {
                let (_,tree) = canyon_prelude.maybe_consume_canyon_pre(narrator, diag, partial.first());
                rval.push(tree);
                rval.push(StitchTreeNode::Plain(partial));
            }

            let succ = &self.successors[si];
            narrator.maybe_log(&format!("successor.tag = {}", succ.tag));

            let child_row_increasing = row_increasing && si+1>=self.successors.len() && cracked_runs[0].len()<=1; // XXX this is different between the two flavors
            narrator.maybe_log(&format!("region {} stitch; {}", succ.tag, if child_row_increasing {"increasing"} else {"decreasing"}));

            let node = succ.stitch_(StitchTree::last_from2(&rval), plan, child_row_increasing, x_scale, canyon_prelude.canyon_pre.take(), diag);
            rval.push(node);
            let last2:Option<(f32,f32)> = StitchTree::last_from2(&rval);
            narrator.maybe_log(&format!("last stitch of region{} = {:?}", succ.tag, last2.expect("impossible?")));
        }
        {
            let partial = cracked_runs.remove(0);
            if partial.len() > 1 {
                narrator.maybe_log(&format!("after cracks : cracked run {:?}", partial));

                let (_, tree) = canyon_prelude.maybe_consume_canyon_pre(narrator, diag, partial.first());
                rval.push(tree);

                rval.push(StitchTreeNode::Plain(partial));
            }
        }

        rval
    }
*/

    fn stitch_cracked_and_others(&self, plan: &StitchFillPlan, x_scale: f32, mut cracked_runs: Vec<Vec<(f32, f32)>>,
                                 narrator: & mut Narrator, canyon_pre : Option<((f32,f32),CanyonGeometry)>, diag: &mut SVGCanyonDiagram, predecessors: &[FloodStitchPlan], left_to_right:bool)
        ->Vec<StitchTreeNode>
    {
        if cracked_runs.len() != predecessors.len()+1 {
            panic!("cracked_runs.len() != others.len()+1 ; {} != {}+1", cracked_runs.len(), predecessors.len());
        }

        /*if row_increasing {
            // see if we can fudge the crack list to prevent a backstitch
            self.maybe_fudge_final_crack(row_increasing, x_scale, &mut cracked_runs, narrator) // this operates on successors
        }*/

        let mut canyon_prelude = CanyonPrelude::new(x_scale, plan.pitch, canyon_pre);

        let mut rval = Vec::new();

        narrator.maybe_log(&format!("stitch_cracked_and_predecessors(... )", ));
        narrator.maybe_log( &format!("predecessors.len()={}; cracked_runs.len()={}", predecessors.len(), cracked_runs.len()));
        for si in 0..predecessors.len() {
            let partial = cracked_runs.remove(0);
            narrator.maybe_log(&format!("predecessor#{} : cracked run {:?}", si, partial));
            if si > 0 || partial.len() > 1 {
                let (_,tree) = canyon_prelude.maybe_consume_canyon_pre(narrator, diag, partial.first());
                rval.push(tree);
                rval.push(StitchTreeNode::Plain(partial))
            }

            let child_idx = if left_to_right { si } else { predecessors.len()-1-si};

            let succ = &predecessors[child_idx];
            narrator.maybe_log(&format!("predecessor.tag = {}", succ.tag));

            let child_y_lesser = succ.region.min_row+succ.region.row_count as i32 <= self.region.min_row;
            let last_crack = si + 1 >= predecessors.len();
            let no_stitches_after_crack = last_crack && match cracked_runs.len() {
                0 => true,
                1 => cracked_runs[0].is_empty(),
                _ => false
            };
            let child_row_increasing = if child_y_lesser { !no_stitches_after_crack } else { no_stitches_after_crack };
            narrator.maybe_log(&format!("child region {} stitch; {}", succ.tag, if child_row_increasing {"increasing"} else {"decreasing"}));

            let node = succ.stitch_(StitchTree::last_from2(&rval), plan, child_row_increasing, x_scale, canyon_prelude.canyon_pre.take(), diag);
            rval.push(node);
            narrator.maybe_log(&format!("last stitch of region{} = {:?}", succ.tag, StitchTree::last_from2(&rval).expect("impossible?")));
        }
        {
            narrator.maybe_log(&format!(" cracked_runs.len() = {}", cracked_runs.len()));
            let partial = cracked_runs.remove(0);
            if partial.len() > 1 {
                narrator.maybe_log(&format!("after cracks : cracked run {:?}", partial));

                let (_,tree) = canyon_prelude.maybe_consume_canyon_pre(narrator, diag, partial.first());
                rval.push(tree);

                rval.push(StitchTreeNode::Plain(partial));
            }
        }

        rval
    }

    fn maybe_fudge_final_crack(&self, row_increasing: bool, x_scale: f32, cracked_runs: &mut Vec<Vec<(f32,f32)>>, narrator: &mut Narrator) {
        if let Some(omega) = self.successors.last() {
            let lci = cracked_runs.len() - 1;
            if cracked_runs[lci].len() > 1 {
                let (first_stitch_x, _) = omega.first_stitch_point(|_y| std::f32::NAN, x_scale, row_increasing);
                let (last_stitch_x,_) = *cracked_runs[lci].last().unwrap();
                narrator.maybe_log(&format!("maybe adjust final crack; abs({}-{}) = {}",
                                            first_stitch_x, last_stitch_x, (first_stitch_x - last_stitch_x).abs()));
                const DANGLING_TOLERANCE: f32 = 1.;
                if (first_stitch_x - last_stitch_x).abs() < DANGLING_TOLERANCE {
                    while cracked_runs[lci].len() > 1 {
                        cracked_runs[lci].remove(0);
                        let xy = cracked_runs[lci][0];
                        cracked_runs[lci - 1].push(xy);
                    }
                }
            }
        }
    }

    // sometimes the previous region ends in the middle of the first scanline of the current region,
    // and we have to insert some stitches to bridge the exit of the previous and the start of the current
    fn stitch_cracked_pre_run(&self, plan: &StitchFillPlan, row_increasing: bool, x_scale: f32, prev_x: f32, prev_y: f32)
                              -> StitchTreeNode
    {
        let row = 0;
        let (x1, y1) = self.first_stitch_point(|row| plan.y_for_row(self.region.min_row + row as i32), x_scale, row_increasing);
        if L2(x1 - prev_x, y1 - prev_y) > 4. {
            // that jump from previous to this row is long enough that we should do something about it.
            let dir = if self.row_left_to_right(row) {
                CrackDirection::OrLesser
            } else {
                CrackDirection::OrGreater
            };
            let cracks: Vec<(f32, CrackDirection)> = vec![(prev_x, dir)];
            let mut runs = self.cracked_runs_for_row_2(row, x_scale, plan, &cracks, row_increasing);
            //println!("previous stitched point {},{}", prev_x, prev_y);
            //println!("stitch_cracked_pre_run;\t{:?};\t{:?}", &cracks, runs);
            let mut run: Vec<(f32, f32)> = runs.remove(0);
            run.reverse();
            run.pop();

            StitchTreeNode::Plain(run)
        } else {
            StitchTreeNode::Empty
        }
    }


    pub fn stitch_core<I>(&self, plan: &super::StitchFillPlan, x_scale:f32, range:I, row_increasing:bool)
        -> StitchTreeNode
        where I:Iterator<Item=usize>
    {
/*
        {
            let (x,y) = self.region.debug_diagram_middle();
            println!("region {},{} ; row_increasing? {}", x, y, self.row_increasing);
        }
*/

        let mut point_list = Vec::new();
        for i in range {
            self.stitch_a_row(i, plan, x_scale, row_increasing, &mut point_list);
        }

        StitchTreeNode::Plain(point_list)
    }

    fn stitch_a_row(&self, i: usize, plan: &StitchFillPlan, x_scale: f32, row_increasing: bool, mut point_list: &mut Vec<(f32, f32)>) {
        use super::stitch_horiz_run2;

        let xspan = self.region.x_spans[i];

        let mut x1 = xspan.0 as f32 * x_scale;
        let mut x2 = (xspan.1 + 1) as f32 * x_scale;
        let left_to_right = self.row_left_to_right(i) == row_increasing;
        if !left_to_right {
            let tmp = x1;
            x1 = x2;
            x2 = tmp;
        }
        let row = i as i32 + self.region.min_row;
        stitch_horiz_run2(&mut point_list, x1, x2, -row, plan, true, true);
    }
}

//

pub fn find_index_of_least<T,F>(list: &Vec<T>, cmp: F ) ->Option<usize>
where
    F: Fn(&T,&T)->Ordering,
{
    if list.len()<1 {
        return None;
    }
    let mut rval = 0;

    for i in 1..list.len() {
        if let Ordering::Less = cmp(&list[i], &list[rval]) {
            rval = i;
        }
    }

    Some(rval)
}

fn touching(before: &FloodStitchRegion, after: &FloodStitchRegion) -> bool
{
    let first_after = after.x_spans[0];
    let last_before = before.x_spans[before.x_spans.len() - 1];

    max(first_after.0, last_before.0) < min(first_after.1, last_before.1)
}

pub fn region_comparator_startx_rev<'a>(regions: &'a Vec<FloodStitchRegion>, ends_left_to_right:bool) -> Box<dyn Fn(&usize, &usize) -> Ordering + 'a>
{
    if !ends_left_to_right {
        Box::new(move |a:&usize,b:&usize| {
            let ax = regions[*a].x_spans[0].0;
            let bx = regions[*b].x_spans[0].0;
            ax.cmp(&bx)
        })
    } else {
        Box::new(move |a:&usize,b:&usize| {
            let ax = regions[*a].x_spans[0].0;
            let bx = regions[*b].x_spans[0].0;
            bx.cmp(&ax)
        })
    }
}

pub fn recurse_region_sequence(regions: &Vec<FloodStitchRegion>, handled:&mut Vec<bool>, target_idx: usize, row0_left_to_right:bool)
    ->FloodStitchPlan
{
    let curr = & regions[target_idx];
    handled[target_idx] = true;

    let mut rval:FloodStitchPlan;
    {
        let y1 = curr.min_row + curr.row_count as i32;
        let mut successor_indices:Vec<usize> = (0..regions.len())
            .filter(|i:&usize| {
                let r2 = &regions[*i];
                !handled[*i] && r2.min_row == y1 && touching(curr, r2)
            })
            .collect();

        println!("recurse_region_sequence( #{} )", target_idx);
        rval = FloodStitchPlan::new(curr.clone(), row0_left_to_right, target_idx );
        if successor_indices.len()>0 {

            let ends_left_to_right = rval.ends_left_to_right();
            println!("  successor planning for #{} [{}]; ends_left_to_right={}", target_idx, successor_indices.len(), ends_left_to_right);
            let cmp :Box<dyn Fn(&usize,&usize)->Ordering> = region_comparator_startx_rev(regions, ends_left_to_right);

            successor_indices.sort_by(|a,b|cmp(a,b));

            println!("  successors:\t{:?})", successor_indices);
            for idx2 in successor_indices.iter() {
                println!("    successor #{} xspan[0].x={}", idx2, regions[*idx2].x_spans[0].0);
            }

            let mut successors :Vec<FloodStitchPlan> = Vec::new();
            successors.push(recurse_region_sequence(regions, handled, successor_indices.remove(0), !ends_left_to_right));
            while successor_indices.len() > 0 {
                let child_idx = successor_indices.remove(0);
                if !handled[child_idx] {
                    successors.push(recurse_region_sequence(regions, handled, child_idx, !ends_left_to_right));
                }
            }
            successors.reverse();
            rval.successors.append(&mut successors);

        }
    }

    {// XXX insufficiently tested code
        let y1 = curr.min_row;
        let mut predecessor_indices : Vec<usize> = (0..regions.len())
            .filter(|&i| {
                let r2 = &regions[i];
                let y2 = r2.min_row + r2.row_count as i32;
                !handled[i] && y2 == y1 && touching(r2, curr)
            })
            .collect();

        if 0 < predecessor_indices.len() {
            let starts_left_to_right = rval.row0_left_to_right;
            println!("  predecessor planning for #{} [{}]; starts_left_to_right={}", target_idx, predecessor_indices.len(), starts_left_to_right);

            let cmp :Box<dyn Fn(&usize,&usize)->Ordering> = region_comparator_startx_rev(regions, starts_left_to_right);

            predecessor_indices.sort_by(cmp);

            println!("  predecessors:\t{:?}", predecessor_indices);

            for idx2 in predecessor_indices.iter() {
                println!("    predecessor #{} xspan[0].x={}", idx2, regions[*idx2].x_spans[0].0);
            }

            let mut predecessors: Vec<FloodStitchPlan> = Vec::new();
            while predecessor_indices.len()>0 {
                let child_idx = predecessor_indices.remove(0);
                if !handled[child_idx] {
                    predecessors.push(recurse_region_sequence(regions, handled, child_idx, !starts_left_to_right));
                }
            }
            predecessors.reverse();

            if rval.region.row_count<2 {
                // XXX ugh
                let row0 = rval.region.min_row;
                let crack_for = |a:&FloodStitchPlan| {
                    let subplan_y_greater = a.region.min_row >= row0;
                    let row9 = if subplan_y_greater {
                        0
                    } else {
                        a.region.row_count - 1
                    };
                    a.crack(|x|x, !subplan_y_greater, row9)
                };
                rval.successors.append(&mut predecessors);
                rval.successors.sort_by(|a:&FloodStitchPlan,b:&FloodStitchPlan| {
                    let crack_a = crack_for(a);
                    let crack_b = crack_for(b);
                    let x_a = crack_a.0;
                    let x_b = crack_b.0;
                    x_a.cmp(&x_b)
                });

                for x in &rval.successors {
                    println!("crack is {:?} for {:?}", crack_for(x), x)
                }
            }  else {
                rval.predecessors.append(&mut predecessors);
            }
        }
    }

    rval
}

pub fn sequence_regions(regions: Vec<FloodStitchRegion>, scale_info: &Option<ScaleInfo>) -> Option<(FloodStitchPlan, Vec<FloodStitchRegion>)>
{
    let first_idx = find_index_of_least(&regions, |a,b| a.min_row.cmp(&b.min_row))?;

    let mut handled = vec![false; regions.len()];

    let rval = recurse_region_sequence(&regions, &mut handled, first_idx, true);

    let n = handled.iter().filter(|&h| !h).count();
    if n>0 {
        println!("ugh, did not sequence all the regions ({} remaining)", n);
        println!("handled = {:?}", handled);
    }

    if let Ok(mut svg) = SVGRegionDebug::new("/tmp/sequence.svg") {
        for i in 0..regions.len() {
            let _ = svg.dump_region(&regions[i], Some(&format!("{}",i)),
            scale_info);
        }

        let _ = svg.dump_flood_plan(&rval, scale_info);
    }

    let orphans =  regions.into_iter().enumerate()
        .filter(|(i, _r)| !handled[*i])
        .map(|(_i,r)| r).collect();

    Some((rval, orphans))
}

//

fn audit_directions(stitch_points: &Vec<(f32, f32)>, cracks: &[(f32, CrackDirection)]) {
    println!("stitch/crack direction audit");
    if stitch_points.len() >= 2 {
        let increasing = stitch_points[0].0 < stitch_points[1].0;
        println!("increasing? {}", increasing);
        if increasing {
            let x = (1..stitch_points.len())
                .any(|i| stitch_points[i - 1].0 > stitch_points[i].0);

            if x {
                panic!("stitch points are not all increasing");
            }

            if (1..cracks.len())
                .any(|i| cracks[i - 1].0 > cracks[i].0) {
                println!("cracks = {:?}", cracks);
                println!("stitches = {:?}", stitch_points);
                panic!("cracks are not all increasing");
            } else {
                println!("{:?}", cracks);
            }
        } else {
            let x = (1..stitch_points.len())
                .any(|i| stitch_points[i - 1].0 < stitch_points[i].0);

            if x {
                panic!("stitch points are not all decreasing");
            }

            if (1..cracks.len())
                .any(|i| cracks[i - 1].0 < cracks[i].0) {
                println!("cracks = {:?}", cracks);
                println!("stitches = {:?}", stitch_points);
                panic!("cracks are not all decreasing");
            } else {
                println!("{:?}", cracks);
            }
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum CrackDirection
{
    OrLesser,
    OrGreater
}

pub fn index_to_crack(stitch_points: &Vec<(f32,f32)>, crack: (f32, CrackDirection) ) -> i32
{
    let increasing_x = stitch_points[0].0 < stitch_points[1].0;
    if increasing_x {
        for i in 0..stitch_points.len() {
            let x = stitch_points[i].0;
            match crack.1 {
                CrackDirection::OrGreater => {
                    if crack.0 <=x { return i as i32; }
                }
                CrackDirection::OrLesser => {
                    if crack.0 < x {
                        return i as i32-1;
                    }
                }
            }
        }
    } else {
        // ex: 100, 90 , 80, 65
        for i in 0..stitch_points.len() {
            let x = stitch_points[i].0;
            //println!("checking {} to {} at {}",crack.0, x, i);
            match crack.1 {
                CrackDirection::OrGreater => {
                    if crack.0 == x { return i as i32; }
                    if crack.0 > x { return i as i32 -1; }
                }
                CrackDirection::OrLesser => {
                    if crack.0 >= x { return i as i32; }
                }
            }
        }
    }
    stitch_points.len() as i32 - 1
}

pub fn crack_stitch_points(stitch_points: &Vec<(f32,f32)>, cracks:&[(f32, CrackDirection)]) -> Vec<Vec<(f32,f32)>>
{
    println!("crack_stitch_points([{}], [{}])", stitch_points.len(), cracks.len());
    if true { // make sure that stitch_points and cracks have x coordinates going in the same direction
        audit_directions(stitch_points, cracks)
    }

    let mut rval = Vec::new();

    let mut mark:usize=0;
    let mut i=0;
    while i<cracks.len() {

        let cursor = index_to_crack(stitch_points, cracks[i]);
        println!(" crack[{}] stitch_points at {} for ({},{:?})", i, cursor, cracks[i].0, cracks[i].1);

        if mark > (cursor+1) as usize {
            println!("brace for impact {}>{}+1 \ncracks = {:?}\nstitch_points={:?}", mark, cursor, cracks, stitch_points);
            println!("cracks[{}] = {:?}", i, cracks[i]);
        }

        let piece: Vec<(f32, f32)> = stitch_points[mark..(cursor+1)as usize].to_vec();
        rval.push(piece);
        mark = if cursor>=0 {cursor as usize} else {0};
        i+=1;
    }

    let piece:Vec<(f32,f32)> = stitch_points[mark..].to_vec();
    rval.push(piece);

    rval
}
