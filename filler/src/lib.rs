extern crate embroidery_stitcher;

use std::fs::File;
use std::io::Write;

use embroidery_stitcher::{EmbroideryStitcher};

pub mod flood_fill;
pub mod canyon_navigator;
pub mod svg_diag;

use flood_fill::{L2, ScaleInfo, FloodStitchPlan, StitchTreeNode};
use canyon_navigator::CanyonParams;
use svg_diag::SVGCanyonDiagram;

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

pub fn bean_stitch_point_list(es: &mut EmbroideryStitcher, point_list: &mut Vec<(f32,f32)>) -> Result<(), std::io::Error>
{
    let prelude = vec![2,1];
    let pattern = vec![0,1,0];
    let epilogue = vec![0,-1,-2];

    return stitch_point_list_pattern(es, point_list, &prelude, &pattern, &epilogue);
}

pub fn stitch_point_list_pattern(es: &mut EmbroideryStitcher, point_list: &mut Vec<(f32,f32)>,
                                 prelude: &Vec<usize>, pattern: &Vec<usize>, epilogue: &Vec<i32>) ->Result<(), std::io::Error>
{
    use std::cmp::max;

    let max_o:usize = pattern.iter().fold(0, |a,b| max(a,*b));

    let mut first:bool = true;
    for idx in prelude {
        if first {
            es.jump(point_list[*idx])?;
            first = false;
        } else {
            es.stitch(point_list[*idx])?;
        }
    }
    for idx in 0..(point_list.len()-max_o) {
        for o in pattern {
            if first {
                es.jump(point_list[idx + *o])?;
                first = false;
            } else {
                es.stitch(point_list[idx + *o])?;
            }
        }
    }

    for offset in epilogue {
        let idx = point_list.len()as i32 - 1 + *offset as i32;
        if idx >=0 {
            es.stitch(point_list[idx as usize])?;
        }
    }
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
    let gap_fn :Box<dyn Fn(f32)->f32>;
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
    return stitch_points.len() as i32-1;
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

    return rval;
}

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

pub fn rotator(ncols: i32, nrows: i32, x_scale: f32, y_scale: f32, theta_cw: f32) -> impl Fn(&(f32, f32)) -> (f32, f32)
{
    return move |xy: &(f32, f32)| rotated(*xy, ncols as f32 * x_scale / 2., -nrows as f32 * y_scale / 2., theta_cw);
}

pub fn rotator1(ncols: i32, nrows: i32, theta_cw: f32) -> impl Fn(&(f32, f32)) -> (f32, f32)
{
    return move |xy: &(f32, f32)| rotated(*xy, ncols as f32 / 2., -nrows as f32 / 2., theta_cw);
}

pub fn rotated(xy:(f32,f32), cx:f32, cy:f32, theta_cw:f32) ->(f32,f32)
{
    let x1 = xy.0-cx;
    let y1 = xy.1-cy;

    let ct = theta_cw.cos();
    let st = theta_cw.sin();
    let x2 = x1*ct - y1*st;
    let y2 = x1*st + y1*ct;

    return (x2+cx, y2+cy);
}

//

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
        if idx > self.rgbs.len() {
            println!("rgb index out of bounds {} = {}*{}+{}", idx, xy.1, self.width, xy.0);
        }
        return &self.rgbs[idx..idx+3];
    }
}

pub fn image_to_stitches(stitch_points: &mut Vec<(f32,f32)>, img:RGBImage, color:(u8,u8,u8), plan: &StitchFillPlan, x_scale:f32, baste_maze:bool)
{
    println!("regionize");
    let mut regions = flood_fill::regionize(&img, color);
    println!("{:?}", regions);

    loop {
        let tack = if baste_maze {
            let tack: Vec<(f32, f32)> = flood_fill::baste_maze(&img, (0, 0, 255), (plan.pitch / x_scale * 8.) as usize, 8);
            let tack: Vec<(f32, f32)> = tack.iter().map(|xy| (xy.0 * x_scale, -xy.1 * plan.pitch)).collect();
            Some(tack)
        } else {
            None
        };

        if let Some((region_sequence, orphans)) = flood_fill::sequence_regions(regions, &Some(ScaleInfo { x: x_scale, y: plan.pitch })) {
            println!("region sequence {:?}", region_sequence);

            let (x0, y0) = region_sequence.first_stitch_point(|row| -plan.y_for_row(row as i32), x_scale, true);

            if let Some(tack) = tack {
                let run = bridge_from_baste_maze_to_flood_start(plan, x_scale, &tack, &region_sequence, (x0, y0));
                run.transfer(stitch_points);
            }

            region_sequence.stitch(stitch_points, plan, true, x_scale, None, &mut SVGCanyonDiagram::none());

            if orphans.len()>0 {
                regions = orphans;
            } else {
                break
            }
        } else {
            break
        }
    }
}

// add the tack stitch cycle to stitch_points, ending at the tack point closest to flood_stitch_start
pub fn bridge_from_baste_maze_to_flood_start(plan: &StitchFillPlan, x_scale: f32, tack: &Vec<(f32, f32)>, region_sequence: &FloodStitchPlan, flood_stitch_start:(f32, f32))
    -> StitchTreeNode
{
    if let Some(idx0) = index_of_closest_point(&tack, flood_stitch_start) {
        println!("{:?} closest to {:?}", tack[idx0], flood_stitch_start);
        let count = tack.len();

        let mut stitch_points = Vec::new();
        for i in 0..count {
            stitch_points.push(tack[(i + 1 + idx0) % count]);
        }

        {
            let params: canyon_navigator::CanyonParams = canyon_navigator::CanyonParams {
                scale_x: x_scale,
                scale_y: plan.pitch,
                run_quantum: 1.,// XXX
            };
            println!("calculate regions_from_point_to_plan_start(); starting at {}", region_sequence.tag);
            if let Some(route) = params.regions_from_point_to_plan_start(tack[idx0], &region_sequence) {
                let geom = CanyonParams::concat(&route);
                let mut diag = SVGCanyonDiagram::new("/tmp/canyons.svg");
                diag.draw_canyon(&geom, tack[idx0], |xy| (xy.0 * x_scale, xy.1 * plan.pitch));
                let run = params.calculate_run(tack[idx0], &geom, &mut Narrator::stdout(), &mut diag);
                println!("baste to stitch [{}]", run.count_points());
                run.transfer(&mut stitch_points);
            }

            StitchTreeNode::Plain(stitch_points)
        }
    } else {
        StitchTreeNode::Empty
    }
}

pub fn stitch_fill(es: &mut EmbroideryStitcher, img:RGBImage, color:(u8,u8,u8), plan: &StitchFillPlan, x_scale:f32, baste_maze:bool) -> Result<(), std::io::Error>
{
    let mut stitch_points = Vec::new();

    image_to_stitches(&mut stitch_points,img, color, plan, x_scale, baste_maze);
    println!("stitch_fill, {} points", stitch_points.len());

    return stitch_point_list(es, &mut stitch_points);
}

pub fn index_of_closest_point(points: &Vec<(f32,f32)>, (x0,y0):(f32,f32)) -> Option<usize>
{
    if points.len()<1 {
        return None;
    }

    let mut rval = 0;
    let mut best_dist = {
        let (x1, y1) = points[rval];
        L2(x1-x0, y1-y0)
    } ;

    for i in 1..points.len() {
        let (x1,y1) = points[i];
        let dist = L2(x1 - x0, y1 - y0);
        if dist < best_dist {
            rval =i;
            best_dist = dist;
        }
    }

    return Some(rval);
}


pub fn match_adjacent_4(img:&RGBImage, color:(u8,u8,u8), x:i32, y:i32) ->bool
{
    let l0 = x > 0 && img.match_at(x - 1, y, color);
    let r0 = x + 1 < img.width && img.match_at(x + 1, y, color);
    let cu = y > 0 && img.match_at(x, y - 1, color);
    let cd = y + 1 < img.height && img.match_at(x, y + 1, color);
    return  l0 || r0 || cu || cd;
}

pub fn match_adjacent_8(img:&RGBImage, color:(u8,u8,u8), x:i32, y:i32) ->bool
{
    let l0 = x > 0 && img.match_at(x - 1, y, color);
    let lu = x > 0 && y>0 && img.match_at(x - 1, y-1, color);
    let ld = x > 0 && y+1<img.height && img.match_at(x - 1, y+1, color);
    let r0 = x + 1 < img.width && img.match_at(x + 1, y, color);
    let ru = x + 1 < img.width && y>0 && img.match_at(x + 1, y-1, color);
    let rd = x + 1 < img.width && y+1<img.height && img.match_at(x + 1, y+1, color);
    let cu = y > 0 && img.match_at(x, y - 1, color);
    let cd = y + 1 < img.height && img.match_at(x, y + 1, color);
    return  l0 || lu || ld
        || r0 || ru || rd
        || cu || cd
    ;
}

/**
fill_color: this is the color marking pixels that are the basis for the expansion
mask_color: these are pixels that are candidates for being expanded into
*/
pub fn dilate_image(img:&RGBImage, fill_color:(u8,u8,u8), mask_color:(u8,u8,u8)) -> RGBImage
{
    let mut new_rgbs = vec![0; (img.width*img.height*3) as usize];

    for y in 0..img.height {
        for x in 0..img.width {
            let idx:usize = ( 3*( y*img.width + x) ) as usize;
            if img.match_at(x,y, mask_color)
                && match_adjacent_8(img, fill_color, x,y) {
                new_rgbs[idx] = fill_color.0;
                new_rgbs[idx + 1] = fill_color.1;
                new_rgbs[idx + 2] = fill_color.2;
            } else {
                new_rgbs[idx] = img.rgbs[idx];
                new_rgbs[idx+1] = img.rgbs[idx+1];
                new_rgbs[idx+2] = img.rgbs[idx+2];
            }
        }
    }

    return RGBImage::new(img.width, img.height, new_rgbs);
}

pub fn better_mod(num:i32, denom:usize) ->usize
{
    let mut rval = num % denom as i32;
    while rval<0 {
        rval += denom as i32;
    }
    return rval as usize;
}

//

#[derive(Debug)]
pub struct StitchFillPattern
{
    rows : Vec<Vec<f32>>,
    length: f32,
}

impl StitchFillPattern
{
    pub fn new(rows: Vec<Vec<f32>>, length:f32) ->StitchFillPattern
    {
        if rows.len()<1 {
            panic!("bad stitch fill pattern, no rows");
        }
        return StitchFillPattern {
            rows:rows,
            length:length,
        };
    }

    pub fn pattern_for_row(&self, row:i32) -> &Vec<f32>
    {
        let n_rows = self.rows.len();
        let r2:usize = better_mod(row, n_rows);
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

#[derive(Debug)]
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

#[allow(non_snake_case)]
pub fn save_as_PPM(width: i32, height: i32, rgbs3: & Vec<u8>, file_name: &str)-> Result<(),std::io::Error>
{
    use std::path::Path;
    let mut f = File::create(Path::new(file_name))?;
    f.write_all(format!("P6\n{} {} 255\n", width, height).as_bytes())?;
    f.write_all(rgbs3)?;
    println!("wrote {}", file_name);

    Ok(())
}

//

pub struct Narrator<'c>
{
    file_handle : Result<Box<dyn Write+'c>, std::io::Error>,
}

impl<'c> Narrator<'c>
{
    pub fn new(path:&str) ->Narrator<'static>
    {
        return Narrator {
            file_handle: File::create(path).map(|f|->Box<dyn Write> { Box::new(f)}),
        }
    }

    pub fn stdout() -> Narrator<'static>
    {
        return Narrator {
            file_handle: Ok( Box::new(std::io::stdout()) ),
        }
    }

    pub fn chain<'a:'c, 'b:'c, 'z:'c>(prefix: &'b str, base:&'z mut Narrator<'a>) -> Narrator<'c>
    {
        return Narrator::<'c> {
            file_handle: Ok( Box::new(NarratorWithPrefix::wrapper(prefix, base))),
        }
    }

    pub fn maybe_log(&mut self, msg:&str)
    {
        if let Ok(ref mut fh) = self.file_handle {
            let _ = Narrator::under(fh, msg);
        }
    }

    fn under(fh: &mut dyn Write, msg:&str) -> Result<(), std::io::Error>
    {
        fh.write(msg.as_bytes())?;
        fh.write(b"\n")?;

        Ok(())
    }

    fn write(&mut self, msg:&[u8]) -> Result<usize, std::io::Error>
    {
        if let Ok(ref mut fh) = self.file_handle {
            fh.write(msg)
        } else {
            Ok(0)
        }
    }

    fn flush(&mut self) -> Result<(), std::io::Error>
    {
        if let Ok(ref mut fh) = self.file_handle {
            fh.flush()
        } else {
            Ok(())
        }
    }
}

pub struct NarratorWithPrefix<'a,'b, 'z>
{
    pub base: &'z mut Narrator<'a>,
    pub prefix: &'b str,
    pub need_prefix: bool,
}

impl<'a,'b,'z> NarratorWithPrefix<'a,'b,'z>
{
    fn wrapper(prefix:&'b str, base:&'z mut Narrator<'a>) -> NarratorWithPrefix<'a,'b,'z>
    {
        return NarratorWithPrefix{
        prefix: prefix,
        base:base,
            need_prefix: true,
        };
    }
}

impl<'a,'b,'z> Write for NarratorWithPrefix<'a,'b,'z>
{
    fn write(&mut self, buf: &[u8]) -> Result<usize, std::io::Error>
    {
        let mut cursor: usize = 0;
        while cursor < buf.len() {
            if self.need_prefix {
                self.base.write(self.prefix.as_bytes())?;
                self.need_prefix=false;
            }
            let subset = &buf[cursor..];
            let idx:Option<usize> = subset.iter().position(|&b8| b8==10);
            if let Some(idx) = idx {
                self.base.write( &subset[..idx+1])?;
                cursor += idx+1;
                self.need_prefix=true;
            } else {
                self.base.write(&subset)?;
                break;
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<(), std::io::Error>
    {
        self.base.flush()
    }
}

pub struct ImageToWorld
{
    scale:(f32,f32),
}

impl ImageToWorld
{
    pub fn new(x:f32, y:f32)
    ->ImageToWorld
    {
        ImageToWorld {
            scale:(x,y),
        }
    }

    pub fn x_for(&self, col:i32)
        ->f32
    {
        col as f32 * self.scale.0
    }

    pub fn y_for(&self, row:i32)
        ->f32
    {
        - row as f32 * self.scale.1
    }

    pub fn xform(&self, col_row:(i32,i32))
    -> (f32,f32)
    {
        (self.x_for(col_row.0), self.y_for(col_row.1) )
    }

    pub fn xform_f(&self, col_row:(f32,f32))
    -> (f32,f32)
    {
        (col_row.0*self.scale.0, - col_row.1*self.scale.1 )
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use CrackDirection::*;
    use flood_fill::{FloodStitchRegion, PixelRun, find_horiz_runs, sequence_regions};
    use flood_fill::StitchTreeNode::*;
    use embroidery_stitcher::ThreadColor;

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
        let _plan = fill_plan_a();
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

    fn fill_plan_a() -> StitchFillPlan {
        StitchFillPlan::new(0., 1., StitchFillPattern::tatami(4.), 0.)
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

    #[test]
    fn test_crackings_1()
    {
        let region0_ = rectangular_pixel_run(10, 20, 0, 10);
        let region0 = FloodStitchRegion::new(&region0_);

        {
            let plan: FloodStitchPlan = FloodStitchPlan::new(region0.clone(), true, 0);

            let x = plan.cracks_for_row(0, 0.1, true, &mut Narrator::stdout());
            assert_eq!(0, x.len());
        }

        let region1 = rectangular_pixel_run(15, 30, 10, 20);

        {
            let (plan, orphans) = sequence_regions(vec![region0, FloodStitchRegion::new(&region1)], &None).unwrap();

            let x = plan.cracks_for_row(plan.region.row_count-1, 0.1, true, &mut Narrator::stdout());
            assert_eq!(1, x.len());
        }
    }

    fn assert_monotonous(prefix:&str, seq:Vec<f32>)
    {
        if seq.len()<2 {
            return;
        }
        let mut left = seq[0];
        let right = seq[seq.len()-1];
        if left<right {
            for i in 1..(seq.len() - 1) {
                let mid = seq[i];
                assert!(left <= mid && mid <= right, format!("{} is not monotonous : {:?}", prefix, seq));
                left = mid;
            }
        } else {
            for i in 1..seq.len() - 1 {
                let mid = seq[i];
                assert!(left >= mid && mid >= right, format!("{} is not monotonous : {:?}", prefix, seq));
                left = mid;
            }
        }
    }

    #[test]
    fn test_canyon_1()
    {
        let region4 = FloodStitchRegion::new( &
            (20..25)
                .map(|row| PixelRun{
                    row,
                    min_x: 20,
                    max_x: 25
                }).collect()
        );
        let stitch_plan = fill_plan_a();
        let flood_plan = FloodStitchPlan::new(region4, true, 4);
        let start_xy = (22.0, -19.0);
        let node = flood_plan.stitch_(Some(start_xy), &stitch_plan, false, 1.0, None, &mut SVGCanyonDiagram::new("/tmp/test_canyon_1.txt"));

        println!("{:#?}", node);

        if let SubRegion(_, tree) = node {
            if let ( Canyon(stitches1), Plain(stitches2) ) = (&tree.nodes[0], &tree.nodes[1]) {
                let seq = concat1v1(start_xy, stitches1, stitches2[0]);

                //println!("canyon xs = {:?}", seq);
                assert_monotonous("canyon stitches", seq.iter().map(|xy| xy.0).collect());
            }
        } else {
            panic!("wat")
        }
    }

    fn concat1v1(first: (f32, f32), middle: &Vec<(f32, f32)>, last: (f32, f32)) -> Vec<(f32, f32)> {
        let mut seq: Vec<(f32, f32)> = vec![first];
        //std::iter::once( start_xy).chain(stitches1).chain(std::iter::once(stitches2[0]))
        //.map(|&xy|xy)
        //.collect();
        seq.extend(middle);
        seq.push(last);
        seq
    }

    #[test]
    fn test_canyon_2()
    {
        let region4 = FloodStitchRegion::new( &
            (20..25)
                .map(|row| PixelRun{
                    row,
                    min_x: 20,
                    max_x: 25
                }).collect()
        );
        let stitch_plan = fill_plan_a();
        let flood_plan = FloodStitchPlan::new(region4, true, 4);
        let start_xy = (22.0, -25.0);
        let node = flood_plan.stitch_(Some(start_xy), &stitch_plan, true, 1.0, None, &mut SVGCanyonDiagram::new("/tmp/test_canyon_2.txt"));

        println!("{:#?}", node);

        if let SubRegion(_, tree) = node {
            if let ( Canyon(stitches1), Plain(stitches2) ) = (&tree.nodes[0], &tree.nodes[1]) {
                let seq:Vec<(f32,f32)> = concat1v1(start_xy, stitches1, stitches2[0]);

                //println!("canyon xs = {:?}", seq);
                assert_monotonous("canyon stitches", seq.iter().map(|xy| xy.0).collect());
            }
        } else {
            panic!("wat")
        }
    }

    fn dump_stitches(node : StitchTreeNode)
        ->Result<(), std::io::Error>
    {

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
    fn test_canyon_3()
    {
        let region1 = FloodStitchRegion::new(&
            (30..70)
                .map(|row| {
                    let dy = 50-row;
                    let x = ((22*22-dy*dy) as f32).sqrt();
                    PixelRun {
                        row,
                        min_x: x as i32,
                        max_x: 25,
                    }
                }).collect()
        );

        let stitch_plan = fill_plan_a();

        let flood_plan = FloodStitchPlan::new(region1, true, 4);
        let start_xy = (15.0, -29.0);
        let node = flood_plan.stitch_(Some(start_xy), &stitch_plan, false, 1.0, None, &mut SVGCanyonDiagram::new("/tmp/test_canyon_2.txt"));

        if true {
            dump_stitches(node);
            return;
        }

        println!("{:#?}", node);

        if let SubRegion(_, tree) = node {
            if let ( Canyon(stitches1), Plain(stitches2) ) = (&tree.nodes[0], &tree.nodes[1]) {
                let seq:Vec<(f32,f32)> = concat1v1(start_xy, stitches1, stitches2[0]);

                //println!("canyon xs = {:?}", seq);
                assert_monotonous("canyon stitches", seq.iter().map(|xy| xy.0).collect());
            }
        } else {
            panic!("wat")
        }
    }

    fn parse_test_image( bacon:&str, color:&(u8,u8,u8))
        ->RGBImage
    {
        let mut rows:Vec<Vec<bool>> = Vec::new();
        {
            let mut row = 0;
            let mut col = 0;
            let mut curr_row = Vec::new();
            for ch in bacon.chars() {
                if ch == '\n' {
                    rows.push(curr_row);
                    curr_row = Vec::new();
                    col = 0;
                    row += 1;
                } else {
                    curr_row.push(ch == '#');
                    col += 1;
                }
            }
            if curr_row.len()>0 {
                rows.push(curr_row);
            }
        }

        let height = rows.len();
        let width = rows.iter().map(|row| row.len()).max().expect("why did you have zero rows?");

        let mut rgbs = Vec::new();
        for row in 0..height {
            let bit_row = &rows[row];
            for col in 0..width {
                let idx = (row *width + col)*3;
                if col < bit_row.len() && bit_row[col] {
                    rgbs.push(color.0);
                    rgbs.push(color.1);
                    rgbs.push(color.2);
                    rgbs[idx + 1] = color.1;
                    rgbs[idx + 2] = color.2;
                } else {
                    rgbs.push(0);
                    rgbs.push(0);
                    rgbs.push(0);
                }
            }
        }

        RGBImage::new(width as i32, height as i32, rgbs)
    }

    /// can probably get rid of this since I completely reworked flood fill
    #[test]
    fn test_fill_1()
    {
        let fill_color = (0,0,255);
        let img = parse_test_image(include_str!("test_fill_1.txt"), &fill_color);

        let runs = find_horiz_runs(&img, fill_color);

        println!("{:?}", runs);
    }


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

    #[test]
    pub fn test_single_line_surrounded_cracks()
    {
        let y0 = 0;
        let y1 = 5;
        let y2 = y1+1;
        let y3 = 10;
        let regions = vec![
            FloodStitchRegion::new(&rectangular_pixel_run(0,7, y0,y1)),
            FloodStitchRegion::new(&rectangular_pixel_run(10,17, y0,y1)),
            FloodStitchRegion::new(&rectangular_pixel_run(0,40, y1,y2)),
            FloodStitchRegion::new(&rectangular_pixel_run(5,10, y2,y3)),
        ];


        let (region_sequence, orphans) = flood_fill::sequence_regions(regions, &None).unwrap();

        println!("{:#?}", &region_sequence);

        let pitch = 1.;

        let plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.), 0.);


        let tree = region_sequence.stitch_(None, &plan, true, pitch, None, &mut SVGCanyonDiagram::none());
        println!("{:#?}", tree);

        dump_stitches(tree);
    }

    #[test]
    pub fn test_single_line_surrounded_cracks2()
    {
        let y0 = 0;
        let y1 = 5;
        let y2 = y1+1;
        let y3 = 10;
        let regions = vec![
            // FloodStitchRegion::new(&rectangular_pixel_run(0,7, y0,y1)),
            FloodStitchRegion::new(&rectangular_pixel_run(10,17, y0,y1)),
            FloodStitchRegion::new(&rectangular_pixel_run(20,47, y0,y1)),
            FloodStitchRegion::new(&rectangular_pixel_run(0,40, y1,y2)),
            FloodStitchRegion::new(&rectangular_pixel_run(0,60, y2,y3)),
        ];


        let (region_sequence, orphans) = flood_fill::sequence_regions(regions, &None).unwrap();

        println!("{:?}", &region_sequence);

        let pitch = 1.;

        let plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.), 0.);


        let tree = region_sequence.stitch_(None, &plan, true, pitch, None, &mut SVGCanyonDiagram::none());

        println!("{:#?}", &tree);

        {
            let x1 = tree.as_subregion().and_then(|(tag, tree0)| {
                tree0.nodes[3].as_subregion()
            });
            let (tag, subnodes) = x1.unwrap();

            assert_eq!(tag, 2);

            for subnode in &subnodes.nodes {
                match subnode  {
                    SubRegion(tag2, _) => {println!("subregion({}, _)", tag2)},
                    Empty => {}
                    Plain(stitches) => {println!("plain ({:?})", stitches)}
                    Canyon(_) => { println!("canyon") }
                }
            }

            let region_stitches: Vec<(usize, Option<(f32, f32)>)> = flood_fill::debug_harvest_subregion_first_stitches(subnodes);
            println!(" first stitches of regions = {:?}", region_stitches);
        }

        dump_stitches(tree);
    }
}
