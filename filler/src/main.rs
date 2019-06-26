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

    let y1 = -20.;
    let run = 4.;
    let x1 = -49.;
    let x2 = -20.;

    if (true) {
        tatami_rect_fancy(&mut stitch_points, x1, x2, y1, y1 + pitch * 18.5, run, pitch, true, false, x1);

        tatami_rect_fancy(&mut stitch_points, -27., x2, y1 + 39. * pitch, y1 + pitch * 19.5, run, -pitch, true, true, x1);
    }
    let x1b = x1 + 0.5 * run;
    stitch_horiz_run(&mut stitch_points, x2, x1, x1b, y1 + pitch * 19., -run, true, true);

    tatami_rect_fancy(&mut stitch_points, x1, -35., y1 + 20. * pitch, y1 + 28.5 * pitch, run, pitch, true, false, x1);

    let x3 = quantize_up(-40., x1, run, 0.5, 0.);
    stitch_horiz_run(&mut stitch_points, -35., x3, x1b, y1 + 29.*pitch, -run, true, true);

    if (false) {
        stitch_points.push((-37., y1 + 44. * pitch));
        stitch_points.push((-22., y1 + 46. * pitch));

        tatami_rect_fancy(&mut stitch_points, -25., -20., y1 + 79. * pitch, y1 + 49.5 * pitch, run, -pitch, true, true, x1);

        let x3 = quantize_down(-33., x1, run, 0.5, 0.);
        stitch_horiz_run(&mut stitch_points, x2, x3, x1b, y1 + 49. * pitch, -run, true, true);
        tatami_rect_fancy(&mut stitch_points, -40., -33., y1 + 59. * pitch, y1 + 49.5 * pitch, run, -pitch, true, true, x1);
        stitch_horiz_run(&mut stitch_points, x3, -40., x1b, y1 + 49. * pitch, -run, true, true);

        tatami_rect_fancy(&mut stitch_points, -40., x2, y1 + 48. * pitch, y1 + 39.5 * pitch, run, -pitch, true, false, x1);
    } else {
        detour1(&mut stitch_points, x1, x2, x1b, y1, run, pitch);

    }
    tatami_rect_fancy(&mut stitch_points, -40., -35., y1 + 40.*pitch, y1+29.5*pitch, run, -pitch, true, true, x1b);
    stitch_horiz_run(&mut stitch_points, x3, x1, x1b, y1+29.*pitch, -run, true, true);

    tatami_rect_fancy(&mut stitch_points, x1, -46., y1 + 30.*pitch, y1+59.5*pitch, run, pitch, true, false, x1);
    tatami_rect_fancy(&mut stitch_points, x1, -33., y1+60.*pitch, y1+79.5*pitch, run, pitch, true, false, x1);
    tatami_rect_fancy(&mut stitch_points, x1, x2, y1+80.*pitch, y1+99.5*pitch, run, pitch, true, false, x1);

    stitch_point_list(&mut es, &mut stitch_points);

    es.next_color();
    es.jump( (-50.,-50.));
    es.jump( (50.,50.) );
}

fn detour1(mut stitch_points: &mut Vec< (f32,f32) >, x1: f32, x2: f32, x1b: f32, y1: f32, run: f32, pitch: f32)
{
    stitch_points.push((-37., y1 + 44. * pitch));
    stitch_points.push((-36., y1 + 48. * pitch));

    tatami_rect_fancy(&mut stitch_points, -40., -33., y1 + 59. * pitch, y1 + 49.5 * pitch, run, -pitch, true, false, x1b);

    let x3 = quantize_up(-25., x1, run, 0.5, 0.);
    stitch_horiz_run(&mut stitch_points, -40., x3, x1b, y1 + 49. * pitch, run, true, true);

    tatami_rect_fancy(&mut stitch_points, -25., -20., y1 + 79. * pitch, y1 + 49.5 * pitch, run, -pitch, true, false, x1b);

    stitch_horiz_run(&mut stitch_points, x3, x2, x1b, y1 + 49. * pitch, run, true, true);

    tatami_rect_fancy(&mut stitch_points, -40., x2, y1 + 48. * pitch, y1 + 39.5 * pitch, run, -pitch, true, true, x1b);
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

            return pitch * (t*2.-1.);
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

fn tatami_rect_fancy(stitch_points: &mut Vec< (f32,f32)>, x1:f32, x2:f32, y1:f32, y2:f32, run:f32, pitch:f32, square_sides:bool, zag_zig: bool, anchor_x0: f32)
{
    let mut y=y1;
    let mut row = 0;

    while if pitch>0. {y<y2} else {y>y2} {
        let anchor_x = anchor_x0 + if (row%2!=0)!=zag_zig { 0.5*run } else {0.};
        if (row%2 ==0) != zag_zig {
            stitch_horiz_run(stitch_points, x1, x2, anchor_x, y, run,
                             square_sides, square_sides);
        } else {
            stitch_horiz_run(stitch_points, x2, x1, anchor_x, y, -run,
                             square_sides, square_sides);
        }
        row += 1;
        y = y1 + row as f32*pitch;
    }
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
