use super::RGBImage;
use std::cmp::{max,min,Ordering};
use canyon_navigator::{CanyonGeometry, CanyonPrelude};

#[derive(PartialEq, Debug)]
pub enum SearchDirection
{
    RowIncreasing,
    RowDecreasing,
}

#[derive(Debug)]
pub struct SearchFront
{
    direction: SearchDirection,
    src: PixelRun,
    min_x: i32,
    max_x: i32 // XXX is this the image max, or the run max?
}

impl SearchFront
{
    pub fn new(direction:SearchDirection, src:PixelRun, min_x:i32, max_x:i32) -> SearchFront
    {
        return SearchFront {
            direction:direction,
            src:src,
            min_x:min_x,
            max_x:max_x,
        }
    }
}

#[derive(Debug,Clone,Copy)]
pub struct PixelRun
{
    pub row:i32,
    pub min_x:i32,
    pub max_x:i32,
}

pub struct VisitedMap
{
    width:i32,
    height:i32,
    visited: Vec<bool>,
}

impl VisitedMap
{
    pub fn new(width:i32, height:i32) ->VisitedMap
    {
        let count = width*height;
        let visited = vec![false; count as usize];
        return VisitedMap {
            width:width,
            height:height,
            visited:visited,
        }
    }

    pub fn mark_visited(self:&mut VisitedMap, run: &PixelRun)
    {
        let first = run.row * self.width + run.min_x;
        let after_last = run.row*self.width + run.max_x;
        for i in first..after_last+1 {
            self.visited[i as usize] = true;
        }
    }

    pub fn at(&self, x:i32, y:i32) -> bool
    {
        let idx = y * self.width + x;
        return self.visited[idx as usize];
    }
}

//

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

#[derive(Clone)]
pub struct FloodStitchRegion
{
    pub min_row: i32,
    pub row_count: usize,
    pub x_spans: Vec<(i32,i32)>,
}

impl FloodStitchRegion
{
    /// the row coordinates in the runs argument are assumed to be monotonically increasing by 1.
    /// To provide otherwise is garbage.
    pub fn new(runs: &Vec<PixelRun>) -> FloodStitchRegion
    {
        let row1 = runs[0].row;
        let row2 = runs[runs.len()-1].row;
        let mut x_spans:Vec<(i32,i32)> = runs.iter().map(|run| (run.min_x, run.max_x)).collect();

        let (min_row, row_count) = if row1<row2 {
            (row1, row2-row1+1)
        } else {
            x_spans.reverse();
            (row2, row1-row2+1)
        };

        return FloodStitchRegion {
            min_row:min_row,
            row_count:row_count as usize,
            x_spans:x_spans,
        }
    }

    pub fn debug_diagram_middle(&self) ->(f32,f32)
    {
        let q =  self.x_spans[self.row_count as usize/2];
        return ((q.0+ q.1)as f32/2.0,
                self.min_row as f32 + self.row_count as f32/2.0);
    }
}

impl Debug for FloodStitchRegion
{
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        f.debug_struct("FloodStitchPlan")
            .field("min_row", &self.min_row)
            .field("row_count", &self.row_count)
            .field("x_spans", &format!("{:?}", self.x_spans))
            .finish()
    }
}

//

pub struct RegionAssembler
{
    horiz_runs: Vec<PixelRun>,
    //consumed: Vec<bool>,
}

impl RegionAssembler
{
    pub fn new(hr: Vec<PixelRun>) -> RegionAssembler
    {
        //let consumed = vec![false; hr.len()];
        return RegionAssembler {
            horiz_runs: hr,
            //consumed: consumed,
        }
    }

    pub fn assemble_regions(hr: Vec<PixelRun>) ->Vec< FloodStitchRegion >
    {
        //println!("assemble_regions({:?})", &hr);
        let rval = RegionAssembler::new(hr).assemble_regions_(&None);
        //println!("assemble_regions() = {:?}", &rval);
        return rval;
    }

    pub fn assemble_regions_(mut self, scale_info:&Option<ScaleInfo>) -> Vec< FloodStitchRegion >
    {
        let idx0 = match self.index_of_first_run() {
            None => return vec![],
            Some(idx) => idx,
        };

        let mut curr = self.horiz_runs.remove(idx0);

        let mut accum = Vec::new();
        let mut rval = Vec::new();

        while self.horiz_runs.len()>0 {
            let connected_above: Vec<usize> = self.connected_runs(&curr, SearchDirection::RowDecreasing);
            let connected: Vec<usize> = self.connected_runs(&curr, SearchDirection::RowIncreasing);
            if connected_above.len()==0 {
                if connected.len()==0 {
                    // end of a run.  add curr and start over
                    accum.push(curr);
                    rval.push(accum);

                    accum = Vec::new();
                    curr = match self.index_of_first_run() {
                        None => break,
                        Some(idx) => self.horiz_runs.remove(idx),
                    }
                } else if connected.len() == 1 {
                    // unambiguous region continuation
                    accum.push(curr);
                    curr = self.horiz_runs.remove(connected[0]);
                } else {
                    accum.push(curr);
                    rval.push(accum);

                    accum = Vec::new();
                    curr = match self.index_of_first_run() {
                        None => break,
                        Some(idx) => self.horiz_runs.remove(idx),
                    }
                }
            } else {
                // splits above means the curr can't be part of the accumulating region
                rval.push(accum);

                accum = Vec::new();
                // let's check what will happen below

                if connected.len() ==0 {
                    accum.push(curr);
                    // nothing below.  This run is alone and we should push it onto rval and start over
                    rval.push(accum);

                    accum = Vec::new();
                    curr = match self.index_of_first_run() {
                        None => break,
                        Some(idx) => self.horiz_runs.remove(idx),
                    }
                } else if connected.len() == 1 {
                    accum.push(curr);
                    curr = self.horiz_runs.remove(connected[0]);
                } else {
                    // multiple below.
                    accum.push(curr);
                    rval.push(accum);

                    accum = Vec::new();
                    curr = match self.index_of_first_run() {
                        None => break,
                        Some(idx) => self.horiz_runs.remove(idx),
                    }
                }

            }
        }

        accum.push(curr);
        if accum.len()>0 {
            rval.push(accum);
        }

        let rval = rval.iter()
            .map(|r| FloodStitchRegion::new(r))
            .collect();

        if true {
            let _ = SVGRegionDebug::dump_regions(&rval, "/tmp/regions.svg", scale_info);
        }

        return rval;
    }

    pub fn index_of_first_run(&self) ->Option<usize>
    {
        if self.horiz_runs.len()<1 {
            return None;
        }

        let mut rval = 0;

        for i in 1..self.horiz_runs.len() {
            if self.horiz_runs[i].row < self.horiz_runs[rval].row {
                rval = i;
            }
        }
        return Some(rval);
    }

    pub fn connected_runs(&self, base: &PixelRun, dir: SearchDirection) -> Vec<usize>
    {
        let mut rval = Vec::new();
        let y = match dir {
            SearchDirection::RowIncreasing => base.row + 1,
            SearchDirection::RowDecreasing => base.row -1,
        };
        for i in 0..self.horiz_runs.len() {
            let hr1 = &self.horiz_runs[i];

            if hr1.row == y && max(base.min_x,hr1.min_x) <= min(base.max_x,hr1.max_x) {
                rval.push(i);
            }
        }

        return rval;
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
        return FloodStitchPlan {
            region: region,
            row0_left_to_right: row0_left_to_right,
            successors: Vec::new(),
            predecessors: Vec::new(),
            tag:tag,
        }
    }

    pub fn ends_left_to_right(&self) -> bool
    {
        let nrows = self.region.row_count;
        return self.row_left_to_right(nrows-1);
    }

    pub fn row_left_to_right(&self, row:usize) ->bool
    {
        return self.row0_left_to_right == (row%2==0)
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
        return (x_mapping(col), dir);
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
        let nodes: Vec<StitchTreeNode> = if !row_increasing {
            self.stitch_backward(prev_stitch_point, plan, x_scale, canyon_pre, diag)
        } else {
            self.stitch_forward(prev_stitch_point, plan, x_scale, canyon_pre, diag)
        };
        let nodes = StitchTreeNode::SubRegion(self.tag, StitchTree {
            nodes: nodes,
        });
        nodes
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

        return (x, y);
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

        return self.cracked_runs_for_row_2(row, x_scale, plan, &cracks, row_increasing);
    }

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
                return rval;
            }
            )
            .collect();

        if !row_increasing {
            cracks.reverse();
        }

        println!("row_increasing={}; cracks={:?}", row_increasing, &cracks);
        audit_directions(&cracks.iter()
                             .map(|(x, cd)| (*x,0.0)).collect(), &cracks);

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

        return rval;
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

    fn maybe_fudge_final_crack(&self, row_increasing: bool, x_scale: f32, cracked_runs: &mut Vec<Vec<(f32,f32)>>, narrator: &mut Narrator) -> () {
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
//

#[allow(non_snake_case)]
pub fn L2(dx: f32, dy:f32) ->f32
{
    return (dx*dx+dy*dy).sqrt();
}

pub fn lerp(x1:f32, t:f32, x2:f32) ->f32
{
    return (1.-t)*x1 + t*x2;
}

//

/// convert `img` into a bunch of `FloodStitchRegion`s which are characterized by the fact that
/// they have horizontal pixel rows that are unbroken and are touching other rows in the same FloodStitchRegion.
///  If a row is broken, then each piece must belong to a different FloodStitchRegion.
/// `color` designates what color pixel represents stitchable area.
/// Only the first connected pixel set will be returned.  Other pixel sets will be ignored.
pub fn regionize(img: &RGBImage, color: (u8, u8, u8)) ->Vec<FloodStitchRegion>
{
    let runs = find_horiz_runs(&img, color);
    if true {
        //for runs in &multi {
            println!("horiz_runs {{");
            for run in &runs {
                println!("    {:?}", run);
            }
            println!("}}");
        //}
    }

    match SVGRegionDebug::dump_strips(&runs, &format!("/tmp/runs.svg")) {
        Ok(_) => {},
        Err(e) => println!("disappointment {}", e)
    }

    let regions = RegionAssembler::assemble_regions(runs);

    regions
}

pub fn find_horiz_runs(img: &RGBImage, color: (u8, u8, u8))
    -> Vec<PixelRun>
{
    let mut rval = Vec::new();
    for row in 0..img.height {
        let mut run_start:Option<i32> = None;

        for col in 0..img.width {
            if img.match_at(col,row, color) {
                if let None = run_start {
                    run_start = Some(col);
                }
            } else {
                if let Some(min_x) = run_start {
                    rval.push( PixelRun{
                        row,
                        min_x: min_x,
                        max_x: col-1,
                    });
                    run_start = None;
                }
            }
        }

        if let Some(min_x) = run_start {
            rval.push( PixelRun{
                row,
                min_x: min_x,
                max_x: img.width-1,
            });
            run_start = None;
        }
    }

    return rval;
}

pub fn find_horiz_runs_old(img: &RGBImage, color: (u8, u8, u8))
    -> Vec<Vec<PixelRun>>
{
    //println!("regionize");
    let mut visited = VisitedMap::new(img.width, img.height);
    let mut rval = Vec::new();
    loop {
        match find_contiguous_horiz_runs(&img, &color, &mut visited)    {
            None => {
                println!("found {} discontiguous pixel regions", rval.len());
                return rval
            },
            Some(x) => {
                rval.push(x)
            },
        }
    }
}

fn find_contiguous_horiz_runs(img: &&RGBImage, color: &(u8, u8, u8), mut visited: &mut VisitedMap) -> Option<Vec<PixelRun>> {
    let addr = find_first_pixel(&img, &color, &mut visited)?;

    let (found, mut searches) = find_first_run(addr.0, addr.1, &img, *color, &mut visited);
    //println!(" first pixel run {:?}", &found);
    //println!(" searches = {:?}", &searches);
    visited.mark_visited(&found);
    let mut all_found = Vec::new();
    all_found.push(found);
    while searches.len() > 0 {
        let next = searches.pop().unwrap();
        let (found, mut more) = search_for_more_runs(&next, &img, *color, &mut visited);
        for run in found.iter() {
            //println!("found more {:?}", run);
            visited.mark_visited(&run);
            all_found.push(*run);
        }

        searches.append(&mut more);
    }

    Some(all_found)
}

pub fn find_first_pixel(img: &RGBImage, color: &(u8, u8, u8), visited: &mut VisitedMap)
    -> Option< (i32, i32) >
{
    for r in 0..img.height {
        for c in 0..img.width {
            if img.match_at(c, r, *color) && !visited.at(c,r) {
                //println!("found color at r{},c{}", r, c);
                return Some((r, c));
            }
        }
    }
    None
}

pub fn find_first_run(row: i32, col: i32, img: &RGBImage, color: (u8, u8, u8), visited:&mut VisitedMap)
    -> (PixelRun, Vec<SearchFront>)
{
    let w = img.width;
    let mut x = col;
    while x >= 0 {
        if img.match_at(x,row, color) && !visited.at(x,row) {
            x -= 1;
        } else { break; }
    }

    let min_x = x + 1;

    let mut x = col;
    while x < w {
        if img.match_at(x,row, color) && !visited.at(x,row) {
            x += 1;
        } else { break; }
    }

    let max_x = x - 1;

    let found = PixelRun {
        row: row,
        max_x: max_x,
        min_x: min_x
    };

    let searches = vec![
        SearchFront::new(SearchDirection::RowIncreasing, found, 0, w-1),
    ];

    return (found, searches);
}

pub fn search_for_more_runs(prev: &SearchFront, img: &RGBImage, color: (u8,u8,u8), visited: &mut VisitedMap)
                            -> (Vec<PixelRun>, Vec<SearchFront>)
{
    let verbose = false;

    let mut runs = Vec::new();
    let mut search_fronts = Vec::new();

    if verbose {
        println!("search_for_more_runs(); prev.direction={:?} ; prev.row={}; Xs= {} .. {}", prev.direction, prev.src.row, prev.min_x, prev.max_x);
    }
    match prev.direction {
        SearchDirection::RowIncreasing => {
            let y = prev.src.row + 1;
            if y<img.height {
                let mut x1 = prev.src.min_x;
                if verbose {
                    println!("check left side of {},{}", x1, y);
                }
                // check the left side
                if img.match_at(x1, y, color) && !visited.at(prev.src.min_x, y) {
                    let min_x = scan_left(img, x1, y, color, visited);
                    if verbose { println!("scan_left(,{},{},,) = {}", x1, y, min_x); }
                    let max_x = scan_right(img, x1, y, color, visited);
                    if verbose { println!("scan_right(,{},{},,) = {}", x1, y, max_x); }
                    let new_run = PixelRun { row: y, min_x: min_x, max_x: max_x };
                    runs.push(new_run);
                    search_fronts.push(SearchFront::new(SearchDirection::RowDecreasing, new_run, 0, x1 - 1));
                    search_fronts.push(SearchFront::new(SearchDirection::RowIncreasing, new_run, 0, img.width - 1)); // XXX really?
                    x1 = max_x + 1;
                }
                if verbose { println!("sweep right from {},{}", x1, y); }
                // sweep right
                while x1 < prev.src.max_x {
                    match skip_gap_right(img, x1, y, color, visited, prev.max_x) {
                        None => {
                            if verbose { println!("skip_gap_right(,{},{},,,{}) = None", x1, y, prev.max_x) }
                            break;
                        },
                        Some(x2) => {
                            if verbose { println!("skip_gap_right(,{},{},,,{}) = {}", x1, y, prev.max_x, x2) }
                            let max_x = scan_right(img, x2, y, color, visited);
                            if verbose { println!("scan_right(,{},{},,) = {}", x2, y, max_x) }

                            let new_run = PixelRun { row: y, min_x: x2, max_x: max_x };
                            runs.push(new_run);
                            println!("build new search fronts prev.src.max_x={}; img.width={} ", prev.src.max_x, img.width);
                            if max_x > prev.src.max_x {
                                println!("search from y={}, decreasing", new_run.row);
                                search_fronts.push(SearchFront::new(SearchDirection::RowDecreasing, new_run, prev.src.max_x + 1, img.width)); // XXX really?
                            }
                            search_fronts.push(SearchFront::new(SearchDirection::RowIncreasing, new_run, 0, img.width - 1)); // XXX really?
                            x1 = max_x + 1;
                        }
                    }
                }
            }
        },
        SearchDirection::RowDecreasing => {
            let y = prev.src.row - 1;
            if y >=0 {
                let mut x1 = prev.min_x;
                if verbose {
                    println!("check left side of {},{}", x1, y);
                }
                // check the left side
                if img.match_at(x1, y, color) && !visited.at(x1, y) {
                    let min_x = scan_left(img, x1, y, color, visited);
                    if verbose { println!("scan_left(,{},{},,) = {}", x1, y, min_x); }
                    let max_x = scan_right(img, x1, y, color, visited);
                    let new_run = PixelRun { row: y, min_x: min_x, max_x: max_x };
                    runs.push(new_run);
                    search_fronts.push(SearchFront::new(SearchDirection::RowIncreasing, new_run, 0, x1 - 1));
                    search_fronts.push(SearchFront::new(SearchDirection::RowDecreasing, new_run, 0, img.width - 1)); // XXX really?
                    x1 = max_x + 1;
                }
                if verbose { println!("sweep right from {},{}", x1, y); }
                // sweep right
                while x1 < prev.src.max_x {
                    match skip_gap_right(img, x1, y, color, visited, prev.max_x) {
                        None => {
                            if verbose { println!("skip_gap_right(,{},{},,,{}) = None", x1, y, prev.max_x) }
                            break;
                        },
                        Some(x2) => {
                            if verbose { println!("skip_gap_right(,{},{},,,{}) = {}", x1, y, prev.max_x, x2) }
                            let max_x = scan_right(img, x2, y, color, visited);
                            if verbose { println!("scan_right(,{},{},,) = {}", x2, y, max_x) }

                            let new_run = PixelRun { row: y, min_x: x2, max_x: max_x };
                            runs.push(new_run);
                            if max_x > prev.max_x {
                                search_fronts.push(SearchFront::new(SearchDirection::RowIncreasing, new_run, prev.max_x + 1, img.width)); // XXX really?
                            }
                            search_fronts.push(SearchFront::new(SearchDirection::RowDecreasing, new_run, 0, img.width - 1)); // XXX really?
                            x1 = max_x + 1;
                        }
                    }
                }
            }
        }
    }

    return (runs, search_fronts);
}

pub fn scan_left(img: &RGBImage, mut x:i32, row:i32, color: (u8,u8,u8), visited: &mut VisitedMap) -> i32
{
    while x>=0 && img.match_at(x, row, color) && ! visited.at(x,row) {
        x -= 1;
    }
    return x+1;
}

pub fn scan_right(img: &RGBImage, mut x: i32, row:i32, color: (u8,u8,u8), visited: &mut VisitedMap) -> i32
{
    while x<img.width && img.match_at(x, row, color) && ! visited.at(x,row) {
        x += 1;
    }
    return x-1;
}

pub fn skip_gap_left(img: &RGBImage, mut x: i32, row:i32, color: (u8,u8,u8), visited: &mut VisitedMap, min_x:i32) -> Option<i32>
{
    while x>=0 {
        if visited.at(x, row) {
            return None
        }
        if img.match_at(x, row, color) {
            break;
        }
        x -= 1;
        if x < min_x {
            return None
        }
    }
    if x >=0 {
        return Some(x);
    } else {
        return None;
    }
}

pub fn skip_gap_right(img: &RGBImage, mut x: i32, row:i32, color: (u8,u8,u8), visited: &mut VisitedMap, max_x:i32) -> Option<i32>
{
    while x<img.width {
        if visited.at(x, row) {
            return None
        }
        if img.match_at(x,row, color) {
            break;
        }
        x += 1;
        if x > max_x {
            return None
        }
    }
    if x <img.width {
        //println!("skip_gap_right returns {} ; pix={:?}, v={}", x, &img[ (x,row) ], visited.at(x,row));
        return Some(x);
    } else {
        return None;
    }
}

//

pub fn find_first<T,F,I>(mut iter: I, cmp: F ) ->Option<T>
where
    F: Fn(T,T)->Ordering,
    I: Iterator<Item=T>,
    T: Copy
{
    let mut rval = None;
    loop {
        match iter.next() {
            None => return rval,
            Some(x) => match rval {
                None => { rval = Some(x) },
                Some(y) => {
                    if let Ordering::Less = cmp(x,y) {
                         rval = Some(x);
                    }
                }

            }
        }
    }
}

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

    return Some(rval);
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

    return Some((rval, orphans));
}

pub fn region_comparator_startx_rev<'a>(regions: &'a Vec<FloodStitchRegion>, ends_left_to_right:bool) -> Box<dyn Fn(&usize, &usize) -> Ordering + 'a>
{
    if !ends_left_to_right {
        Box::new(move |a:&usize,b:&usize| {
            let ax = regions[*a].x_spans[0].0;
            let bx = regions[*b].x_spans[0].0;
            return ax.cmp(&bx)
        })
    } else {
        Box::new(move |a:&usize,b:&usize| {
            let ax = regions[*a].x_spans[0].0;
            let bx = regions[*b].x_spans[0].0;
            return bx.cmp(&ax)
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

    return rval;
}

fn touching(before: &FloodStitchRegion, after: &FloodStitchRegion) -> bool
{
    let first_after = after.x_spans[0];
    let last_before = before.x_spans[before.x_spans.len() - 1];

    return max(first_after.0, last_before.0) < min(first_after.1, last_before.1);
}

//

pub use self::baste_maze::baste_maze;

mod baste_maze {
    extern crate rand;

    use super::*;
    use std::cmp::min;
    use self::rand::Rng;

    pub struct Cell {
        //x0: usize,
        //y0: usize,
        north: bool,
        south: bool,
        east: bool,
        west: bool,
    }

    impl Cell {
        pub fn new(_x0:usize, _y0:usize) ->Cell
        {
            return Cell {
                //x0:x0, y0:y0,
                north:false, south:false, east:false, west:false,
            };
        }

        pub fn register_neighbor(&mut self, du:i32, dv:i32)
        {
            if du==0 {
                if dv==1 {
                    self.south = true;
                    return;
                } else if dv==-1 {
                    self.north = true;
                    return;
                }
            } else if dv==0 {
                if du==1 {
                    self.east=true;
                    return;
                } else if du==-1 {
                    self.west = true;
                    return;
                }
            }
            panic!("bad delta for register_neighbor {},{}", du,dv);
        }
    }

    struct MazeFiller {
        ncols:usize,
        nrows:usize,
        x_res:usize,
        y_res:usize,
        scouted:Vec<bool>,
        map:Vec<Option<Cell>>,
        perimeter:Vec<(usize,usize)>,
    }

    impl MazeFiller
    {
        pub fn new(ncols:usize, nrows:usize, x_res:usize, y_res:usize,)->MazeFiller
        {
            let mut map = Vec::new();
            for _i in 0..ncols*nrows {
                map.push(None);
            }
            return MazeFiller {
                ncols:ncols,
                nrows:nrows,
                x_res:x_res,
                y_res:y_res,
                scouted:vec![false; ncols*nrows],
                map: map,
                perimeter: Vec::new(),
            }
        }

        pub fn set_first_cell(&mut self, u:usize, v:usize)
        {
            let s_idx = u + v * self.ncols;
            self.scouted[s_idx] = true;
            self.map[s_idx] = Some(Cell::new(u,v));
        }

        pub fn scout_adjacent_cells(&mut self, u:usize, v:usize, img:&RGBImage, color:(u8,u8,u8))
        {
            self.for_adjacent_cells_mut(u,v, |u2,v2, mf| mf.push_if_unscouted(u2,v2, img, color));
        }

        pub fn for_adjacent_cells_mut<F>(&mut self, u:usize, v:usize, mut callback:F)
            where F:FnMut(usize,usize, &mut MazeFiller)
        {
            if u>0 {
                callback(u-1, v, self);
            }
            if u+1<self.ncols {
                callback(u+1, v, self);
            }
            if v>0 {
                callback(u, v-1, self);
            }
            if v+1<self.nrows {
                callback(u, v+1, self);
            }
        }

        pub fn push_if_unscouted(&mut self, u:usize, v:usize, img:&RGBImage, color:(u8,u8,u8))
        {
            let x = u*self.x_res;
            let y = v*self.y_res;
            if solid_cell(img, color, x, y, self.x_res, self.y_res) {
                let s_idx = u + v * self.ncols;
                if !self.scouted[s_idx] {
                    self.perimeter.push((u, v));
                    self.scouted[s_idx] = true;
                }
            }
        }

        pub fn connectivity_options(&mut self, u:usize, v:usize) -> Vec<(i32,i32)>
        {
            let mut rval:Vec<(i32,i32)> = Vec::new();

            self.for_adjacent_cells_mut(u,v, |u2,v2, mf| {
                if let Some(ref _cell) = mf.map[u2+v2*mf.ncols] {
                    rval.push( (u2 as i32-u as i32, v2 as i32-v as i32));
                }
            } );

            return rval;
        }

        pub fn map_at(&self, u:usize, v:usize) -> &Option<Cell>
        {
            return &self.map[u+v*self.ncols];
        }

        pub fn map_at_mut(&mut self, u:usize, v:usize) -> &mut Option<Cell>
        {
            return &mut self.map[u+v*self.ncols];
        }

        pub fn stitch_from(&self, point_list:&mut Vec<(f32,f32)>, u:usize, v:usize, phase: usize)
        {
            if let Some(cell) = self.map_at(u,v) {
                let x1 = (u * self.x_res) as f32;
                let y1 = (v * self.y_res) as f32;

                let x3 = lerp(x1, 0.25, x1 + self.x_res as f32);
                let x7 = lerp(x1, 0.75, x1 + self.x_res as f32);
                let y3 = lerp(y1, 0.25, y1 + self.y_res as f32);
                let y7 = lerp(y1, 0.75, y1 + self.y_res as f32);

                for i in 0..4 {
                    let p2 = (phase + i) % 4;
                    match p2 {
                        0 => {
                            point_list.push((x3, y3));
                            if cell.north {
                                self.stitch_from(point_list, u, v - 1, 3);
                            }
                        },
                        1 => {
                            point_list.push((x7, y3));
                            if cell.east {
                                self.stitch_from(point_list, u + 1, v, 0);
                            }
                        },
                        2 => {
                            point_list.push((x7, y7));
                            if cell.south {
                                self.stitch_from(point_list, u, v + 1, 1);
                            }
                        },
                        _ => {
                            point_list.push((x3, y7));
                            if cell.west {
                                self.stitch_from(point_list, u - 1, v, 2);
                            }
                        },
                    }
                }
            }
        }

    }


    pub fn solid_cell(img: &RGBImage, color: (u8,u8,u8), x0:usize, y0:usize, width:usize, height:usize) ->bool
    {
        for y in y0..min(y0+height,img.height as usize) {
            for x in x0..min(x0 + width, img.width as usize) {
                if ! img.match_at(x as i32,y as i32,color) {
                    return false;
                }
            }
        }
        return true;
    }

    pub fn find_first_solid_cell(img: &RGBImage, color: (u8, u8, u8), x_res:usize, y_res:usize) -> Option<(usize,usize)>
    {
        let mut y:usize=0;
        while y<img.height as usize{
            let mut x:usize =0;
            while x<img.width as usize {
                if solid_cell(img, color, x,y, x_res, y_res) {
                    return Some((x,y));
                }
                //println!("not at {},{}", x,y);
                x += x_res;
            }
            y+= y_res;
        }
        return None;
    }

    pub fn baste_maze(img: &RGBImage, color: (u8, u8, u8), x_res:usize, y_res:usize) -> Vec<(f32, f32)>
    {
        //println!("baste_maze()");

        let mut rng = rand::thread_rng();

        let mut point_list: Vec<(f32,f32)> = Vec::new();
        let ncols = (img.width as f32 / x_res as f32).ceil() as usize;
        let nrows = (img.height as f32 / y_res as f32).ceil() as usize;
        let mut maze = MazeFiller::new(ncols, nrows, x_res, y_res);

        if let Some((x0,y0)) = find_first_solid_cell(img, color, x_res, y_res) {
            //println!("first solid cell at {},{}", x0,y0);
            let u = x0 / x_res;
            let v = y0 / y_res;
            let start = (u,v);

            maze.set_first_cell(u,v);
            maze.scout_adjacent_cells(u,v, img, color);

            while maze.perimeter.len()>0 {
                let choice = rng.gen_range(0, maze.perimeter.len());
                let (u,v) = maze.perimeter.remove(choice);

                //println!("chose {},{}", u,v);

                *maze.map_at_mut(u, v) = Some(Cell::new(u*x_res,v*y_res));

                let options:Vec<(i32,i32)> = maze.connectivity_options(u,v);
                if options.len()>0 {
                    let choice = rng.gen_range(0, options.len());
                    let (du, dv) = options[choice];
                    let src_ref = maze.map_at_mut((u as i32 + du) as usize,  (v as i32 + dv) as usize );
                    if let Some( ref mut src_ref_2) = src_ref {
                        src_ref_2.register_neighbor(-du, -dv);
                    }
                } else {
                    panic!("how did {},{} get on the boundary?", u,v);
                }

                maze.scout_adjacent_cells(u,v, img, color);
            }

            // build stitch list

            maze.stitch_from(&mut point_list, start.0, start.1, 0);
        }

        return point_list;
    }
}
//

use ::{StitchFillPlan, crack_stitch_points};
use ::{CrackDirection, Narrator};
use svg_diag::{SVGRegionDebug, SVGCanyonDiagram};
use std::fmt::{Formatter, Debug};
use ::{ImageToWorld, audit_directions};

pub struct ScaleInfo
{
    pub x:f32,
    pub y:f32,
}

impl ScaleInfo
{
    pub fn x_func_for(scale_info: &Option<ScaleInfo>)
                      ->Box<dyn Fn(f32)->f32>
    {
        match scale_info {
            None => Box::new(|x| x),
            Some(si) => {
                let xs = si.x;
                Box::new(move | x | x * xs)
            }
        }
    }
}

//


#[cfg(test)]

pub fn guess_first_non_canyon_stitch(node: &StitchTreeNode)
    ->Option<&(f32,f32)>
{
    match node {
        StitchTreeNode::SubRegion(tag, subtree) => {
            for subnode in &subtree.nodes {
                if let Some(xy) = guess_first_non_canyon_stitch(&subnode) {
                    return Some(xy);
                }
            }
            None
        },
        StitchTreeNode::Plain(stitches) => {
            stitches.first()
        }
        StitchTreeNode::Empty => None,
        StitchTreeNode::Canyon(_) => None,
    }
}

pub fn debug_harvest_subregion_first_stitches(subnodes: &StitchTree) -> Vec<(usize, Option<(f32, f32)>)> {
    subnodes.nodes.iter()
        .filter_map(|subnode| {
            if let StitchTreeNode::SubRegion(tag, _nodes) = subnode {
                Some((*tag, guess_first_non_canyon_stitch(&subnode).map(|&xy| xy)))
            } else {
                None
            }
        }).collect()
}

mod test
{
    use super::*;
    use ::StitchFillPattern;
    use embroidery_stitcher::EmbroideryStitcher;

    pub fn rectangular_pixel_run(x1:i32, x2:i32, y1:i32, y2:i32)
        ->Vec<PixelRun>
    {
        (y1..y2)
            .map(|y| PixelRun{
                row: y,
                min_x: x1,
                max_x: x2,
            })
            .collect()
    }

    fn dump_stitches(node : StitchTreeNode)
        ->Result<(), std::io::Error>
    {
        use embroidery_stitcher::ThreadColor;

        let mut es = EmbroideryStitcher::new(vec![
        ThreadColor::new(1, 0,0,255, "blue")], "/tmp/x.csv")?;
        es.set_svg("/tmp/x.svg");

        let mut stitches = Vec::new();
        node.transfer(&mut stitches);
        for xy in stitches {
            es.stitch(xy)?;
        }
        Ok(())
    }

    #[test]
    fn test1()
    {
        let r1 = FloodStitchRegion::new(& vec![PixelRun {
                row:0,
                min_x:0,
                max_x:99,
            }, PixelRun {
                row:1, min_x:1, max_x:98,
            }]);
        let r2 = FloodStitchRegion::new(& vec![PixelRun {
            row:2, min_x:10, max_x:20,
        }, PixelRun {
            row:3,min_x:10, max_x:20,
        }]);
        let r3 = FloodStitchRegion::new(& vec![PixelRun {
            row:2, min_x:70, max_x:80,
        }, PixelRun {
            row:3,min_x:70, max_x:80,
        }]);
        match sequence_regions(vec![r1,r2, r3], &None) {
            None => assert!(false),
            Some((plan, orphans)) => {
                //assert_eq!(!plan.row_increasing, false);

                assert_eq!(orphans.len(), 0);

                assert_eq!(plan.successors.len(), 2);

                let plan2:&FloodStitchPlan = &plan.successors[0];
                println!("{:?}", plan2);
                assert_eq!(plan2.region.min_row, 2);
                assert_eq!(plan2.region.x_spans[0].0, 70);
                //assert_eq!(!plan2.row_increasing, true);
                assert_eq!(plan2.row0_left_to_right, true);

                let plan3:&FloodStitchPlan = &plan.successors[1];
                println!("{:?}", plan3);
                assert_eq!(plan3.region.min_row, 2);
                assert_eq!(plan3.region.x_spans[0].0, 10);
                //assert_eq!(!plan3.row_increasing, false);
                assert_eq!(plan3.row0_left_to_right, true);
            }
        }

    }

    #[test]
    fn test2()
    {
        let r1 = FloodStitchRegion::new(& vec![PixelRun {
                row:0,
                min_x:0,
                max_x:99,
            }, PixelRun {
                row:1, min_x:1, max_x:98,
            }]);
        let r2 = FloodStitchRegion::new(& vec![PixelRun {
            row:2, min_x:10, max_x:20,
        }, PixelRun {
            row:3,min_x:10, max_x:20,
        }]);
        let r3 = FloodStitchRegion::new(& vec![PixelRun {
            row:4, min_x:60, max_x:80,
        }, PixelRun {
            row:5,min_x:60, max_x:80,
        }]);
        let r4 = FloodStitchRegion::new(& vec![PixelRun {
            row:2, min_x:70, max_x:80,
        }, PixelRun {
            row:3,min_x:70, max_x:80,
        }]);
        match sequence_regions(vec![r1,r2, r3, r4],&None) {
            None => assert!(false),
            Some((plan,orphans)) => {
                //assert_eq!(!plan.row_increasing, false);

                assert_eq!(orphans.len(), 0);

                assert_eq!(plan.successors.len(), 2);
                assert_eq!(plan.tag, 0);

                {
                    let plan2:&FloodStitchPlan = &plan.successors[0];
                    println!("{:?}", plan2);
                    assert_eq!(plan2.region.min_row, 2);
                    assert_eq!(plan2.tag, 3);
                    assert_eq!(plan2.region.x_spans[0].0, 70);
                    //assert_eq!(plan2.row_increasing, false);
                    assert_eq!(plan2.row0_left_to_right, true);

                    assert_eq!(plan2.successors.len(), 1);
                    let plan3 = &plan2.successors[0];
                    assert_eq!(plan3.region.min_row, 4);
                    assert_eq!(plan3.tag, 2);
                    //assert_eq!(plan3.row_increasing, false);
                    assert_eq!(plan3.row0_left_to_right, true);
                }

                let plan4:&FloodStitchPlan = &plan.successors[1];
                println!("{:?}", plan4);
                assert_eq!(plan4.region.min_row, 2);
                assert_eq!(plan4.region.x_spans[0].0, 10);
                //assert_eq!(!plan4.row_increasing, false);
                assert_eq!(plan4.row0_left_to_right, true);
            }
        }

    }

    #[test]
    fn test_crack_direction_1()
    {
        let r1 = FloodStitchRegion::new(&vec![
        PixelRun{
            row:6,
            min_x:24,
            max_x:50,
        }, PixelRun{
            row:7,
            min_x:20,
            max_x:52,
        },
        ]);
        let fsp = FloodStitchPlan ::new(r1, true, 0);

        let crack = fsp.crack_top(|x| x as f32, false);

        assert_eq!(crack.0, 51.);
        assert_eq!(crack.1, CrackDirection::OrLesser);
    }

    #[test]
    fn test_crack_direction_2()
    {
        let r1 = FloodStitchRegion::new(&vec![
        PixelRun{
            row:6,
            min_x:24,
            max_x:50,
        }, PixelRun{
            row:7,
            min_x:20,
            max_x:52,
        },
        ]);
        let fsp = FloodStitchPlan ::new(r1, true, 0);

        let crack = fsp.crack_top(|x| x as f32, true);

        assert_eq!(crack.0, 24.);
        assert_eq!(crack.1, CrackDirection::OrGreater);
    }

    fn rect(min_row:i32, row_count:usize, min_x:i32, max_x:i32) -> FloodStitchRegion
    {
        let x_spans = (0..row_count).map(|_row| (min_x, max_x)).collect();
        return FloodStitchRegion {
            min_row:min_row,
            row_count:row_count,
            x_spans:x_spans,
        };
    }

    #[test]
    fn test_huge_transition_1() -> Result<(), std::io::Error>
    {
        use embroidery_stitcher::ThreadColor;

        let (plan, orphans) = sequence_regions(vec![
            rect(10,10, 20,30),
            rect(20,5, -10, 30)
        ],&None).unwrap();

        let pitch = 1.;
        let stitch_plan = tatami4(pitch);
        let mut point_list = Vec::new();
        plan.stitch(&mut point_list, &stitch_plan, true, pitch, None, &mut SVGCanyonDiagram::none());
        let mut es = EmbroideryStitcher::new(vec![ ThreadColor::new(1, 0,0,0, "lack")],
                                             "/tmp/huge_transition1.csv")?;
        es.set_svg("/tmp/huge_transition1.svg");

        super::super::stitch_point_list(&mut es, &mut point_list)?;

        Ok(())
    }

    fn tatami4(pitch: f32) -> StitchFillPlan {
        StitchFillPlan::new(0., pitch, StitchFillPattern::tatami(4.), 0.)
    }

    #[test]
    fn test_huge_transition_2() -> Result<(), std::io::Error>
    {
        use embroidery_stitcher::ThreadColor;

        let (plan, orphans) = sequence_regions(vec![
            rect(10,9, 20,30),
            rect(19,5, 20, 60)
        ],&None).unwrap();

        let pitch = 1.;
        let stitch_plan = StitchFillPlan::new(0., pitch, StitchFillPattern::tatami(4.), 0.);
        let mut point_list = Vec::new();
        plan.stitch(&mut point_list, &stitch_plan, true, pitch, None, &mut SVGCanyonDiagram::none());
        let mut es = EmbroideryStitcher::new(vec![ ThreadColor::new(1, 0,0,0, "lack")],
                                             "/tmp/huge_transition2.csv")?;
        es.set_svg("/tmp/huge_transition2.svg");

        super::super::stitch_point_list(&mut es, &mut point_list)?;

        Ok(())
    }

    fn plan_1(row0_left_to_right: bool) -> FloodStitchPlan {
        let region0 = FloodStitchRegion::new(&vec![
            PixelRun {
                row: 0,
                min_x: -40,
                max_x: 40,
            }
        ]);
        let region1 = FloodStitchRegion::new(&rectangular_pixel_run(-30, -20, -10, 0));
        let region2 = FloodStitchRegion::new(&rectangular_pixel_run(-10, 0, -10, 0));
        let region3 = FloodStitchRegion::new(&rectangular_pixel_run(-20, -10, 1, 10));

        let regions = vec![region0, region1, region2, region3];
        let mut handled = vec![false; regions.len()];
        let plan = recurse_region_sequence(&regions, &mut handled, 0, row0_left_to_right);

        println!("plan = {:#?}", &plan);

        assert!(!handled.iter().any(|h| !h));
        plan
    }

    #[test]
    fn test_crack_generation1()
    {
        let mut narrator = Narrator::stdout();

        let plan = plan_1(true);

        assert_eq!(plan.successors.len(), 3);

        let fill_plan = tatami4(0.1);

        let cracks = plan.cracks_for_row(0, 1.1, true, &mut narrator);
        println!("cracks = {:?}", cracks);
        let runs = plan.cracked_runs_for_row(0, 1.1, &fill_plan, true, &mut narrator);
        println!("runs = {:?}", runs);
    }

    #[test]
    fn test_crack_generation2()
    {
        let mut narrator = Narrator::stdout();

        let plan = plan_1(true);

        assert_eq!(plan.successors.len(), 3);

        let pitch = 1.0;

        let fill_plan = tatami4(pitch);

        let row_increasing = false;
        let cracks = plan.cracks_for_row(0, pitch, row_increasing, &mut narrator);
        println!("cracks = {:?}", cracks);
        let runs = plan.cracked_runs_for_row(0, pitch, &fill_plan, true, &mut narrator);
        println!("runs = {:?}", runs);

        let node = plan.stitch_(None, &fill_plan, row_increasing, pitch, None, &mut SVGCanyonDiagram::none());

        println!("{:#?}", node);


        if let StitchTreeNode::SubRegion(tag, subnodes) = &node {

            if true {
                let region_stitches:Vec<(usize, Option<(f32,f32)>)> = debug_harvest_subregion_first_stitches(subnodes);
                println!(" first stitches of regions = {:?}", region_stitches);
            } else {
                for subnode in &subnodes.nodes {
                    let tag =
                        if let StitchTreeNode::SubRegion(tag, nodes) = subnode {
                            tag
                        } else {
                            continue
                        };
                    println!("first stitch of {} = {:?}", tag, guess_first_non_canyon_stitch(&subnode));
                }
            }
        } else {
            assert!(false, "root stitch node was not a subregion");
        }


        dump_stitches(node);
    }

}
