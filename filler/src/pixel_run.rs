use crate::{BoolImage, RGBImage};
use std::convert::TryFrom;

#[derive(Debug, Clone, Copy)]
pub struct PixelRun {
    pub row: i32,
    pub min_x: i32,
    pub max_x: i32,
}

#[derive(PartialEq, Debug, Copy, Clone)]
pub enum SearchDirection {
    RowIncreasing,
    RowDecreasing,
}

#[derive(Debug)]
#[must_use]
pub struct SearchFront {
    direction: SearchDirection,
    src: PixelRun,
    min_x: i32,
    max_x: i32, // XXX is this the image max, or the run max?
}

impl SearchFront {
    pub fn new(direction: SearchDirection, src: PixelRun, min_x: i32, max_x: i32) -> SearchFront {
        SearchFront {
            direction,
            src,
            min_x,
            max_x,
        }
    }
}

#[must_use]
pub struct VisitedMap {
    width: i32,
    //height:i32,
    visited: Vec<bool>,
}

impl VisitedMap {
    /// # Panics
    ///
    /// if scalar value conversions malfunction
    pub fn new(width: i32, height: i32) -> VisitedMap {
        let count = width * height;
        let visited = vec![false; usize::try_from(count).expect("wrap")];
        VisitedMap {
            width,
            //height,
            visited,
        }
    }

    /// # Panics
    ///
    /// if scalar value conversions malfunction
    pub fn mark_visited(self: &mut VisitedMap, run: &PixelRun) {
        let first = run.row * self.width + run.min_x;
        let after_last = run.row * self.width + run.max_x;
        for i in first..=after_last {
            self.visited[usize::try_from(i).expect("wrap")] = true;
        }
    }

    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[must_use]
    pub fn at(&self, x: i32, y: i32) -> bool {
        let idx = y * self.width + x;
        self.visited[usize::try_from(idx).expect("wrap")]
    }
}

#[must_use]
pub fn find_horiz_runs(img: &RGBImage, color: (u8, u8, u8)) -> Vec<PixelRun> {
    find_horiz_runs_bw(&BoolImage::equals(img, color))
}

#[allow(clippy::collapsible_else_if)]
#[must_use]
pub fn find_horiz_runs_bw(img: &BoolImage) -> Vec<PixelRun> {
    let mut rval = Vec::new();
    for row in 0..img.height {
        let mut run_start: Option<i32> = None;

        for col in 0..img.width {
            if img[(col, row)] {
                if run_start.is_none() {
                    run_start = Some(col);
                }
            } else {
                if let Some(min_x) = run_start {
                    rval.push(PixelRun {
                        row,
                        min_x,
                        max_x: col - 1,
                    });
                    run_start = None;
                }
            }
        }

        if let Some(min_x) = run_start {
            rval.push(PixelRun {
                row,
                min_x,
                max_x: img.width - 1,
            });
            //run_start = None;
        }
    }

    rval
}

#[must_use]
pub fn find_horiz_runs_old(img: &RGBImage, color: (u8, u8, u8)) -> Vec<Vec<PixelRun>> {
    //println!("regionize");
    let mut visited = VisitedMap::new(img.width, img.height);
    let mut rval = Vec::new();
    loop {
        match find_contiguous_horiz_runs(img, color, &mut visited) {
            None => {
                println!("found {} discontiguous pixel regions", rval.len());
                return rval;
            }
            Some(x) => rval.push(x),
        }
    }
}

fn find_contiguous_horiz_runs(
    img: &RGBImage,
    color: (u8, u8, u8),
    visited: &mut VisitedMap,
) -> Option<Vec<PixelRun>> {
    let addr = find_first_pixel(img, color, visited)?;

    let (found, mut searches) = find_first_run(addr.0, addr.1, img, color, visited);
    //println!(" first pixel run {:?}", &found);
    //println!(" searches = {:?}", &searches);
    visited.mark_visited(&found);
    let mut all_found = vec![found];
    while let Some(next) = searches.pop() {
        let (found, mut more) = search_for_more_runs(&next, img, color, visited);
        for run in found {
            //println!("found more {:?}", run);
            visited.mark_visited(&run);
            all_found.push(run);
        }

        searches.append(&mut more);
    }

    Some(all_found)
}

pub fn find_first_pixel(
    img: &RGBImage,
    color: (u8, u8, u8),
    visited: &mut VisitedMap,
) -> Option<(i32, i32)> {
    for r in 0..img.height {
        for c in 0..img.width {
            if img.match_at(c, r, color) && !visited.at(c, r) {
                //println!("found color at r{},c{}", r, c);
                return Some((r, c));
            }
        }
    }
    None
}

pub fn find_first_run(
    row: i32,
    col: i32,
    img: &RGBImage,
    color: (u8, u8, u8),
    visited: &mut VisitedMap,
) -> (PixelRun, Vec<SearchFront>) {
    let w = img.width;
    let mut x = col;
    while x >= 0 {
        if img.match_at(x, row, color) && !visited.at(x, row) {
            x -= 1;
        } else {
            break;
        }
    }

    let min_x = x + 1;

    let mut x = col;
    while x < w {
        if img.match_at(x, row, color) && !visited.at(x, row) {
            x += 1;
        } else {
            break;
        }
    }

    let max_x = x - 1;

    let found = PixelRun { row, min_x, max_x };

    let searches = vec![SearchFront::new(
        SearchDirection::RowIncreasing,
        found,
        0,
        w - 1,
    )];

    (found, searches)
}

pub fn search_for_more_runs(
    prev: &SearchFront,
    img: &RGBImage,
    color: (u8, u8, u8),
    visited: &mut VisitedMap,
) -> (Vec<PixelRun>, Vec<SearchFront>) {
    let verbose = false;

    let mut runs = Vec::new();
    let mut search_fronts = Vec::new();

    if verbose {
        println!(
            "search_for_more_runs(); prev.direction={:?} ; prev.row={}; Xs= {} .. {}",
            prev.direction, prev.src.row, prev.min_x, prev.max_x
        );
    }
    match prev.direction {
        SearchDirection::RowIncreasing => {
            let y = prev.src.row + 1;
            if y < img.height {
                let mut x1 = prev.src.min_x;
                if verbose {
                    println!("check left side of {x1},{y}");
                }
                // check the left side
                if img.match_at(x1, y, color) && !visited.at(prev.src.min_x, y) {
                    let min_x = scan_left(img, x1, y, color, visited);
                    if verbose {
                        println!("scan_left(,{x1},{y},,) = {min_x}");
                    }
                    let max_x = scan_right(img, x1, y, color, visited);
                    if verbose {
                        println!("scan_right(,{x1},{y},,) = {max_x}");
                    }
                    let new_run = PixelRun {
                        row: y,
                        min_x,
                        max_x,
                    };
                    runs.push(new_run);
                    search_fronts.push(SearchFront::new(
                        SearchDirection::RowDecreasing,
                        new_run,
                        0,
                        x1 - 1,
                    ));
                    search_fronts.push(SearchFront::new(
                        SearchDirection::RowIncreasing,
                        new_run,
                        0,
                        img.width - 1,
                    )); // XXX really?
                    x1 = max_x + 1;
                }
                if verbose {
                    println!("sweep right from {x1},{y}",);
                }
                // sweep right
                while x1 < prev.src.max_x {
                    match skip_gap_right(img, x1, y, color, visited, prev.max_x) {
                        None => {
                            if verbose {
                                println!("skip_gap_right(,{},{},,,{}) = None", x1, y, prev.max_x);
                            }
                            break;
                        }
                        Some(x2) => {
                            if verbose {
                                println!("skip_gap_right(,{x1},{y},,,{}) = {x2}", prev.max_x,);
                            }
                            let max_x = scan_right(img, x2, y, color, visited);
                            if verbose {
                                println!("scan_right(,{x2},{y},,) = {max_x}");
                            }

                            let new_run = PixelRun {
                                row: y,
                                min_x: x2,
                                max_x,
                            };
                            runs.push(new_run);
                            println!(
                                "build new search fronts prev.src.max_x={}; img.width={} ",
                                prev.src.max_x, img.width
                            );
                            if max_x > prev.src.max_x {
                                println!("search from y={}, decreasing", new_run.row);
                                search_fronts.push(SearchFront::new(
                                    SearchDirection::RowDecreasing,
                                    new_run,
                                    prev.src.max_x + 1,
                                    img.width,
                                )); // XXX really?
                            }
                            search_fronts.push(SearchFront::new(
                                SearchDirection::RowIncreasing,
                                new_run,
                                0,
                                img.width - 1,
                            )); // XXX really?
                            x1 = max_x + 1;
                        }
                    }
                }
            }
        }
        SearchDirection::RowDecreasing => {
            let y = prev.src.row - 1;
            if y >= 0 {
                let mut x1 = prev.min_x;
                if verbose {
                    println!("check left side of {x1},{y}");
                }
                // check the left side
                if img.match_at(x1, y, color) && !visited.at(x1, y) {
                    let min_x = scan_left(img, x1, y, color, visited);
                    if verbose {
                        println!("scan_left(,{x1},{y},,) = {min_x}",);
                    }
                    let max_x = scan_right(img, x1, y, color, visited);
                    let new_run = PixelRun {
                        row: y,
                        min_x,
                        max_x,
                    };
                    runs.push(new_run);
                    search_fronts.push(SearchFront::new(
                        SearchDirection::RowIncreasing,
                        new_run,
                        0,
                        x1 - 1,
                    ));
                    search_fronts.push(SearchFront::new(
                        SearchDirection::RowDecreasing,
                        new_run,
                        0,
                        img.width - 1,
                    )); // XXX really?
                    x1 = max_x + 1;
                }
                if verbose {
                    println!("sweep right from {x1},{y}");
                }
                // sweep right
                while x1 < prev.src.max_x {
                    match skip_gap_right(img, x1, y, color, visited, prev.max_x) {
                        None => {
                            if verbose {
                                println!("skip_gap_right(,{x1},{y},,,{}) = None", prev.max_x);
                            }
                            break;
                        }
                        Some(x2) => {
                            if verbose {
                                println!("skip_gap_right(,{x1},{y},,,{}) = {x2}", prev.max_x,);
                            }
                            let max_x = scan_right(img, x2, y, color, visited);
                            if verbose {
                                println!("scan_right(,{x2},{y},,) = {max_x}");
                            }

                            let new_run = PixelRun {
                                row: y,
                                min_x: x2,
                                max_x,
                            };
                            runs.push(new_run);
                            if max_x > prev.max_x {
                                search_fronts.push(SearchFront::new(
                                    SearchDirection::RowIncreasing,
                                    new_run,
                                    prev.max_x + 1,
                                    img.width,
                                )); // XXX really?
                            }
                            search_fronts.push(SearchFront::new(
                                SearchDirection::RowDecreasing,
                                new_run,
                                0,
                                img.width - 1,
                            )); // XXX really?
                            x1 = max_x + 1;
                        }
                    }
                }
            }
        }
    }

    (runs, search_fronts)
}

pub fn scan_left(
    img: &RGBImage,
    mut x: i32,
    row: i32,
    color: (u8, u8, u8),
    visited: &mut VisitedMap,
) -> i32 {
    while x >= 0 && img.match_at(x, row, color) && !visited.at(x, row) {
        x -= 1;
    }
    x + 1
}

pub fn scan_right(
    img: &RGBImage,
    mut x: i32,
    row: i32,
    color: (u8, u8, u8),
    visited: &mut VisitedMap,
) -> i32 {
    while x < img.width && img.match_at(x, row, color) && !visited.at(x, row) {
        x += 1;
    }
    x - 1
}

// #[allow(clippy::needless_return)]
pub fn skip_gap_left(
    img: &RGBImage,
    mut x: i32,
    row: i32,
    color: (u8, u8, u8),
    visited: &mut VisitedMap,
    min_x: i32,
) -> Option<i32> {
    while x >= 0 {
        if visited.at(x, row) {
            return None;
        }
        if img.match_at(x, row, color) {
            break;
        }
        x -= 1;
        if x < min_x {
            return None;
        }
    }
    if x >= 0 {
        Some(x)
    } else {
        None
    }
}

// #[allow(clippy::needless_return)]
pub fn skip_gap_right(
    img: &RGBImage,
    mut x: i32,
    row: i32,
    color: (u8, u8, u8),
    visited: &mut VisitedMap,
    max_x: i32,
) -> Option<i32> {
    while x < img.width {
        if visited.at(x, row) {
            return None;
        }
        if img.match_at(x, row, color) {
            break;
        }
        x += 1;
        if x > max_x {
            return None;
        }
    }
    if x < img.width {
        //println!("skip_gap_right returns {} ; pix={:?}, v={}", x, &img[ (x,row) ], visited.at(x,row));
        Some(x)
    } else {
        None
    }
}
