extern crate embroidery_stitcher;

use embroidery_stitcher::{EmbroideryStitcher};

pub fn stitch_point_list(es: &mut EmbroideryStitcher, point_list: &mut Vec<(f32,f32)>) -> Result<(), std::io::Error>
{
    let mut first : bool = true;
    for p in (&point_list).iter() {
        if first {
            es.jump(*p)?;
            first=false;
        } else {
            es.stitch(*p)?;
        }
    }

    point_list.clear();

    Ok(())
}

pub fn tatami_split_rect(stitch_points:&mut Vec< (f32,f32) >, x1:f32, x2:f32, x3:f32, y1:f32, y2:f32, run:f32, pitch:f32, square_sides:bool)
{
    let mut y=y1;

    let x2a = last_tatami_before(x1, run, x2+0.5*run, 0.50);
    // going down
    while y< y2 {
        stitch_horiz_run(stitch_points, x1, x2a, x1, y, run, true, square_sides);

        y += pitch;

        stitch_horiz_run(stitch_points, x2a, x1, x1+0.5*run, y, -run, square_sides, square_sides);

        y += pitch;
    }

    // bottom string
    {
        stitch_horiz_run(stitch_points, x1, x3, x1, y, run, square_sides, square_sides);
        y -= pitch;
    }

    // going up
    let fudge = 0.01;
    let mut x2b = x2a-fudge;
    if !square_sides {
        x2b -= 0.5*run;
    }
    let gap_fn :Box<Fn(f32)->f32>;
    if square_sides {
        gap_fn = Box::new(|y:f32| ->f32 {
            let t = (y - y1) / (y2 - y1);

            return pitch * (t*4.-3.);
        });
    } else {
        gap_fn = Box::new(|y:f32| ->f32 { pitch * (y - y1) / (y2 - y1)});
    }
    while y>y1 {
        let gap = gap_fn(y);
        stitch_horiz_run(stitch_points, x3, x2a- fudge + gap, x1+0.5*run+gap, y, -run, true, square_sides);

        y -= pitch;

        let gap = gap_fn(y);
        //let mut x = last_tatami_before(x1, run, x2, 0.);
        stitch_horiz_run(stitch_points, x2b+gap, x3, x1+gap, y, run, square_sides, square_sides);

        y -= pitch;
    }

}

pub fn tatami_split_rect2(stitch_points:&mut Vec< (f32,f32) >, x1:f32, x2:f32, x3:f32, y1:f32, y2:f32, run:f32, pitch:f32, square_sides:bool)
{
    let mut y=y1;

    let x2a = last_tatami_before(x1, run, x2, 0.5);
    // going down
    while y< y2 {
        let mut x = x1;
        while x < x2 {
            stitch_points.push( (x,y) );
            x += run;
        }
        if square_sides {
            stitch_points.push( (x2a,y) );
        }

        y += pitch;

        let mut x = x2a;
        while x>x1 {
            stitch_points.push( (x,y) );
            x -= run;
        }
        if square_sides {
            stitch_points.push( (x1,y) );
        }

        y += pitch;
    }

    // bottom string
    {
        let mut x = x1;
        while x<x3 {
            stitch_points.push( (x,y) );
            x += run;
        }
        if square_sides {
            stitch_points.push( (x3,y) );
        }
        y -= pitch;
    }

    // going up
    while y>y1 {
        let mut x = x3;
        while x > x2a-0.01 {
            stitch_points.push( (x,y) );
            if x==x3 {
                x = pitch + last_tatami_before(x1, run, x3-pitch, 0.5);
            } else {
                x -= run;
            }
        }
        if square_sides {
            stitch_points.push( (x2a,y) );
        }

        y -= pitch;

        let mut x = pitch+last_tatami_before(x1, run, x2, 0.);
        if square_sides {
            stitch_points.push( (x2a,y) );
            x += run;
        }

        while x<x3 {
            stitch_points.push( (x,y) );
            x += run;
        }
        if square_sides {
            stitch_points.push( (x3,y) );
        }

        y -= pitch;
    }

}

pub fn tatami_jiggy_rect(stitch_points:&mut Vec< (f32,f32) >, x1:f32, x3:f32, y1:f32, y2:f32, run:f32, pitch:f32)
{
    let mut y=y1;

    let jiggy = |row| row%12<6;

    let mut row=0;

    let x2a = last_tatami_before(x1, run, x1*0.4+x3*0.6, 0.5);
    let x2b = last_tatami_before(x1, run, x1*0.6+x3*0.4, 0.5);
    // going down
    while y< y2 {
        let mut x = x1;

        let x2;
        if jiggy(row) {
            x2 = x2a;
        } else {
            x2 = x2b;
        }

        while x < x2 {
            stitch_points.push( (x,y) );
            x += run;
        }

        y += pitch;
        row += 1;

        let mut x = x2;
        while x>x1 {
            stitch_points.push( (x,y) );
            x -= run;
        }

        y += pitch;
        row += 1;
    }

    // bottom string
    {
        let mut x = x1;
        while x<x3 {
            stitch_points.push( (x,y) );
            x += run;
        }
        y -= pitch;
        row -=1;
    }

    // going up
    while row >=0 {
        let x2;
        if jiggy(row) {
            x2 = x2a;
        } else {
            x2 = x2b;
        }

        let mut x = x3;
        while x > x2-0.01 {
            stitch_points.push( (x,y) );
            if x==x3 {
                x = last_tatami_before(x1, run, x3, 0.5);
            } else {
                x -= run;
            }
        }

        y -= pitch;
        row -= 1;

        let mut x = last_tatami_before(x1, run, x2, 0.);
        while x<x3 {
            stitch_points.push( (x,y) );
            x += run;
        }

        y -= pitch;
        row -=1;
    }

}

/**
@param fence the fraction of quant to subtract out
*/
pub fn quantize_up(x: f32, x0: f32, quant:f32, phase:f32, fence:f32) -> f32
{
    let n = ( (x-x0)/quant - phase-fence).ceil();
    return (n+phase)*quant + x0;
}

/**
@param fence the fraction of quant to subtract out
*/
pub fn quantize_down(x: f32, x0: f32, quant:f32, phase:f32, fence:f32) -> f32
{
    let n = ( (x-x0)/quant - phase-fence).floor();
    return (n+phase)*quant + x0;
}

pub fn stitch_horiz_run(stitch_points: &mut Vec< (f32,f32)>, start_x:f32, end_x: f32, anchor_x:f32, y:f32, stride:f32, stitch_first: bool, stitch_last: bool)
{
    let cmp :fn(f32,f32)->bool;
    let mut x1;
    if stride<0. {
        cmp = |x, before| x < before;
        x1 = quantize_up(start_x, anchor_x, stride, 0.0, 0.1);
    } else {
        cmp = |x, before| x > before;
        x1 = quantize_up(start_x, anchor_x, stride, 0.0, 0.1);
    }
    if cmp(x1, start_x) && stitch_first {
        stitch_points.push( (start_x,y) );
    }
    while cmp(end_x, x1) {
        stitch_points.push( (x1,y) );
        x1 += stride;
    }
    if stitch_last {
        stitch_points.push( (end_x,y) );
    }
}

pub fn stitch_horiz_run2(stitch_points: &mut Vec< (f32,f32)>, start_x:f32, end_x: f32, row:i32, plan: &StitchFillPlan, stitch_first: bool, stitch_last: bool)
{
    let y = plan.y_for_row(row);
    if end_x > start_x {
        let mut col = plan.next_col_after_x(row, start_x);
        let mut x = plan.x_for_pos(row, col);
        if  stitch_first && start_x < x {
            stitch_points.push( (start_x,y) )
        }
        while x<end_x {
            stitch_points.push( (x,y) );

            col += 1;
            x = plan.x_for_pos(row,col);
        }
        if x==end_x || stitch_last && x>end_x {
            stitch_points.push( (end_x,y) );
        }
    } else {
        let mut col = plan.prev_col_before_x(row, start_x);
        let mut x = plan.x_for_pos(row, col);
        if  stitch_first && start_x > x {
            stitch_points.push( (start_x,y) )
        }
        while x>end_x {
            stitch_points.push( (x,y) );

            col -= 1;
            x = plan.x_for_pos(row,col);
        }
        if x==end_x || stitch_last && end_x>x {
            stitch_points.push( (end_x,y) );
        }
    }
}

pub fn tatami_rect(stitch_points: &mut Vec< (f32,f32)>, x1:f32, x2:f32, y1:f32, y2:f32, run:f32, pitch:f32, square_sides:bool)
{
    let mut y=y1;

    while y< y2 {
        stitch_horiz_run(stitch_points, x1, x2, x1, y, run,
                         square_sides, square_sides);

        y += pitch;

        stitch_horiz_run(stitch_points, x2, x1, x1+0.5*run, y, -run,
                         square_sides, square_sides);

        y += pitch;
    }
}

pub fn tatami_rect_fancy(stitch_points: &mut Vec< (f32,f32)>, x1:f32, x2:f32, start_row:i32, end_row:i32, plan:&StitchFillPlan, square_sides:bool)
{
    let mut row = start_row;
    let increasing_rows = start_row < end_row;

    while if increasing_rows {row<=end_row} else {row>=end_row} {
        if (row%2==0) == increasing_rows {
            stitch_horiz_run2(stitch_points, x1, x2, row, &plan,
                              square_sides, square_sides);
        } else {
            stitch_horiz_run2(stitch_points, x2, x1, row, &plan,
                              square_sides, square_sides);
        }

        if increasing_rows { row += 1; } else { row -=1; }
    }
}

#[derive(Copy, Clone, Debug)]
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
            println!("checking {} to {} at {}",crack.0, x, i);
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
    return stitch_points.len() as i32-1;
}

pub fn crack_stitch_points(stitch_points: &Vec<(f32,f32)>, cracks:&Vec<(f32, CrackDirection)>) -> Vec<Vec<(f32,f32)>>
{
    let mut rval = Vec::new();

    let mut mark:usize=0;
    let mut i=0;
    while i<cracks.len() {

        let cursor = index_to_crack(stitch_points, cracks[i]);
        println!(" crack stitch_points at {} for ({},{:?})", cursor, cracks[i].0, cracks[i].1);

        let piece: Vec<(f32, f32)> = stitch_points[mark..(cursor+1)as usize].to_vec();
        rval.push(piece);
        mark = if cursor>=0 {cursor as usize} else {0};
        i+=1;
    }

    let piece:Vec<(f32,f32)> = stitch_points[mark..].to_vec();
    rval.push(piece);

    return rval;
}

fn last_tatami_before(left_x: f32, stitch_length: f32, right_x: f32, phase :f32) -> f32 {
    (((right_x - left_x) / stitch_length - (phase +0.1)).floor() + phase)
        * stitch_length + left_x
}

fn i_div_mod(num: i32, denom:i32) -> (i32, i32)
{
    let mut remainder = num%denom;
    let mut whole = num/denom;

    if remainder<0 {
        remainder += denom;
        whole -=1;
    }

    return (whole, remainder);
}


pub struct RGBImage
{
    pub width:i32,
    pub height:i32,
    pub rgbs: Vec<u8>
}

impl RGBImage
{
    pub fn new(w:i32, h:i32, rgbs: Vec<u8> ) ->RGBImage
    {
        return RGBImage{
            width:w,
            height:h,
            rgbs:rgbs
        };
    }

    pub fn match_at(&self, x:i32, y:i32, color:(u8,u8,u8)) ->bool
    {
        let rgb = & self[(x,y)];
        return rgb[0]==color.0
        && rgb[1] == color.1
        && rgb[2] == color.2;
    }
}

impl std::ops::Index<(i32,i32)> for RGBImage
{
    type Output = [u8];
    fn index<'a>(&'a self, xy:(i32,i32)) -> &'a [u8]
    {
        let idx = ((xy.1*self.width + xy.0)*3) as usize;
        return &self.rgbs[idx..idx+3];
    }
}

pub fn stitch_fill(es: &mut EmbroideryStitcher, img:RGBImage, color:(u8,u8,u8), plan: &StitchFillPlan)
{
    let mut stitch_points = Vec::new();

    flood_fill::regionize(img, color);

    stitch_point_list(es, &mut stitch_points);
}

pub mod flood_fill
{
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

        while searches.len()>0 {
            let next = searches.pop().unwrap();
            let (found, mut more) = search_for_more_runs(&next, &img, color, &mut visited);
            for run in found.iter() {
                println!("found more {:?}", run);
                visited.mark_visited(&run);
            }

            searches.append(&mut more);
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
            if (x < min_x) {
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

}

//

pub struct StitchFillPattern
{
    rows : Vec<Vec<f32>>,
    length: f32,
}

impl StitchFillPattern
{
    pub fn new(rows: Vec<Vec<f32>>, length:f32) ->StitchFillPattern
    {
        return StitchFillPattern {
            rows:rows,
            length:length,
        };
    }

    pub fn pattern_for_row(&self, row:i32) -> &Vec<f32>
    {
        let n_rows = self.rows.len() as i32;
        let r2:usize = (row%n_rows) as usize;
        return & self.rows[r2];
    }

    pub fn x_for_pos(&self, row:i32, col:i32) -> f32
    {
        let pattern = self.pattern_for_row(row);
        let p_len:i32 = pattern.len() as i32;
        let (u,j) = i_div_mod(col, p_len);
        return (u as f32)*self.length + pattern[j as usize];
    }

    pub fn next_col_after_x(&self, row: i32, x:f32) -> i32
    {
        let pattern = self.pattern_for_row(row);

        let cycles = (x/self.length).floor();
        let remainder = x - cycles*self.length;

        for i in 0..pattern.len() {
            //println!("next_col_after({},{})  check {} <= pattern[{}]:{}", row, x, remainder, i, pattern[i]);
            if remainder <=pattern[i] {
                //println!("return {}*{} + {}", cycles, pattern.len(), i);
                return (cycles as i32) * pattern.len()as i32 + i as i32 ;
            }
        }
        //println!("return (1+{})*{} ", cycles, pattern.len());
        return ( 1+ cycles as i32) * pattern.len()as i32 ;
    }

    pub fn prev_col_before_x(&self, row:i32, x:f32) -> i32
    {
        let pattern = self.pattern_for_row(row);

        let cycles = (x/self.length).floor();
        let remainder = x - cycles*self.length;

        for i in 0..pattern.len() {
            //println!("prev_col_before_x({},{})  check {} < pattern[{}]", row, x, remainder, i);
            if remainder <pattern[i] {
                return (cycles as i32) * pattern.len()as i32 + i as i32 -1;
            }
        }
        //println!("return {}*{} + {} -1", cycles, pattern.len(), pattern.len());
        return cycles as i32 * pattern.len()as i32 + pattern.len() as i32 -1;
    }

    pub fn tatami(length: f32) -> StitchFillPattern
    {
        return StitchFillPattern::new(vec![ vec![0.], vec![0.5*length]], length);
    }
}

pub struct StitchFillPlan
{
    y0: f32,
    pitch: f32,
    pattern: StitchFillPattern,
    pattern_anchor_x: f32,
}

impl StitchFillPlan
{
    pub fn new(y0:f32, pitch:f32, pattern: StitchFillPattern, pattern_anchor_x:f32) -> StitchFillPlan
    {
        return StitchFillPlan {
            y0:y0,
            pitch:pitch,
            pattern:pattern,
            pattern_anchor_x: pattern_anchor_x,
        };
    }

    pub fn y_for_row(&self, row: i32) -> f32
    {
        return self.y0 + row as f32 * self.pitch;
    }

    pub fn next_col_after_x(&self, row:i32, x:f32) -> i32
    {
        return self.pattern.next_col_after_x(row, x-self.pattern_anchor_x);
    }

    pub fn prev_col_before_x(&self, row:i32, x:f32) -> i32
    {
        return self.pattern.prev_col_before_x(row, x-self.pattern_anchor_x);
    }

    pub fn x_for_pos(&self, row:i32, col:i32) -> f32
    {
        return self.pattern.x_for_pos(row, col) + self.pattern_anchor_x;
    }

    pub fn pattern_cycle_size(&self) ->f32
    {
        return self.pattern.length;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use CrackDirection::*;

    #[test]
    fn test1()
    {
        let sfp = StitchFillPattern::tatami(4.);
        assert_eq!( sfp.next_col_after_x(0, 0.0), 0);
        assert_eq!( sfp.next_col_after_x(0, 0.1), 1);
        assert_eq!( sfp.next_col_after_x(0, 4.), 1);
        assert_eq!( sfp.next_col_after_x(0, 4.1), 2);

        assert_eq!(sfp.prev_col_before_x(0, 0.0), 0);
        assert_eq!(sfp.prev_col_before_x(0, 0.1), 0);
        assert_eq!(sfp.prev_col_before_x(0, 3.9), 0);
        assert_eq!(sfp.prev_col_before_x(0, 4.0), 1);
        assert_eq!(sfp.prev_col_before_x(0, 4.1), 1);

        assert_eq!( sfp.next_col_after_x(1, 0.0), 0);
        assert_eq!( sfp.next_col_after_x(1, 2.0), 0);
        assert_eq!( sfp.next_col_after_x(1, 2.1), 1);
        assert_eq!( sfp.next_col_after_x(1, 4.), 1);
        assert_eq!( sfp.next_col_after_x(1, 6.0), 1);
        assert_eq!( sfp.next_col_after_x(1, 6.1), 2);
    }

    fn forwards_4() -> Vec<(f32,f32)> {
        let y = 7.6;
        let stitch_points = vec![(0., y), (1., y), (2., y), (3., y)];
        stitch_points
    }

    #[test]
    fn test2()
    {
        use CrackDirection::*;
        let stitch_points = forwards_4();

        assert_eq!(index_to_crack(&stitch_points, (2., OrLesser)), 2);
        assert_eq!(index_to_crack(&stitch_points, (2., OrGreater)), 2);
        assert_eq!(index_to_crack(&stitch_points, (0.9, OrLesser)), 0);
        assert_eq!(index_to_crack(&stitch_points, (0.9, OrGreater)), 1);

        let cracks = crack_stitch_points(&stitch_points, &vec![
            //(-4.,Before),
            (0.9, OrGreater),
            (2., OrGreater),
            //(77.,After)
        ]);

        assert_eq!(cracks.len(), 3);

        assert_eq!(cracks[0].as_slice(), &stitch_points[0..2]);
        assert_eq!(cracks[1].as_slice(), &stitch_points[1..3]);
        assert_eq!(cracks[2].as_slice(), &stitch_points[2..4]);
    }

    #[test]
    fn test_crack_backwards()
    {
        use CrackDirection::*;
        let y=7.6;
        let stitch_points = vec![ (3.,y), (2.,y), (1.,y), (0.,y)];
        let plan = StitchFillPlan::new(0., 1., StitchFillPattern::new(vec![], 1.), 0.);
        let cracks = crack_stitch_points(&stitch_points, &vec![
            //(77., OrLesser),
            (2.,OrLesser),
            (0.9,OrGreater),
            //(-4., OrLesser),
        ]);

        assert_eq!(cracks.len(), 3);

        assert_eq!(cracks[0].as_slice(), &stitch_points[0..2]);
        assert_eq!(cracks[1].as_slice(), &stitch_points[1..3]);
        assert_eq!(cracks[2].as_slice(), &stitch_points[2..4]);

    }

    #[test]
    fn test_crack_backwards2()
    {
        let stitch_points = backwards_4();

        assert_eq!(index_to_crack(&stitch_points, (2., OrLesser)), 1);
        assert_eq!(index_to_crack(&stitch_points, (2., OrGreater)), 1);
        assert_eq!(index_to_crack(&stitch_points, (0.9, OrLesser)), 3);
        assert_eq!(index_to_crack(&stitch_points, (0.9, OrGreater)), 2);

        //let plan = StitchFillPlan::new(0., 1., StitchFillPattern::new(vec![], 1.), 0.);
        let cracks = crack_stitch_points(&stitch_points, &vec![
            //(77., OrLesser),
            (2.,OrLesser),
            (0.9,OrLesser),
            //(-4., OrLesser),
        ]);

        assert_eq!(cracks.len(), 3);

        assert_eq!(cracks[0].as_slice(), &stitch_points[0..2]);
        assert_eq!(cracks[1].as_slice(), &stitch_points[1..4]);
        assert_eq!(cracks[2].as_slice(), &stitch_points[3..4]);

    }

    fn backwards_4() -> Vec<(f32,f32)> {
        let y = 7.6;
        let stitch_points = vec![(3., y), (2., y), (1., y), (0., y)];
        stitch_points
    }
}
