use embroidery_stitcher::{EmbroideryStitcher, StitchSink, ThreadColor};
use filler::canyon_navigator::CanyonGeometryPlus;
use filler::canyon_params::CanyonParams;
use filler::flood_fill::{FloodStitchRegion, ScaleInfo};
use filler::optimize::search_context::SearchContext;
use filler::optimize::{convert, zip_weirdly, FloodStitchPlan2, Node};
use filler::pixel_run::PixelRun;
use filler::svg_diag::SVGRegionDebug;
use filler::StitchFillPlan;
use std::convert::TryFrom;
use std::time::Instant;

#[must_use]
pub fn rectangular_pixel_run(x1: i32, x2: i32, y1: i32, y2: i32) -> Vec<PixelRun> {
    (y1..y2)
        .map(|y| PixelRun {
            row: y,
            min_x: x1,
            max_x: x2,
        })
        .collect()
}

fn main() -> Result<(), std::io::Error> {
    let params = CanyonParams {
        scale_x: 0.2,
        scale_y: 0.2,
        run_quantum: 0.4,
    };
    for cols in 2..4 {
        for rows in 2..3 {
            sequence_regular(&params, cols, rows)?;
        }
    }
    Ok(())
}

fn sequence_regular(params: &CanyonParams, cols: usize, rows: usize) -> Result<(), std::io::Error> {
    let regions = regions_for_holes(cols, rows);
    println!(
        "design for level {}x{} has {} regions",
        cols,
        rows,
        regions.len()
    );
    //println!("{:#?}", &regions);
    let _ = SVGRegionDebug::dump_regions(
        &regions,
        "/tmp/regions.svg",
        &Some(ScaleInfo {
            x: params.scale_x,
            y: params.scale_y,
        }),
    );
    let ctx: SearchContext = SearchContext::new(regions, params.clone(), None);

    let start = Instant::now();
    let result = if true {
        ctx.astar_parallel()
    } else {
        ctx.astar()
    };
    let elapsed = start.elapsed();
    println!(
        "A* for {}x{} cached {} paths; ({} cache hits; {} elapsed)",
        cols,
        rows,
        ctx.hash_count(),
        ctx.cache_hits(),
        elapsed.as_secs_f32(),
    );

    let mut solution_trace = result.unwrap().0;
    let win = solution_trace.pop().unwrap();
    //println!("win {:#?}", win);

    stitch_to_file(&ctx, win, params, &format!("/tmp/hole_{cols}x{rows}.csv",))
}

fn node_to_plan(ctx: &SearchContext, x: Node) -> Vec<FloodStitchPlan2> {
    match x {
        Node::A(roots, plans) => {
            let mut tmp = zip_weirdly(&ctx.regions, plans);
            convert(&mut tmp, &roots)
        }
        Node::Void | Node::Illegal => vec![],
    }

    //image_to_stitches3()
}

fn stitch_to_file(
    ctx: &SearchContext,
    x: Node,
    params: &CanyonParams,
    ofname: &str,
) -> Result<(), std::io::Error> {
    let mut es = EmbroideryStitcher::new(vec![ThreadColor::new(0, 0, 0, 0, "black")], ofname)?;

    es.set_svg_auto()?;

    let plans = node_to_plan(ctx, x);

    let stitch_fill_plan = StitchFillPlan::tatami(params.scale_y, 2.);

    for plan in plans {
        //println!("{:#?}", plan);
        let node = plan.stitch(CanyonGeometryPlus::None, &stitch_fill_plan, params);
        es.stitch_multi_iter(node, false)?;
    }

    Ok(())
}

fn regions_for_holes(rows: usize, cols: usize) -> Vec<FloodStitchRegion> {
    let mut rval = Vec::new();

    let x1 = 10;
    let x2 = x1 + 10 + 20 * i32::try_from(cols).expect("wrap");
    let y1 = 8;
    let y2 = 16;
    let runs = rectangular_pixel_run(x1, x2, y1, y2);
    let fsr0 = FloodStitchRegion::new(&runs);
    rval.push(fsr0);

    for row in 0..rows {
        let y1 = 16 + 16 * i32::try_from(row).expect("wrap");
        let y2 = y1 + 8;

        let x1 = 10;
        let fsr1 = FloodStitchRegion::new(&rectangular_pixel_run(x1, x1 + 10, y1, y2));
        rval.push(fsr1);
        for col in 0..cols {
            let x1 = 30 + 20 * i32::try_from(col).expect("wrap");
            let fsr1 = FloodStitchRegion::new(&rectangular_pixel_run(x1, x1 + 10, y1, y2));
            rval.push(fsr1);
        }

        let x1 = 10;
        let x2 = x1 + 10 + 20 * i32::try_from(cols).expect("wrap");
        let y3 = y2 + 8;
        let runs = rectangular_pixel_run(x1, x2, y2, y3);
        let fsr2 = FloodStitchRegion::new(&runs);
        rval.push(fsr2);
    }

    rval
}
