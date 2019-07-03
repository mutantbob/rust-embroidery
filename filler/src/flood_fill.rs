use super::RGBImage;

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

pub fn regionize(img: RGBImage, color: (u8, u8, u8))
{
    println!("regionize");
    let w = img.width;
    let h = img.height;

    let mut visited = VisitedMap::new(w,h);

    println!(" p[0][0] = {:?}", &img[(0,0)]);

    let addr = find_first_pixel(&img, &color);

    let addr = match addr {
        None => return,
        Some(a) => a,
    };

    let (found, mut searches) = find_first_run(addr.0, addr.1, &img, color);
    println!(" pixel run {:?}", found);
    visited.mark_visited(&found);

    let mut all_found = Vec::new();
    all_found.push(found);

    while searches.len()>0 {
        let next = searches.pop().unwrap();
        let (found, mut more) = search_for_more_runs(&next, &img, color, &mut visited);
        for run in found.iter() {
            println!("found more {:?}", run);
            visited.mark_visited(&run);
            all_found.push(*run);
        }

        searches.append(&mut more);
    }

    match SVGRegionDebug::dump(&all_found, "/tmp/regions.svg") {
        Ok(_) => {},
        Err(e) => println!("disappointment {}", e)
    }
}

pub fn find_first_pixel(img: &RGBImage, color: &(u8, u8, u8)) -> Option< (i32, i32) >
{
    for r in 0..img.height {
        for c in 0..img.width {
            if img.match_at(c, r, *color) {
                println!("found color at r{},c{}", r, c);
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
    let verbose = true;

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

    pub fn dump(strips: &Vec<PixelRun>, fname:&str) ->Result<(), std::io::Error>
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
