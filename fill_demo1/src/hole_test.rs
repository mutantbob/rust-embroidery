extern crate filler;

use filler::canyon_navigator::CanyonParams;
use filler::flood_fill::FloodStitchRegion;
use filler::optimize::search_context::SearchContext;
use filler::pixel_run::PixelRun;

pub fn rectangular_pixel_run(x1: i32, x2: i32, y1: i32, y2: i32) -> Vec<PixelRun> {
    (y1..y2)
        .map(|y| PixelRun {
            row: y,
            min_x: x1,
            max_x: x2,
        })
        .collect()
}

fn main() {
    let params = CanyonParams {
        scale_x: 0.1,
        scale_y: 0.1,
        run_quantum: 0.4,
    };
    for cols in 0..3 {
        for rows in 0..3 {
            let regions = regions_for_holes(cols, rows);
            println!(
                "design for level {}x{} has {} regions",
                cols,
                rows,
                regions.len()
            );
            let ctx: SearchContext = SearchContext::new(regions, params.clone(), None);

            let _result = ctx.astar();
            println!(
                "A* for {}x{} cached {} paths; ({} cache hits)",
                cols,
                rows,
                ctx.hash_count(),
                ctx.cache_hits()
            );
        }
    }
}

fn regions_for_holes(rows: usize, cols: usize) -> Vec<FloodStitchRegion> {
    let mut rval = Vec::new();

    let x1 = 10;
    let x2 = x1 + 10 + 20 * cols as i32;
    let y1 = 8;
    let y2 = 16;
    let runs = rectangular_pixel_run(x1, x2, y1, y2);
    let fsr0 = FloodStitchRegion::new(&runs);
    rval.push(fsr0);

    for row in 0..rows {
        let y1 = 16 * row as i32;
        let y2 = y1 + 8;

        let x1 = 10;
        let fsr1 = FloodStitchRegion::new(&rectangular_pixel_run(x1, x1 + 10, y1, y2));
        rval.push(fsr1);
        for col in 0..cols {
            let x1 = 30 + 20 * col as i32;
            let fsr1 = FloodStitchRegion::new(&rectangular_pixel_run(x1, x1 + 10, y1, y2));
            rval.push(fsr1);
        }

        let x1 = 10;
        let x2 = x1 + 10 + 20 * cols as i32;
        let y3 = y2 + 8;
        let runs = rectangular_pixel_run(x1, x2, y2, y3);
        let fsr2 = FloodStitchRegion::new(&runs);
        rval.push(fsr2);
    }

    rval
}
