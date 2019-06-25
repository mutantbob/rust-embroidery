extern crate image;
extern crate embroidery_stitcher;

use image::png::*;
use std::fs::File;
use std::io::Read;
use image::ImageDecoder;
use embroidery_stitcher::{EmbroideryStitcher,ThreadColor};

fn main() {
    mission4()
}

fn mission2()
{
    let mut es:EmbroideryStitcher = EmbroideryStitcher::new(vec![
        ThreadColor::new(1, 255, 0,0, "red")
    ], String::from("/tmp/rects.csv"));

    es.set_svg("/tmp/rects.svg");

    let pitch = 0.4;

    tatami_rect(& mut es, -45., -5., -45., -5., 4., pitch, false);

    tatami_split_rect(&mut es, 5., 25., 45., -45., -5., 4., pitch, false);

    tatami_jiggy_rect(& mut es, -45., -5., 5., 45., 4., pitch);

    tatami_rect(& mut es, 10., 40., 10., 40., 4., pitch, true);
}

fn mission3()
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
    let mut es:EmbroideryStitcher = EmbroideryStitcher::new(colors, String::from("/tmp/rects.csv"));

    es.set_svg("/tmp/rects.svg");

    let pitch = 0.35;
    let run = 4.;

    tatami_rect(& mut es, -45., -26., -45., -26., run, 0.4, true);
    es.next_color();
    tatami_rect(& mut es, -24., -5., -45., -26., run, 0.35, true);
    es.next_color();
    tatami_rect(& mut es, -45., -26., -24., -5., run, 0.3, true);
    es.next_color();
    tatami_rect(& mut es, -24., -5., -24., -5., run, 0.25, true);
    es.next_color();
    tatami_split_rect(&mut es, 5., 25., 45., -45., -5., run, pitch, true);
    es.next_color();

    tatami_split_rect(& mut es, -45., -25., -5., 5., 45., run, pitch, false);


    for u in 0..2 {
        for v in 0..2 {
            es.next_color();
            let x1 = (5 + u*21) as f32;
            let y1 = (5 + v*21) as f32;
            let pitch = 0.375 - 0.05*((u+2*v) as f32);
            tatami_rect(&mut es, x1, x1+19., y1, y1+19., run, pitch, true);
        }
    }

}

fn mission4()
{
    let mut es:EmbroideryStitcher = EmbroideryStitcher::new(vec![
        ThreadColor::new(1, 255, 0,0, "red"),
    ThreadColor::new(1, 0, 255, 0, "green"),
    ], String::from("/tmp/rects.csv"));

    es.set_svg("/tmp/rects.svg");

    let pitch = 0.3;

    let y1 = -40.;
    let y2 = -10.;

    tatami_split_rect(& mut es, -49., -35., -20., y1, y2, 4., pitch, false);

    tatami_split_rect(&mut es, -10., 5., 20., y1, y2, 4., pitch, true);

    es.next_color();
    es.jump( (-50.,-50.));
    es.jump( (50.,50.) );
}

fn tatami_split_rect(es:&mut EmbroideryStitcher, x1:f32, x2:f32, x3:f32, y1:f32, y2:f32, run:f32, pitch:f32, square_sides:bool)
{
    let mut y=y1;
    let mut first:bool = true;

    let x2a = last_tatami_before(x1, run, x2+0.5*run, 0.50);
    println!("x2a = {}", x2a);
    // going down
    while (y< y2) {
        stitch_horiz_run(es, x1, x2a, x1, y, run, true, square_sides, first);
        first = false;

        y += pitch;

        stitch_horiz_run(es, x2a, x1, x1+0.5*run, y, -run, square_sides, square_sides, false);

        y += pitch;
    }

    // bottom string
    {
        stitch_horiz_run(es, x1, x3, x1, y, run, square_sides, square_sides, false);
        y -= pitch;
    }

    // going up
    let fudge = 0.01;
    let mut x2b = x2a-fudge;
    if !square_sides {
        x2b -= 0.5*run;
    }
    let gap_fn :Box<Fn(f32)->f32>;
    if (square_sides) {
        gap_fn = Box::new(|y:f32| ->f32 {
            let t = (y - y1) / (y2 - y1);

            return pitch * (t*2.-1.);
        });
    } else {
        gap_fn = Box::new(|y:f32| ->f32 { pitch * (y - y1) / (y2 - y1)});
    }
    while (y>y1) {
        let gap = gap_fn(y);
        stitch_horiz_run(es, x3, x2a- fudge + gap, x1+0.5*run+gap, y, -run, true, square_sides, false );

        y -= pitch;

        let gap = gap_fn(y);
        //let mut x = last_tatami_before(x1, run, x2, 0.);
        stitch_horiz_run(es, x2b+gap, x3, x1+gap, y, run, square_sides, square_sides, false);

        y -= pitch;
    }

}

fn tatami_split_rect2(es:&mut EmbroideryStitcher, x1:f32, x2:f32, x3:f32, y1:f32, y2:f32, run:f32, pitch:f32, square_sides:bool)
{
    let mut y=y1;
    let mut first:bool = true;

    let x2a = last_tatami_before(x1, run, x2, 0.5);
    // going down
    while (y< y2) {
        let mut x = x1;
        while (x < x2) {
            if first {
                es.jump( (x,y) );
                first=false;
            } else {
                es.stitch( (x,y) );
            }
            x += run;
        }
        if square_sides {
            es.stitch( (x2a,y) );
        }

        y += pitch;

        let mut x = x2a;
        while (x>x1) {
            es.stitch( (x,y) );
            x -= run;
        }
        if square_sides {
            es.stitch ( (x1,y) );
        }

        y += pitch;
    }

    // bottom string
    {
        let mut x = x1;
        while (x<x3) {
            es.stitch( (x,y) );
            x += run;
        }
        if square_sides {
            es.stitch( (x3,y) );
        }
        y -= pitch;
    }

    // going up
    while (y>y1) {
        let mut x = x3;
        while (x > x2a-0.01) {
            if first {
                es.jump( (x,y) );
                first=false;
            } else {
                es.stitch( (x,y) );
            }
            if (x==x3) {
                x = pitch + last_tatami_before(x1, run, x3-pitch, 0.5);
            } else {
                x -= run;
            }
        }
        if square_sides {
            es.stitch( (x2a, y) );
        }

        y -= pitch;

        let mut x = pitch+last_tatami_before(x1, run, x2, 0.);
        if square_sides {
            es.stitch( (x2a, y));
            x += run;
        }

        while (x<x3) {
            es.stitch( (x,y) );
            x += run;
        }
        if square_sides {
            es.stitch( (x3,y) );
        }

        y -= pitch;
    }

}

fn tatami_jiggy_rect(es:&mut EmbroideryStitcher, x1:f32, x3:f32, y1:f32, y2:f32, run:f32, pitch:f32)
{
    let mut y=y1;
    let mut first:bool = true;

    let jiggy = |row| row%12<6;

    let mut row=0;

    let x2a = last_tatami_before(x1, run, x1*0.4+x3*0.6, 0.5);
    let x2b = last_tatami_before(x1, run, x1*0.6+x3*0.4, 0.5);
    // going down
    while (y< y2) {
        let mut x = x1;

        let mut x2;
        if (jiggy(row)) {
            x2 = x2a;
        } else {
            x2 = x2b;
        }

        while (x < x2) {
            if first {
                es.jump( (x,y) );
                first=false;
            } else {
                es.stitch( (x,y) );
            }
            x += run;
        }

        y += pitch;
        row += 1;

        let mut x = x2;
        while (x>x1) {
            es.stitch( (x,y) );
            x -= run;
        }

        y += pitch;
        row += 1;
    }

    // bottom string
    {
        let mut x = x1;
        while (x<x3) {
            es.stitch( (x,y) );
            x += run;
        }
        y -= pitch;
        row -=1;
    }

    first = true;
    // going up
    while (row >=0) {
        let x2;
        if (jiggy(row)) {
            x2 = x2a;
        } else {
            x2 = x2b;
        }

        let mut x = x3;
        while (x > x2-0.01) {
            if first {
                es.jump( (x,y) );
                first=false;
            } else {
                es.stitch( (x,y) );
            }
            if (x==x3) {
                x = last_tatami_before(x1, run, x3, 0.5);
            } else {
                x -= run;
            }
        }

        y -= pitch;
        row -= 1;

        let mut x = last_tatami_before(x1, run, x2, 0.);
        while (x<x3) {
            es.stitch( (x,y) );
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

fn stitch_horiz_run(es: &mut EmbroideryStitcher, start_x:f32, end_x: f32, anchor_x:f32, y:f32, stride:f32, stitch_first: bool, stitch_last: bool, mut jump: bool)
{
    let cmp :fn(f32,f32)->bool;
    let mut x1;
    if (stride<0.) {
        cmp = |x, before| x < before;
        x1 = quantize_up(start_x, anchor_x, stride, 0.0, 0.1);
    } else {
        cmp = |x, before| x > before;
        x1 = quantize_up(start_x, anchor_x, stride, 0.0, 0.1);
    }
    if cmp(x1, start_x) && stitch_first {
        if jump {
            es.jump( (start_x,y) );
            jump=false;
        } else {
            es.stitch((start_x, y));
        }
    }
    while cmp(end_x, x1) {
        if jump {
            es.jump( (x1, y) );
            jump=false;
        } else {
            es.stitch((x1, y));
        }

        x1 += stride;
    }
    if stitch_last {
        es.stitch( (end_x, y) );
    }
}

fn tatami_rect(es:&mut EmbroideryStitcher, x1:f32, x2:f32, y1:f32, y2:f32, run:f32, pitch:f32, square_sides:bool)
{
    let mut y=y1;
    let mut first:bool = true;

    while (y< y2) {
        stitch_horiz_run(es, x1, x2, x1, y, run,
                         square_sides, square_sides, first);
        first=false;

        y += pitch;

        stitch_horiz_run(es, x2, x1, x1+0.5*run, y, -run,
                         square_sides, square_sides, false);

        y += pitch;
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
