extern crate image;
extern crate embroidery_stitcher;

use image::png::*;
use std::fs::File;
use image::ImageDecoder;
use embroidery_stitcher::{EmbroideryStitcher,ThreadColor};

fn main() {
    mission_rect_holes("/tmp/rects.csv", "/tmp/rects.svg");
}

fn mission2(csv_fname: &str, svg_fname: &str)
{
    let mut es:EmbroideryStitcher = EmbroideryStitcher::new(vec![
        ThreadColor::new(1, 255, 0,0, "red")
    ], String::from(csv_fname));

    es.set_svg(svg_fname);

    let pitch = 0.4;

    let mut stitch_points = Vec::< (f32,f32) >::new();

    tatami_rect(& mut stitch_points, -45., -5., -45., -5., 4., pitch, false);
    stitch_point_list(&mut es, &mut stitch_points);

    tatami_split_rect(&mut stitch_points, 5., 25., 45., -45., -5., 4., pitch, false);
    stitch_point_list(&mut es, &mut stitch_points);

    tatami_jiggy_rect(& mut stitch_points, -45., -5., 5., 45., 4., pitch);
    stitch_point_list(&mut es, &mut stitch_points);

    tatami_rect(& mut stitch_points, 10., 40., 10., 40., 4., pitch, true);
    stitch_point_list(&mut es, &mut stitch_points);
}

fn mission3(csv_fname: &str, svg_fname: &str)
{
    let mut colors = Vec::new();
    {
        let red = ThreadColor::new(1, 255, 0, 0, "red");
        let green = ThreadColor::new(1, 0, 255, 0, "green");
        let blue = ThreadColor::new(1, 0, 0, 255, "bule");
        colors.push(red.clone());
        colors.push(green.clone());
        colors.push(blue.clone());
        colors.push(red.clone());
        colors.push(green.clone());
        colors.push(blue.clone());
        colors.push(red.clone());
        colors.push(green.clone());
        colors.push(blue.clone());
        colors.push(red.clone());
        colors.push(green.clone());
        colors.push(blue.clone());
    }
    let mut es:EmbroideryStitcher = EmbroideryStitcher::new(colors, String::from(csv_fname));

    es.set_svg(svg_fname);

    let mut stitch_points = Vec::< (f32,f32) >::new();

    let pitch = 0.35;
    let run = 4.;

    tatami_rect(& mut stitch_points, -45., -26., -45., -26., run, 0.4, true);
    stitch_point_list(&mut es, &mut stitch_points);
//    es.next_color();
    tatami_rect(& mut stitch_points, -24., -5., -45., -26., run, 0.35, true);
    stitch_point_list(&mut es, &mut stitch_points);
//    es.next_color();
    tatami_rect(& mut stitch_points, -45., -26., -24., -5., run, 0.3, true);
    stitch_point_list(&mut es, &mut stitch_points);
//    es.next_color();
    tatami_rect(& mut stitch_points, -24., -5., -24., -5., run, 0.25, true);
    stitch_point_list(&mut es, &mut stitch_points);
//    es.next_color();
    tatami_split_rect(&mut stitch_points, 5., 25., 45., -45., -5., run, pitch, true);
    stitch_point_list(&mut es, &mut stitch_points);
//    es.next_color();

    tatami_split_rect(& mut stitch_points, -45., -25., -5., 5., 45., run, pitch, false);
    stitch_point_list(&mut es, &mut stitch_points);


    for u in 0..2 {
        for v in 0..2 {
            //es.next_color();
            let x1 = (5 + u*21) as f32;
            let y1 = (5 + v*21) as f32;
            let pitch = 0.375 - 0.05*((u+2*v) as f32);
            tatami_rect(&mut stitch_points, x1, x1+19., y1, y1+19., run, pitch, true);
            stitch_point_list(&mut es, &mut stitch_points);
        }
    }

}

fn mission4(csv_fname: &str, svg_fname: &str)
{
    let mut es:EmbroideryStitcher = EmbroideryStitcher::new(vec![
        ThreadColor::new(1, 255, 0,0, "red"),
    ThreadColor::new(1, 0, 255, 0, "green"),
    ], String::from(csv_fname));

    es.set_svg(svg_fname);

    let mut stitch_points = Vec::< (f32,f32) >::new();

    let pitch = 0.3;

    let y1 = -40.;
    let y2 = -10.;

    tatami_split_rect(& mut stitch_points, -49., -35., -20., y1, y2, 4., pitch, false);
    stitch_point_list(&mut es, &mut stitch_points);
    tatami_split_rect(&mut stitch_points, -10., 5., 20., y1, y2, 4., pitch, true);
    stitch_point_list(&mut es, &mut stitch_points);

    es.next_color();
    es.jump( (-50.,-50.));
    es.jump( (50.,50.) );
}

fn mission_rect_holes(csv_fname: &str, svg_fname: &str)
{
    let mut es: EmbroideryStitcher = EmbroideryStitcher::new(vec![
        ThreadColor::new(1, 255, 0, 0, "red"),
        ThreadColor::new(1, 0, 255, 0, "green"),
    ], String::from(csv_fname));

    es.set_svg(svg_fname);
    es.stroke_width=0.1;

    let mut stitch_points = Vec::<(f32, f32)>::new();

    let pitch = 0.3;

    let run = 4.;

    let x1 = -49.;
    let y1 = -20.;

    let plan;
    //plan = StitchFillPlan::new(y1, pitch, StitchFillPattern::new (vec![ vec![0.,1.], vec![2.,3.]], 4.), x1);
    plan = StitchFillPlan::new(y1, pitch, StitchFillPattern::new (vec![ vec![0.], vec![1.4], vec![2.8]], 4.2), x1);

    three_hole_rect(&mut stitch_points, &plan);

    stitch_point_list(&mut es, &mut stitch_points);

    es.next_color();
    es.jump( (-50.,-50.));
    es.jump( (50.,50.) );
}

fn three_hole_rect(mut stitch_points: &mut Vec<(f32,f32)>, plan: &StitchFillPlan) {
    let y1 = -20.;
    let x1 = -49.;
    let x2 = -20.;
    if true {
        tatami_rect_fancy(&mut stitch_points, x1, x2, 0, 18, &plan, true);
        stitch_points.push( (x2-2., plan.y_for_row(25) ) );
        tatami_rect_fancy(&mut stitch_points, x2, -27., 39, 20, &plan, true);
    }
    stitch_horiz_run2(&mut stitch_points, x2, x1, 19, plan, true, true);
    tatami_rect_fancy(&mut stitch_points, x1, -35., 20, 28, &plan, true);
    let mut row29 = Vec::new();
    stitch_horiz_run2(&mut row29, -35., x1, 29, &plan, true, true);
    let mut split29 = crack_stitch_points(&row29, &vec![ (-40.,CrackDirection::OrGreater) ]);
    stitch_points.append(& mut split29.remove(0));

    detour1(&mut stitch_points, x1, x2, y1, &plan);
    //return;
    tatami_rect_fancy(&mut stitch_points, -40., -35., 40, 30, &plan, true);
    stitch_points.append(&mut split29.remove(0));
    //stitch_horiz_run(&mut stitch_points, x3, x1, x1b, y1 + 29. * pitch, -run, true, true);
    tatami_rect_fancy(&mut stitch_points, x1, -46., 30, 59, &plan, true);
    tatami_rect_fancy(&mut stitch_points, x1, -33., 60, 79, &plan, true);
    tatami_rect_fancy(&mut stitch_points, x1, x2, 80, 99, &plan, true);
}

fn detour1(mut stitch_points: &mut Vec< (f32,f32) >, x1: f32, x2: f32, y1: f32, plan: &StitchFillPlan)
{
    stitch_points.push( (-37., plan.y_for_row(44)) );
    stitch_points.push( (-36., plan.y_for_row(48)) );

    tatami_rect_fancy(&mut stitch_points, -40., -33., 59, 50, plan, true);

    let mut row49 = Vec::new();
    stitch_horiz_run2(&mut row49, -40., x2, 49, &plan, true, true);
    let x3 ;//= quantize_up(-25., x1, plan.pattern_cycle_size(), 0.5, 0.);
    x3 = plan.x_for_pos(49, plan.next_col_after_x(49, -25.));
    let mut split49 = crack_stitch_points(&row49, &vec![(-25.,CrackDirection::OrGreater)]);
    stitch_points.append(&mut split49.remove(0));
    //stitch_horiz_run(&mut stitch_points, -40., x3, x1b, plan.y_for_row(49), plan.pattern_cycle_size(), true, true);

    tatami_rect_fancy(&mut stitch_points, -25., -20., 79, 50, plan, true);

    //return;

    stitch_points.append(&mut split49.remove(0));
    //stitch_horiz_run(&mut stitch_points, x3, x2, x1b, plan.y_for_row(49), plan.pattern_cycle_size(), true, true);

    tatami_rect_fancy(&mut stitch_points, -40., x2, 48, 40, plan, true);
}

fn stitch_point_list(es: &mut EmbroideryStitcher, point_list: &mut Vec<(f32,f32)>)
{
    let mut first : bool = true;
    for p in (&point_list).iter() {
        if first {
            es.jump(*p);
            first=false;
        } else {
            es.stitch(*p);
        }
    }

    point_list.clear();
}

fn tatami_split_rect(stitch_points:&mut Vec< (f32,f32) >, x1:f32, x2:f32, x3:f32, y1:f32, y2:f32, run:f32, pitch:f32, square_sides:bool)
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

fn tatami_split_rect2(stitch_points:&mut Vec< (f32,f32) >, x1:f32, x2:f32, x3:f32, y1:f32, y2:f32, run:f32, pitch:f32, square_sides:bool)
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

fn tatami_jiggy_rect(stitch_points:&mut Vec< (f32,f32) >, x1:f32, x3:f32, y1:f32, y2:f32, run:f32, pitch:f32)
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
fn quantize_up(x: f32, x0: f32, quant:f32, phase:f32, fence:f32) -> f32
{
    let n = ( (x-x0)/quant - phase-fence).ceil();
    return (n+phase)*quant + x0;
}

/**
@param fence the fraction of quant to subtract out
*/
fn quantize_down(x: f32, x0: f32, quant:f32, phase:f32, fence:f32) -> f32
{
    let n = ( (x-x0)/quant - phase-fence).floor();
    return (n+phase)*quant + x0;
}

fn stitch_horiz_run(stitch_points: &mut Vec< (f32,f32)>, start_x:f32, end_x: f32, anchor_x:f32, y:f32, stride:f32, stitch_first: bool, stitch_last: bool)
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

fn stitch_horiz_run2(stitch_points: &mut Vec< (f32,f32)>, start_x:f32, end_x: f32, row:i32, plan: &StitchFillPlan, stitch_first: bool, stitch_last: bool)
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

fn tatami_rect(stitch_points: &mut Vec< (f32,f32)>, x1:f32, x2:f32, y1:f32, y2:f32, run:f32, pitch:f32, square_sides:bool)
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

fn tatami_rect_fancy(stitch_points: &mut Vec< (f32,f32)>, x1:f32, x2:f32, start_row:i32, end_row:i32, plan:&StitchFillPlan, square_sides:bool)
{
    let mut row = start_row;
    let increasing_rows = start_row < end_row;

    while if increasing_rows {row<=end_row} else {row>=end_row} {
        let y = plan.y_for_row(row);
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
    let increasing_x = stitch_points[0].0 < stitch_points[1].0;

    let mut rval = Vec::new();

    let mut mark:usize=0;
    let mut i=0;
    while i<cracks.len() {
        let crack:f32 = cracks[i].0;
        let polarity:CrackDirection = cracks[i].1;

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

fn mission1() {
    let r = File::open("/home/thoth/art/2019/dai-kenja/dai-kenja.png").expect("failed to open png");
    let dec = PNGDecoder::new(r).unwrap();
    let (width, height) = dec.dimensions();
    let rgbas = dec.read_image().unwrap();
    println!("{}x{}", width, height);
    println!("Hello, world! {} vs {}", rgbas.len(), width * height * 3);
    let background = &rgbas[0..4];
    for y in 0..height {
        for x in 0..width {
            let i: usize = 4 * (y * width + x) as usize;
            let pixel = &rgbas[i..i + 4];
            if pixel != background {
                println!("first color {:?} at {},{}", pixel, x, y);
                return;
            }
        }
    }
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
            println!("next_col_after({},{})  check {} <= pattern[{}]:{}", row, x, remainder, i, pattern[i]);
            if remainder <=pattern[i] {
                println!("return {}*{} + {}", cycles, pattern.len(), i);
                return (cycles as i32) * pattern.len()as i32 + i as i32 ;
            }
        }
        println!("return (1+{})*{} ", cycles, pattern.len());
        return ( 1+ cycles as i32) * pattern.len()as i32 ;
    }

    pub fn prev_col_before_x(&self, row:i32, x:f32) -> i32
    {
        let pattern = self.pattern_for_row(row);

        let cycles = (x/self.length).floor();
        let remainder = x - cycles*self.length;

        for i in 0..pattern.len() {
            println!("prev_col_before_x({},{})  check {} < pattern[{}]", row, x, remainder, i);
            if remainder <pattern[i] {
                return (cycles as i32) * pattern.len()as i32 + i as i32 -1;
            }
        }
        println!("return {}*{} + {} -1", cycles, pattern.len(), pattern.len());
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
