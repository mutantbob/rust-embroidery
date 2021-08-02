use embroidery_stitcher::{EmbroideryStitcher, StitchSink, ThreadColor};
use filler::baste_maze::BasteCanyonOptimizer;
use filler::{save_as_PBM, BoolImage};

fn coordinates_for(width: usize, height: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..height)
        .map(move |row| (0..width).map(move |col| (col, row)))
        .flatten()
}

fn main() -> Result<(), std::io::Error> {
    let width = 100;
    let height = 120;
    let pixels = coordinates_for(width, height)
        .map(|(x, y)| {
            if y % 10 < 5 {
                return true;
            }
            if x < 5 && y % 20 < 10 {
                return true;
            }
            if x + 5 >= width && y % 20 >= 10 {
                return true;
            }
            false
        })
        .collect::<Vec<_>>();

    let img = BoolImage {
        width: width as i32,
        height: height as i32,
        pixels,
    };

    save_as_PBM(&img, "/tmp/baste_canyon.pbm")?;

    let x_scale = 0.4;
    let y_scale = 0.4;
    let result = BasteCanyonOptimizer::bridge_baste_to_flood(
        &[(2., 2.)],
        &img,
        (x_scale, y_scale),
        (2. * x_scale, -82. * y_scale),
    );

    println!("{} stitches", result.len());

    let mut es = EmbroideryStitcher::new(
        vec![ThreadColor::new(0, 0, 255, 0, "green")],
        "/tmp/baste_canyon.csv",
    )?;
    es.set_svg("/tmp/baste_canyon.svg")?;

    es.stitch_multi_iter(
        result.iter().map(|(x, y)| (*x * x_scale, -*y * y_scale)),
        false,
    )?;

    Ok(())
}
