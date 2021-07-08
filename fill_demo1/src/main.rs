extern crate embroidery_stitcher;
extern crate filler;
extern crate image;

use embroidery_stitcher::{EmbroideryStitcher, StitchSink, ThreadColor};
use filler::canyon_navigator::{CanyonGeometry, CanyonGeometryPlus, CanyonParams};
use filler::cracked_row::{crack_stitch_points, CrackDirection};
use filler::flood_fill::FloodStitchRegion;
use filler::optimize::{optimize_stitches, AdjacentRegion, FloodStitchPlan2};
use filler::pixel_run::PixelRun;
use filler::svg_diag::SVGCanyonDiagram;
use filler::*;
use image::png::*;
use image::ImageDecoder;
use std::fs::File;
use std::io::Error;
use tatami::{tatami_jiggy_rect, tatami_rect, tatami_rect_fancy, tatami_split_rect};

mod tatami;

macro_rules! go {
    ($fname:ident ( $csv:expr, $svg:expr) ) => {
        if let Err(e) = $fname($csv, $svg) {
            println!("malfunction during {}\n{:?}", stringify!($fname), e);
        }
    };
}

fn main() -> Result<(), Error> {
    if let Err(e) = mission_rect_holes("/tmp/rects.csv", "/tmp/rects.svg") {
        println!("malfunction during mission_rect_holes\n{:?}", e);
    }

    if let Err(e) = mission_backfill_test_1("/tmp/backfill1.csv", "/tmp/backfill1.svg") {
        println!("malfunction during mission_backfill_test_1\n{:?}", e);
    }

    if let Err(e) = mission_backfill_test_2("/tmp/backfill2.csv", "/tmp/backfill2.svg") {
        println!("malfunction during mission_backfill_test_2\n{:?}", e);
    }

    if let Err(e) = mission_backfill_test_3("/tmp/backfill3.csv", "/tmp/backfill3.svg") {
        println!("malfunction during mission_backfill_test_3\n{:?}", e);
    }

    if false {
        mission1();

        mission2("/tmp/mission2.csv", "/tmp/mission2.svg")?;

        mission3("/tmp/mission3.csv", "/tmp/mission3.svg")?;

        mission4("/tmp/mission4.csv", "/tmp/mission4.svg")?;
    }

    if let Err(e) = mission_backfill_test_3b("/tmp/backfill3b.csv", "/tmp/backfill3b.svg") {
        println!("malfunction during mission_backfill_test_3\n{:?}", e);
    }

    go!(mission_canyon_test_1(
        "/tmp/canyon1.csv",
        "/tmp/canyon1.svg"
    ));

    Ok(())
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

fn mission2(csv_fname: &str, svg_fname: &str) -> Result<(), Error> {
    let mut es: EmbroideryStitcher =
        EmbroideryStitcher::new(vec![ThreadColor::new(1, 255, 0, 0, "red")], csv_fname)?;

    es.set_svg(svg_fname)?;

    let pitch = 0.4;

    let mut stitch_points = Vec::<(f32, f32)>::new();

    tatami_rect(&mut stitch_points, -45., -5., -45., -5., 4., pitch, false);
    stitch_point_list(&mut es, &mut stitch_points)?;

    tatami_split_rect(
        &mut stitch_points,
        5.,
        25.,
        45.,
        -45.,
        -5.,
        4.,
        pitch,
        false,
    );
    stitch_point_list(&mut es, &mut stitch_points)?;

    tatami_jiggy_rect(&mut stitch_points, -45., -5., 5., 45., 4., pitch);
    stitch_point_list(&mut es, &mut stitch_points)?;

    tatami_rect(&mut stitch_points, 10., 40., 10., 40., 4., pitch, true);
    stitch_point_list(&mut es, &mut stitch_points)?;

    Ok(())
}

fn mission3(csv_fname: &str, svg_fname: &str) -> Result<(), Error> {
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
        colors.push(red);
        colors.push(green);
        colors.push(blue);
    }
    let mut es: EmbroideryStitcher = EmbroideryStitcher::new(colors, csv_fname)?;

    es.set_svg(svg_fname)?;

    let mut stitch_points = Vec::<(f32, f32)>::new();

    let pitch = 0.35;
    let run = 4.;

    tatami_rect(&mut stitch_points, -45., -26., -45., -26., run, 0.4, true);
    stitch_point_list(&mut es, &mut stitch_points)?;
    //    es.next_color();
    tatami_rect(&mut stitch_points, -24., -5., -45., -26., run, 0.35, true);
    stitch_point_list(&mut es, &mut stitch_points)?;
    //    es.next_color();
    tatami_rect(&mut stitch_points, -45., -26., -24., -5., run, 0.3, true);
    stitch_point_list(&mut es, &mut stitch_points)?;
    //    es.next_color();
    tatami_rect(&mut stitch_points, -24., -5., -24., -5., run, 0.25, true);
    stitch_point_list(&mut es, &mut stitch_points)?;
    //    es.next_color();
    tatami_split_rect(
        &mut stitch_points,
        5.,
        25.,
        45.,
        -45.,
        -5.,
        run,
        pitch,
        true,
    );
    stitch_point_list(&mut es, &mut stitch_points)?;
    //    es.next_color();

    tatami_split_rect(
        &mut stitch_points,
        -45.,
        -25.,
        -5.,
        5.,
        45.,
        run,
        pitch,
        false,
    );
    stitch_point_list(&mut es, &mut stitch_points)?;

    for u in 0..2 {
        for v in 0..2 {
            //es.next_color();
            let x1 = (5 + u * 21) as f32;
            let y1 = (5 + v * 21) as f32;
            let pitch = 0.375 - 0.05 * ((u + 2 * v) as f32);
            tatami_rect(
                &mut stitch_points,
                x1,
                x1 + 19.,
                y1,
                y1 + 19.,
                run,
                pitch,
                true,
            );
            stitch_point_list(&mut es, &mut stitch_points)?;
        }
    }

    Ok(())
}

fn mission4(csv_fname: &str, svg_fname: &str) -> Result<(), Error> {
    let mut es: EmbroideryStitcher = EmbroideryStitcher::new(
        vec![
            ThreadColor::new(1, 255, 0, 0, "red"),
            ThreadColor::new(1, 0, 255, 0, "green"),
        ],
        csv_fname,
    )?;

    es.set_svg(svg_fname)?;

    let mut stitch_points = Vec::<(f32, f32)>::new();

    let pitch = 0.3;

    let y1 = -40.;
    let y2 = -10.;

    tatami_split_rect(
        &mut stitch_points,
        -49.,
        -35.,
        -20.,
        y1,
        y2,
        4.,
        pitch,
        false,
    );
    stitch_point_list(&mut es, &mut stitch_points)?;
    tatami_split_rect(&mut stitch_points, -10., 5., 20., y1, y2, 4., pitch, true);
    stitch_point_list(&mut es, &mut stitch_points)?;

    es.next_color()?;
    es.jump((-50., -50.))?;
    es.jump((50., 50.))?;

    Ok(())
}

/// Commpute the stitch pattern for a rectangle with multiple holes
fn mission_rect_holes(csv_fname: &str, svg_fname: &str) -> Result<(), Error> {
    let mut es: EmbroideryStitcher = EmbroideryStitcher::new(
        vec![
            ThreadColor::new(1, 255, 0, 0, "red"),
            ThreadColor::new(1, 0, 255, 0, "green"),
        ],
        csv_fname,
    )?;

    es.set_svg(svg_fname)?;
    es.stroke_width = 0.1;

    let mut stitch_points = Vec::<(f32, f32)>::new();

    let pitch = 0.3;

    let x1 = -49.;
    let y1 = -20.;

    let plan;
    //plan = StitchFillPlan::new(y1, pitch, StitchFillPattern::new (vec![ vec![0.,1.], vec![2.,3.]], 4.), x1);
    plan = StitchFillPlan::new(y1, pitch, pattern_1(), x1);

    three_hole_rect(&mut stitch_points, &plan);

    stitch_point_list(&mut es, &mut stitch_points)?;

    es.next_color()?;
    es.jump((-50., -50.))?;
    es.jump((50., 50.))?;

    Ok(())
}

fn pattern_1() -> StitchFillPattern {
    StitchFillPattern::new(vec![vec![0.], vec![1.4], vec![2.8]], 4.2)
}

fn three_hole_rect(mut stitch_points: &mut Vec<(f32, f32)>, plan: &StitchFillPlan) {
    let x1 = -49.;
    let x2 = -20.;
    if true {
        tatami_rect_fancy(&mut stitch_points, x1, x2, 0, 18, &plan, true);
        stitch_points.push((x2 - 2., plan.y_for_row(25)));
        tatami_rect_fancy(&mut stitch_points, x2, -27., 39, 20, &plan, true);
    }
    stitch_horiz_run2(&mut stitch_points, x2, x1, 19, plan, true, true);
    tatami_rect_fancy(&mut stitch_points, x1, -35., 20, 28, &plan, true);
    let mut row29 = Vec::new();
    stitch_horiz_run2(&mut row29, -35., x1, 29, &plan, true, true);
    let mut split29 = crack_stitch_points(&row29, &[(-40., CrackDirection::OrGreater)]);
    stitch_points.append(&mut split29.remove(0));

    detour1(&mut stitch_points, x2, &plan);
    //return;
    tatami_rect_fancy(&mut stitch_points, -40., -35., 40, 30, &plan, true);
    stitch_points.append(&mut split29.remove(0));
    //stitch_horiz_run(&mut stitch_points, x3, x1, x1b, y1 + 29. * pitch, -run, true, true);
    tatami_rect_fancy(&mut stitch_points, x1, -46., 30, 59, &plan, true);
    tatami_rect_fancy(&mut stitch_points, x1, -33., 60, 79, &plan, true);
    tatami_rect_fancy(&mut stitch_points, x1, x2, 80, 99, &plan, true);
}

fn detour1(mut stitch_points: &mut Vec<(f32, f32)>, x2: f32, plan: &StitchFillPlan) {
    stitch_points.push((-37., plan.y_for_row(44)));
    stitch_points.push((-36., plan.y_for_row(48)));

    tatami_rect_fancy(&mut stitch_points, -40., -33., 59, 50, plan, true);

    let mut row49 = Vec::new();
    stitch_horiz_run2(&mut row49, -40., x2, 49, &plan, true, true);

    let mut split49 = crack_stitch_points(&row49, &[(-25., CrackDirection::OrGreater)]);
    stitch_points.append(&mut split49.remove(0));

    tatami_rect_fancy(&mut stitch_points, -25., -20., 79, 50, plan, true);

    stitch_points.append(&mut split49.remove(0));

    tatami_rect_fancy(&mut stitch_points, -40., x2, 48, 40, plan, true);
}

fn mission_backfill_test_1(csv_fname: &str, svg_fname: &str) -> Result<(), Error> {
    let mut es: EmbroideryStitcher = EmbroideryStitcher::new(
        vec![
            ThreadColor::new(1, 255, 0, 0, "red"),
            ThreadColor::new(1, 0, 255, 0, "green"),
        ],
        csv_fname,
    )?;

    es.set_svg(svg_fname)?;
    es.stroke_width = 0.1;

    let pitch = 1.0;

    let regions = backfill_regions_1();

    let (idea, _orphans) = flood_fill::sequence_regions(regions, &None, &mut None).unwrap();

    let region_sequence = idea.into_plan(true, true);

    let plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.), 0.);

    let tree = region_sequence.stitch_(
        &plan,
        pitch,
        CanyonGeometryPlus::None,
        &mut SVGCanyonDiagram::none(),
    );
    println!("stitch tree {:#?}", tree);

    let mut stitch_points = Vec::<(f32, f32)>::new();
    tree.transfer(&mut stitch_points);
    stitch_point_list(&mut es, &mut stitch_points)?;

    es.next_color()?;

    Ok(())
}

fn backfill_regions_1() -> Vec<FloodStitchRegion> {
    let tmp: Vec<PixelRun> = (15..18)
        .map(|y| PixelRun {
            row: y,
            min_x: 10,
            max_x: 30,
        })
        .chain((18..20).map(|y| PixelRun {
            row: y,
            min_x: 10,
            max_x: 18,
        }))
        .collect();
    vec![
        FloodStitchRegion::new(&rectangular_pixel_run(-5, 5, 10, 20)),
        FloodStitchRegion::new(&rectangular_pixel_run(-20, -10, 15, 20)),
        FloodStitchRegion::new(
            //rectangular_pixel_run(10,20, 15,20)
            &tmp,
        ),
        FloodStitchRegion::new(&rectangular_pixel_run(-30, 30, 20, 30)),
        FloodStitchRegion::new(&rectangular_pixel_run(-15, -5, 30, 35)),
    ]
}

fn mission_backfill_test_2(csv_fname: &str, svg_fname: &str) -> Result<(), Error> {
    let mut es: EmbroideryStitcher = EmbroideryStitcher::new(
        vec![
            ThreadColor::new(1, 255, 0, 0, "red"),
            ThreadColor::new(1, 0, 255, 0, "green"),
        ],
        csv_fname,
    )?;

    es.set_svg(svg_fname)?;
    es.stroke_width = 0.1;

    let pitch = 1.0;

    let regions = backfill_regions_2();

    let (idea, _orphans) = flood_fill::sequence_regions(regions, &None, &mut None).unwrap();
    let region_sequence = idea.into_plan(true, true);

    let plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.), 0.);

    let tree = region_sequence.stitch_(
        &plan,
        pitch,
        CanyonGeometryPlus::None,
        &mut SVGCanyonDiagram::none(),
    );
    println!("stitch tree {:#?}", tree);

    let mut stitch_points = Vec::<(f32, f32)>::new();
    tree.transfer(&mut stitch_points);
    stitch_point_list(&mut es, &mut stitch_points)?;

    es.next_color()?;

    Ok(())
}

fn backfill_regions_2() -> Vec<FloodStitchRegion> {
    let region3: Vec<PixelRun> = (-40..20)
        .map(|y| PixelRun {
            row: y,
            min_x: 10,
            max_x: 100
                - ({
                    let dy = y - 30;
                    (75 * 75 - dy * dy) as f32
                })
                .sqrt() as i32,
        })
        .collect();
    vec![
        FloodStitchRegion::new(&rectangular_pixel_run(-5, 5, -50, 20)),
        FloodStitchRegion::new(&rectangular_pixel_run(-20, -10, 15, 20)),
        FloodStitchRegion::new(
            &
            //rectangular_pixel_run(10,20, 15,20)
            &region3,
        ),
        FloodStitchRegion::new(&rectangular_pixel_run(-30, 30, 20, 30)),
        FloodStitchRegion::new(&rectangular_pixel_run(-15, -5, 30, 35)),
    ]
}

fn mission_backfill_test_3(csv_fname: &str, svg_fname: &str) -> Result<(), Error> {
    let mut es: EmbroideryStitcher = EmbroideryStitcher::new(
        vec![
            ThreadColor::new(1, 255, 0, 0, "red"),
            ThreadColor::new(1, 0, 255, 0, "green"),
        ],
        csv_fname,
    )?;

    es.set_svg(svg_fname)?;
    es.stroke_width = 0.1;

    let pitch = 1.0;

    let regions = backfill_regions_3();

    let (idea, _orphans) = flood_fill::sequence_regions(regions, &None, &mut None).unwrap();
    let region_sequence = idea.into_plan(true, true);

    let plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.), 0.);

    let tree = region_sequence.stitch_(
        &plan,
        pitch,
        CanyonGeometryPlus::None,
        &mut SVGCanyonDiagram::none(),
    );
    println!("stitch tree {:#?}", tree);

    let mut stitch_points = Vec::<(f32, f32)>::new();
    tree.transfer(&mut stitch_points);
    stitch_point_list(&mut es, &mut stitch_points)?;

    es.next_color()?;

    Ok(())
}

fn backfill_regions_3() -> Vec<FloodStitchRegion> {
    vec![
        FloodStitchRegion::new(&rectangular_pixel_run(0, 40, 0, 10)),
        //FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 30)),
        FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 15)),
        FloodStitchRegion::new(&rectangular_pixel_run(0, 25, 15, 20)),
        FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 20, 30)),
        FloodStitchRegion::new(&rectangular_pixel_run(20, 25, 20, 25)),
        FloodStitchRegion::new(&rectangular_pixel_run(30, 40, 10, 30)),
        FloodStitchRegion::new(&rectangular_pixel_run(0, 40, 30, 40)),
    ]
}

fn mission_backfill_test_3b(csv_fname: &str, svg_fname: &str) -> Result<(), Error> {
    let mut es: EmbroideryStitcher = EmbroideryStitcher::new(
        vec![
            ThreadColor::new(1, 255, 0, 0, "red"),
            ThreadColor::new(1, 0, 255, 0, "green"),
        ],
        csv_fname,
    )?;

    es.set_svg(svg_fname)?;
    es.stroke_width = 0.1;

    let regions = backfill_regions_3();

    let x = optimize_stitches(regions).pop().unwrap();

    println!("backfill 3 b stitch plan {:#?}", x);

    let pitch = 0.27;
    let plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.), 0.);

    let param = CanyonParams {
        scale_x: pitch,
        scale_y: plan.pitch,
        run_quantum: 4.0,
    };
    let node = x.stitch(CanyonGeometryPlus::None, &plan, &param);

    let mut stitch_points = node.into_point_list();

    stitch_point_list(&mut es, &mut stitch_points)?;

    Ok(())
}

pub fn cramped_region_1() -> FloodStitchRegion {
    FloodStitchRegion {
        min_row: 10,
        row_count: 15,
        x_spans: vec![
            (0, 10),
            (0, 10),
            (0, 10),
            (0, 10),
            (0, 10),
            (0, 25),
            (0, 25),
            (0, 25),
            (0, 25),
            (0, 25),
            (20, 25),
            (20, 25),
            (20, 25),
            (20, 25),
            (20, 25),
        ],
    }
}

fn mission_canyon_test_1(csv_fname: &str, svg_fname: &str) -> Result<(), Error> {
    let mut es: EmbroideryStitcher = EmbroideryStitcher::new(
        vec![
            ThreadColor::new(1, 255, 0, 0, "red"),
            ThreadColor::new(1, 0, 255, 0, "green"),
        ],
        csv_fname,
    )?;

    es.set_svg(svg_fname)?;
    es.stroke_width = 0.1;

    let r1 = cramped_region_1();
    let pitch = 0.27;

    if false {
        let cg = CanyonGeometry::from_single_region(&r1, false, false);

        let params = CanyonParams {
            scale_x: pitch,
            scale_y: pitch,
            run_quantum: 4.0,
        };

        let mut narrator = Narrator::stdout();
        narrator.maybe_log("test");
        let node = params.calculate_run(
            (2.0, -2.43),
            &cg,
            &mut narrator,
            &mut SVGCanyonDiagram::none(),
        );

        for xy in node.into_point_list() {
            es.stitch(xy)?;
        }
    } else {
        let plan = FloodStitchPlan2 {
            tag: 0,
            row0_left_to_right: false,
            row_increasing: false,
            region: r1,
            above: AdjacentRegion::None,
            below: AdjacentRegion::None,
        };

        let stitch_plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.0), 0.0);
        let params = CanyonParams {
            scale_x: pitch,
            scale_y: pitch,
            run_quantum: 4.0,
        };

        let xy0 = (2.0, -2.43);
        es.stitch(xy0)?;
        let node = plan.stitch(CanyonGeometryPlus::Start(xy0), &stitch_plan, &params);

        for xy in node.into_point_list() {
            es.stitch(xy)?;
        }
    }
    Ok(())
}

fn rectangular_pixel_run(x1: i32, x2: i32, y1: i32, y2: i32) -> Vec<PixelRun> {
    (y1..y2)
        .map(|y| PixelRun {
            row: y,
            min_x: x1,
            max_x: x2,
        })
        .collect()
}
