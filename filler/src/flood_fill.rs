use super::RGBImage;
use std::cmp::{max,min};
use svg_diag::{SVGRegionDebug};
use std::fmt::{Formatter, Debug};
use pixel_run::{PixelRun, SearchDirection, find_horiz_runs};
pub use flood_stitch_plan::sequence_regions;

//

#[derive(Clone)]
pub struct FloodStitchRegion
{
    pub min_row: i32,
    pub row_count: usize,
    /// these spans are inclusive, so max_x = x_spans[i].1 is included in the region
    pub x_spans: Vec<(i32,i32)>,
}

impl FloodStitchRegion
{
    /// the row coordinates in the runs argument are assumed to be monotonically increasing by 1.
    /// To provide otherwise is garbage.
    pub fn new(runs: &[PixelRun]) -> FloodStitchRegion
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

        FloodStitchRegion {
            min_row,
            row_count:row_count as usize,
            x_spans,
        }
    }

    pub fn debug_diagram_middle(&self) ->(f32,f32)
    {
        let q =  self.x_spans[self.row_count as usize/2];

        ((q.0+ q.1)as f32/2.0,
         self.min_row as f32 + self.row_count as f32/2.0)
    }

    pub fn left_to_right_for_other(&self, my_row0_l2r:bool, other: &FloodStitchRegion) ->bool
    {
        let preserve = (self.min_row - other.min_row) % 2 == 0;

        my_row0_l2r == preserve
    }
}

impl Debug for FloodStitchRegion
{
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        f.debug_struct("FloodStitchRegion")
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
        RegionAssembler {
            horiz_runs: hr,
            //consumed: consumed,
        }
    }

    pub fn assemble_regions(hr: Vec<PixelRun>) ->Vec< FloodStitchRegion >
    {
        //println!("assemble_regions({:?})", &hr);
        let rval = RegionAssembler::new(hr).assemble_regions_(&None);
        if false {println!("assemble_regions() = {:?}", &rval);}
        rval
    }

    pub fn assemble_regions_(mut self, scale_info:&Option<ScaleInfo>) -> Vec< FloodStitchRegion >
    {
        let idx0 = match self.index_of_first_run() {
            None => return vec![],
            Some(idx) => idx,
        };

        let mut curr = self.horiz_runs.remove(idx0);
        println!("first run : {:?}", curr);

        let mut accum = Vec::new();
        let mut rval = Vec::new();

        while !self.horiz_runs.is_empty() {
            let connected_above: Vec<usize> = self.connected_runs(&curr, SearchDirection::RowDecreasing);
            let connected: Vec<usize> = self.connected_runs(&curr, SearchDirection::RowIncreasing);
            if connected_above.is_empty() {
                if connected.is_empty() {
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

                if connected.is_empty() {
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
        if !accum.is_empty() {
            rval.push(accum);
        }

        let rval:Vec<FloodStitchRegion> = rval.iter()
            .map(|r| FloodStitchRegion::new(r))
            .collect();

        if true {
            let _ = SVGRegionDebug::dump_regions(&rval, "/tmp/regions.svg", scale_info);
        }

        rval
    }

    pub fn index_of_first_run(&self) ->Option<usize>
    {
        if self.horiz_runs.is_empty() {
            return None;
        }

        let mut rval = 0;

        for i in 1..self.horiz_runs.len() {
            if self.horiz_runs[i].row < self.horiz_runs[rval].row {
                rval = i;
            }
        }

        Some(rval)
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

        rval
    }
}

//

//
//

#[allow(non_snake_case)]
pub fn L2(dx: f32, dy:f32) ->f32
{
    (dx*dx+dy*dy).sqrt()
}

pub fn lerp(x1:f32, t:f32, x2:f32) ->f32
{
    (1.-t)*x1 + t*x2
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
    if false {
        //for runs in &multi {
            println!("horiz_runs {{");
            for run in &runs {
                println!("    {:?}", run);
            }
            println!("}}");
        //}
    }

    match SVGRegionDebug::dump_strips(&runs, "/tmp/runs.svg") {
        Ok(_) => {},
        Err(e) => println!("disappointment {}", e)
    }

    RegionAssembler::assemble_regions(runs)
}

//

//

pub mod baste_maze {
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
            Cell {
                //x0:x0, y0:y0,
                north:false, south:false, east:false, west:false,
            }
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
            MazeFiller {
                ncols,
                nrows,
                x_res,
                y_res,
                scouted:vec![false; ncols*nrows],
                map,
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

            rval
        }

        pub fn map_at(&self, u:usize, v:usize) -> &Option<Cell>
        {
            &self.map[u+v*self.ncols]
        }

        pub fn map_at_mut(&mut self, u:usize, v:usize) -> &mut Option<Cell>
        {
            &mut self.map[u+v*self.ncols]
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

        true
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

        None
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
            let blockiness = (u, v);

            maze.set_first_cell(u,v);
            maze.scout_adjacent_cells(u,v, img, color);

            while !maze.perimeter.is_empty() {
                let choice = rng.gen_range(0, maze.perimeter.len());
                let (u,v) = maze.perimeter.remove(choice);

                //println!("chose {},{}", u,v);

                *maze.map_at_mut(u, v) = Some(Cell::new(u*x_res,v*y_res));

                let options:Vec<(i32,i32)> = maze.connectivity_options(u,v);
                if !options.is_empty() {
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

            maze.stitch_from(&mut point_list, blockiness.0, blockiness.1, 0);
        }

        point_list
    }
}
//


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
use flood_stitch_plan::{StitchTreeNode, StitchTree};

#[cfg(test)]
pub fn guess_first_non_canyon_stitch(node: &StitchTreeNode)
    ->Option<&(f32,f32)>
{
    match node {
        StitchTreeNode::SubRegion(_tag, subtree) => {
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

#[cfg(test)]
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

#[cfg(test)]
pub mod test
{
    use super::*;
    use ::StitchFillPattern;
    use embroidery_stitcher::EmbroideryStitcher;
    use pixel_run::PixelRun;
    use flood_stitch_plan::{FloodStitchPlan, recurse_region_sequence, FloodStitchIdea};
    use ::{StitchFillPlan, Narrator};
    use svg_diag::SVGCanyonDiagram;
    use cracked_row::CrackDirection;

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
        match sequence_regions(vec![r1,r2, r3], &None, &mut None) {
            None => assert!(false),
            Some((plan, orphans)) => {
                //assert_eq!(!plan.row_increasing, false);

                assert_eq!(orphans.len(), 0);

                assert_eq!(plan.tag, 0);
                assert_eq!(plan.successors.len(), 2);

                let plan2:&FloodStitchPlan = &plan.successors[1].clone()
                    .into_plan(true, true);
                println!("{:?}", plan2);
                assert_eq!(plan2.tag, 2);
                assert_eq!(plan2.region.min_row, 2);
                assert_eq!(plan2.region.x_spans[0].0, 70);
                //assert_eq!(!plan2.row_increasing, true);
                assert_eq!(plan2.row0_left_to_right, true);

                let plan3:&FloodStitchPlan = &plan.successors[0].clone()
                    .into_plan(true, true);
                println!("{:?}", plan3);
                assert_eq!(plan3.tag, 1);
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
        match sequence_regions(vec![r1,r2, r3, r4],&None, &mut None) {
            None => assert!(false),
            Some((plan,orphans)) => {
                //assert_eq!(!plan.row_increasing, false);

                assert_eq!(orphans.len(), 0);

                assert_eq!(plan.successors.len(), 2);
                assert_eq!(plan.tag, 0);

                {
                    let plan2:&FloodStitchPlan = &plan.successors[1].clone()
                        .into_plan(true, true);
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
                }

                let plan4:&FloodStitchPlan = &plan.successors[0].clone()
                    .into_plan(true, true);
                println!("{:?}", plan4);
                assert_eq!(plan4.region.min_row, 2);
                assert_eq!(plan4.region.x_spans[0].0, 10);
                //assert_eq!(!plan4.row_increasing, false);
                assert_eq!(plan4.row0_left_to_right, true);
            }
        }

    }

    fn crack_region_1() -> FloodStitchRegion {
        FloodStitchRegion::new(&vec![
            PixelRun {
                row: 6,
                min_x: 24,
                max_x: 50,
            }, PixelRun {
                row: 7,
                min_x: 20,
                max_x: 52,
            },
        ])
    }

    #[test]
    fn test_crack_direction_1()
    {
        let r1 = crack_region_1();
        let fsp = FloodStitchIdea ::new(r1, vec![], vec![], 0)
            .into_plan(true, false);

        let crack = fsp.crack_top(|x| x as f32);

        assert_eq!(crack.0, 24.);
        assert_eq!(crack.1, CrackDirection::OrGreater);
    }

    #[test]
    fn test_crack_direction_2()
    {
        let r1 = crack_region_1();
        let fsp = FloodStitchIdea ::new(r1, vec![], vec![], 0)
            .into_plan(true, true);

        let crack = fsp.crack_top(|x| x as f32);

        let crack = fsp.crack(|x|x, fsp.region.row_count-1);
        assert_eq!(crack.0, 20);
        assert_eq!(crack.1, CrackDirection::OrGreater);
    }

    #[test]
    fn test_crack_direction_3()
    {
        let r1 = crack_region_1();
        let fsp = FloodStitchIdea ::new(r1, vec![], vec![], 0)
            .into_plan(true, false);

        let mut points:Vec<(f32,f32)> = Vec::new();
        fsp.stitch_a_row(0, &tatami4(1.0), 1.0, &mut points);
        println!("{:?}", points);
        assert_eq!(points.last().unwrap().0, 24.0);

        let crack = fsp.crack(|x|x, 0);
        assert_eq!(crack.0, 24);
        assert_eq!(crack.1, CrackDirection::OrGreater);
    }

    fn rect(min_row:i32, row_count:usize, min_x:i32, max_x:i32) -> FloodStitchRegion
    {
        let x_spans = (0..row_count).map(|_row| (min_x, max_x)).collect();
        FloodStitchRegion {
            min_row,
            row_count,
            x_spans,
        }
    }

    #[test]
    fn test_huge_transition_1() -> Result<(), std::io::Error>
    {
        use embroidery_stitcher::ThreadColor;

        let (idea, _orphans) = sequence_regions(vec![
            rect(10,10, 20,30),
            rect(20,5, -10, 30)
        ],&None, &mut None).unwrap();

        let plan = idea.into_plan(true, true);

        let pitch = 1.;
        let stitch_plan = tatami4(pitch);
        let mut point_list = Vec::new();
        plan.stitch(&mut point_list, &stitch_plan, pitch, None, &mut SVGCanyonDiagram::none());
        let mut es = EmbroideryStitcher::new(vec![ ThreadColor::new(1, 0,0,0, "lack")],
                                             "/tmp/huge_transition1.csv")?;
        es.set_svg("/tmp/huge_transition1.svg");

        super::super::stitch_point_list(&mut es, &mut point_list)?;

        Ok(())
    }

    pub fn tatami4(pitch: f32) -> StitchFillPlan {
        StitchFillPlan::new(0., pitch, StitchFillPattern::tatami(4.), 0.)
    }

    #[test]
    fn test_huge_transition_2() -> Result<(), std::io::Error>
    {
        use embroidery_stitcher::ThreadColor;

        let (idea, _orphans) = sequence_regions(vec![
            rect(10,9, 20,30),
            rect(19,5, 20, 60)
        ],&None, &mut None).unwrap();

        let pitch = 1.;
        let stitch_plan = StitchFillPlan::new(0., pitch, StitchFillPattern::tatami(4.), 0.);
        let mut point_list = Vec::new();
        let plan = idea.into_plan(true, true);
        plan.stitch(&mut point_list, &stitch_plan, pitch, None, &mut SVGCanyonDiagram::none());
        let mut es = EmbroideryStitcher::new(vec![ ThreadColor::new(1, 0,0,0, "lack")],
                                             "/tmp/huge_transition2.csv")?;
        es.set_svg("/tmp/huge_transition2.svg");

        super::super::stitch_point_list(&mut es, &mut point_list)?;

        Ok(())
    }

    fn plan_1() -> FloodStitchIdea {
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
        let idea = recurse_region_sequence(&regions, &mut handled, 0);

        println!("idea = {:#?}", &idea);

        assert!(!handled.iter().any(|h| !h));
        idea
    }

    #[test]
    fn test_crack_generation1()
    {
        let mut narrator = Narrator::stdout();

        let plan = plan_1().into_plan(true, true);

        assert_eq!(plan.successors.len(), 3);

        let fill_plan = tatami4(0.1);

        let cracks = plan.cracks_for_row(0, 1.1, &mut narrator);
        println!("cracks = {:?}", cracks);
        let runs = plan.cracked_runs_for_row(0, 1.1, true, &fill_plan, &mut narrator);
        println!("runs = {:?}", runs);

        // XXx were you going to test anything else?
    }

    #[test]
    fn test_crack_generation2()
    {
        let mut narrator = Narrator::stdout();

        let row_increasing = false;
        let plan = plan_1().into_plan(true, row_increasing);

        assert_eq!(plan.successors.len(), 3);

        let pitch = 1.0;

        let fill_plan = tatami4(pitch);

        let cracks = plan.cracks_for_row(0, pitch, &mut narrator);
        println!("cracks = {:?}", cracks);
        let runs = plan.cracked_runs_for_row(0, pitch, true, &fill_plan, &mut narrator);
        println!("runs = {:?}", runs);

        let node = plan.stitch_(None, &fill_plan, pitch, None, &mut SVGCanyonDiagram::none());

        println!("{:#?}", node);


        if let StitchTreeNode::SubRegion(_tag, subnodes) = &node {

            if true {
                let region_stitches:Vec<(usize, Option<(f32,f32)>)> = debug_harvest_subregion_first_stitches(subnodes);
                println!(" first stitches of regions = {:?}", region_stitches);
            } else {
                for subnode in &subnodes.nodes {
                    let tag =
                        if let StitchTreeNode::SubRegion(tag, _nodes) = subnode {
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
