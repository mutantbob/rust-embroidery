use super::RGBImage;
use std::cmp::{max,min,Ordering};

#[derive(PartialEq)]
pub enum SearchDirection
{
    RowIncreasing,
    RowDecreasing,
}

pub struct SearchFront
{
    direction: SearchDirection,
    src: PixelRun,
    min_x: i32,
    max_x: i32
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
    row:i32,
    min_x:i32,
    max_x:i32,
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
        for i in first..after_last {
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

#[derive(Clone)]
pub struct FloodStitchRegion
{
    min_row: i32,
    row_count: i32,
    x_spans: Vec<(i32,i32)>,
}

impl FloodStitchRegion
{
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
            row_count:row_count,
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

//

pub struct RegionAssembler
{
    horiz_runs: Vec<PixelRun>,
    consumed: Vec<bool>,
}

impl RegionAssembler
{
    pub fn new(hr: Vec<PixelRun>) -> RegionAssembler
    {
        let consumed = vec![false; hr.len()];
        return RegionAssembler {
            horiz_runs: hr,
            consumed: consumed,
        }
    }

    pub fn assemble_regions(hr: Vec<PixelRun>) ->Vec< FloodStitchRegion >
    {
        return RegionAssembler::new(hr).assemble_regions_();
    }

    pub fn assemble_regions_(&mut self) -> Vec< FloodStitchRegion >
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
            SVGRegionDebug::dump_regions(&rval, "/tmp/regions.svg");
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

pub struct FloodStitchPlan
{
    region: FloodStitchRegion,
    row_increasing: bool,
    start_left_to_right: bool,
    successors: Vec<FloodStitchPlan>,
}

impl FloodStitchPlan
{
    pub fn new(region:FloodStitchRegion, row_increasing:bool, start_left_to_right: bool) -> FloodStitchPlan
    {
        return FloodStitchPlan {
            region: region,
            row_increasing: row_increasing,
            start_left_to_right: start_left_to_right,
            successors: Vec::new(),
        }
    }

    pub fn ends_left_to_right(&self) -> bool
    {
        let nrows = self.region.row_count;
        return if nrows%2==0 { ! self.start_left_to_right } else { self.start_left_to_right }
    }
}

//
//

pub fn regionize(img: RGBImage, color: (u8, u8, u8)) ->Option<Vec<FloodStitchRegion>>
{
    let all_found = match find_horiz_runs(&img, color) {
        None => return None,
        Some(x) => x,
    };

    match SVGRegionDebug::dump_strips(&all_found, "/tmp/runs.svg") {
        Ok(_) => {},
        Err(e) => println!("disappointment {}", e)
    }

    let rval = RegionAssembler::assemble_regions(all_found);
    if rval.len()>0 {
        return Some(rval);
    } else {
        return None;
    }
}

pub fn find_horiz_runs(img: &RGBImage, color: (u8, u8, u8)) -> Option<Vec<PixelRun>> {
//println!("regionize");
    let mut visited = VisitedMap::new(img.width, img.height);
    let addr = find_first_pixel(&img, &color)?;

    let (found, mut searches) = find_first_run(addr.0, addr.1, &img, color);
    //println!(" pixel run {:?}", found);
    visited.mark_visited(&found);
    let mut all_found = Vec::new();
    all_found.push(found);
    while searches.len() > 0 {
        let next = searches.pop().unwrap();
        let (found, mut more) = search_for_more_runs(&next, &img, color, &mut visited);
        for run in found.iter() {
            //println!("found more {:?}", run);
            visited.mark_visited(&run);
            all_found.push(*run);
        }

        searches.append(&mut more);
    }

    Some(all_found)
}

pub fn find_first_pixel(img: &RGBImage, color: &(u8, u8, u8)) -> Option< (i32, i32) >
{
    for r in 0..img.height {
        for c in 0..img.width {
            if img.match_at(c, r, *color) {
                //println!("found color at r{},c{}", r, c);
                return Some((r, c));
            }
        }
    }
    None
}

pub fn find_first_run(row: i32, col: i32, img: &RGBImage, color: (u8, u8, u8)) -> (PixelRun, Vec<SearchFront>)
{
    let w = img.width;
    let mut x = col;
    while x >= 0 {
        if img.match_at(x,row, color) {
            x -= 1;
        } else { break; }
    }

    let min_x = x + 1;

    let mut x = col;
    while x < w {
        if img.match_at(x,row, color) {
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
    match prev.direction {
        SearchDirection::RowIncreasing => {
            let y = prev.src.row + 1;
            let mut x1 = prev.src.min_x;
            if verbose {
                println!("check left side of {},{}", x1, y);
            }
            // check the left side
            if img.match_at(x1, y, color) && !visited.at(prev.src.min_x, y) {
                let min_x = scan_left(img, x1, y, color, visited);
                if verbose { println!("scan_left(,{},{},,) = {}", x1, y, min_x); }
                let max_x = scan_right(img, x1, y, color, visited);
                let new_run = PixelRun { row: y, min_x: min_x, max_x: max_x };
                runs.push(new_run);
                search_fronts.push(SearchFront::new(SearchDirection::RowDecreasing, new_run, 0, x1 - 1));
                search_fronts.push(SearchFront::new(SearchDirection::RowIncreasing, new_run, 0, img.width - 1));
                x1 = max_x + 1;
            }
            if verbose { println!("sweep right from {},{}", x1, y); }
            // sweep right
            while x1 < prev.max_x {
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
                            search_fronts.push(SearchFront::new(SearchDirection::RowDecreasing, new_run, prev.max_x + 1, img.width));
                        }
                        search_fronts.push(SearchFront::new(SearchDirection::RowIncreasing, new_run, 0, img.width - 1));
                        x1 = max_x + 1;
                    }
                }
            }
        },
        SearchDirection::RowDecreasing => {
            let y = prev.src.row - 1;
            let mut x1 = prev.src.min_x;
            if verbose {
                println!("check left side of {},{}", x1, y);
            }
            // check the left side
            if img.match_at(x1, y, color) && !visited.at(prev.src.min_x, y) {
                let min_x = scan_left(img, x1, y, color, visited);
                if verbose { println!("scan_left(,{},{},,) = {}", x1, y, min_x); }
                let max_x = scan_right(img, x1, y, color, visited);
                let new_run = PixelRun { row: y, min_x: min_x, max_x: max_x };
                runs.push(new_run);
                search_fronts.push(SearchFront::new(SearchDirection::RowIncreasing, new_run, 0, x1 - 1));
                search_fronts.push(SearchFront::new(SearchDirection::RowDecreasing, new_run, 0, img.width - 1));
                x1 = max_x + 1;
            }
            if verbose { println!("sweep right from {},{}", x1, y); }
            // sweep right
            while x1 < prev.max_x {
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
                            search_fronts.push(SearchFront::new(SearchDirection::RowIncreasing, new_run, prev.max_x + 1, img.width));
                        }
                        search_fronts.push(SearchFront::new(SearchDirection::RowDecreasing, new_run, 0, img.width - 1));
                        x1 = max_x + 1;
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
    while true {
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

    return rval;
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

pub fn sequence_regions(regions: &Vec<FloodStitchRegion>) -> Option<FloodStitchPlan>
{
    let first_idx = find_index_of_least(regions, |a,b| a.min_row.cmp(&b.min_row))?;

    let mut handled = vec![false; regions.len()];

    let rval = recurse_region_sequence(regions, &mut handled, first_idx, true, true);

    if let Ok(mut svg) = SVGRegionDebug::new("/tmp/sequence.svg") {
        for i in 0..regions.len() {
            svg.dump_region(&regions[i], Some(format!("{}",i)));
        }

        svg.dump_flood_plan(&rval);
    }

    return Some(rval);
}

pub fn recurse_region_sequence(regions: &Vec<FloodStitchRegion>, handled:&mut Vec<bool>, target_idx: usize, row_increasing:bool, start_left_to_right:bool)
    ->FloodStitchPlan
{
    let curr = & regions[target_idx];
    handled[target_idx] = true;

    let y1 = curr.min_row + curr.row_count;
    let mut successor_indices:Vec<usize> = (0..regions.len())
        .filter(|i:&usize| !handled[*i] && regions[*i].min_row == y1)
        .collect();

    println!("recurse_region_sequence( [{}] )", target_idx);
    let mut rval = FloodStitchPlan::new(curr.clone(), true, start_left_to_right);
    if successor_indices.len()>0 {

        let cmp :Box<Fn(&usize,&usize)->Ordering>;
        let ends_left_to_right = rval.ends_left_to_right();
        if ends_left_to_right {
            cmp = Box::new(|a:&usize,b:&usize| a.cmp(b));
        } else {
            cmp = Box::new(|a:&usize,b:&usize| b.cmp(a))
        }
        successor_indices.sort_by(|a,b|cmp(a,b));

        println!("successors:\t{:?})", successor_indices);

        let mut successors :Vec<FloodStitchPlan> = Vec::new();
        successors.push(recurse_region_sequence(regions, handled, successor_indices.remove(0), true, !ends_left_to_right));
        while successor_indices.len() > 0 {
            successors.push(recurse_region_sequence(regions, handled, successor_indices.remove(0), false, !ends_left_to_right));
        }
        successors.reverse();
        rval.successors.append(&mut successors);
    }

    return rval;
}

//

use std::fs::File;
use std::io::Write;

pub struct SVGRegionDebug
{
    f: File,
    finished: bool,
    fname:String,
}

impl SVGRegionDebug
{

    pub fn new(fname:&str) -> Result<SVGRegionDebug, std::io::Error>
    {
        let mut f = File::create(fname)?;

        f.write_all(embroidery_stitcher::svg_header(400,400).as_bytes())?;

        Ok( SVGRegionDebug{
            f:f,
            finished:false,
            fname:String::from(fname),
        } )
    }

    pub fn dump_strips(strips: &Vec<PixelRun>, fname:&str) ->Result<(), std::io::Error>
    {
        let mut svg = SVGRegionDebug::new(fname)?;

        for strip in strips.iter() {
            svg.dump_strip(&strip)?;
        }

        Ok(())
    }

    pub fn dump_strip(&mut self, strip:&PixelRun)->Result<(), std::io::Error>
    {
        let d = format!("M {},{} H {}", strip.min_x, strip.row, strip.max_x+1);
        let svg = format!(r#"<path d="{}" style="fill:none; stroke:#000; stroke-width: 0.2px"/>\n"#, d);

        return self.f.write_all(svg.as_bytes());
    }

    pub fn dump_regions(regions: &Vec<FloodStitchRegion>, fname: &str) ->Result<(), std::io::Error>
    {
        let mut svg = SVGRegionDebug::new(fname)?;

        for i in 0..regions.len() {
            let region = &regions[i];
            svg.dump_region(region, Some(format!("{}", i)))?;
        }

        Ok(())
    }

    pub fn dump_region(&mut self, region: &FloodStitchRegion, label: Option<String>) -> Result<(), std::io::Error>
    {
        let mut d:String = String::from("M");

        for i in 0..region.x_spans.len() {
            d.push_str( &format!(" {},{}", region.x_spans[i].0, region.min_row+i as i32));
        }
        for i in (0..region.x_spans.len()).rev() {
            d.push_str( &format!(" {},{}", region.x_spans[i].1, region.min_row+i as i32));
        }
        d.push_str(" Z");

        let mut svg = format!(r#"<path d="{}" style="fill:none; stroke:#000; stroke-width: 0.8px; stroke-linejoin: round"/>\n"#, d);

        if let Some(label) = label {
            let (x,y) = region.debug_diagram_middle();
            let svg2 = format!(r#"<text x="{}" y="{}" style="fill:#0c0; stroke:none; font-family: serif; font-size: 8px">{}</text>"#,
                               x,y, label);
            svg.push_str(&svg2);
        }

        return self.f.write_all(svg.as_bytes());
    }

    pub fn dump_flood_plan(&mut self, plan: &FloodStitchPlan) ->Result<(), std::io::Error>
    {
        let mut d = format!("M{}", self.flood_plan_recurse(plan).0);

        let path = format!(r#"<path style="fill:none; stroke:#00f; stroke-width:2px" d="{}"/>\n"#, d);

        return self.f.write_all(path.as_bytes());
    }

    pub fn flood_plan_recurse(&self, plan: &FloodStitchPlan) -> (String,String)
    {
        let(x,y) = plan.region.debug_diagram_middle();
        let mut d = format!(" {},{}", x,y );
        let mut retro = String::new();
        for i in 0..plan.successors.len() {
            let subplan = &plan.successors[i];
            d.push_str(&retro);
            let (outgoing,retro_) = self.flood_plan_recurse(subplan);
            retro = format!("{} {},{}",retro_,x,y+5.*i as f32);
            d.push_str(&outgoing)
        }
        return (d,retro);
    }

    pub fn finish(&mut self) -> Result<(), std::io::Error>
    {
        self.f.write(b"</svg>\n")?;
        self.finished = true;

        println!("wrote {}", self.fname);

        Ok(())
    }
}

impl Drop for SVGRegionDebug
{
    fn drop(&mut self)
    {
        self.finish(); // ignore Result
    }
}
