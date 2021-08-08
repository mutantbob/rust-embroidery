use embroidery_stitcher::{EmbroideryStitcher, StitchSink, ThreadColor};
use filler::baste_maze::BasteCanyonOptimizer;
use filler::{save_as_PBM, BoolImage, image_to_stitches3};

fn coordinates_for(width: usize, height: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..height)
        .map(move |row| (0..width).map(move |col| (col, row)))
        .flatten()
}

struct Spiral
{
    width: usize,
    height: usize,
}

impl Spiral {
    fn color_for(&self, x: usize, y: usize) -> bool
    {
        let cx = self.width/2;
        let cy = self.height/2;
        let radius = cx.min(cy);

        let dx = x as i32-cx as i32;
        let dy = y as i32-cy as i32;

        let theta = (dy as f32).atan2(dx as f32);
        let r = ((dx*dx+dy*dy) as f32).sqrt();

        let q = r/3.-theta + 10.;

        use std::f32::consts::PI;

        r>=radius as f32 || q%(PI*2.)<(PI*1.)
    }
}

fn main() -> Result<(), std::io::Error> {
    let width = 100;
    let height = 120;
    let img = paint_spiral(width, height);

    save_as_PBM(&img, "/tmp/spiral.pbm")?;

    let x_scale = 0.4;
    let y_scale = 0.4;
    baste_canyon(width, height, &img, x_scale, y_scale);

    Ok(())
}


fn baste_canyon(width: usize, height: usize, img: &BoolImage, x_scale: f32, y_scale: f32)
->Result<(), std::io::Error>
{
    let m1 = (width as f32 / 2. - 2., height as f32 / 2.);
    println!("start color {}", img[(m1.0.floor() as i32, m1.1.floor() as i32)]);
    let result = BasteCanyonOptimizer::bridge_baste_to_flood(
        &[m1],
        &img,
        (x_scale, y_scale),
        ((width - 1) as f32 * x_scale, (height - 1) as f32 * -y_scale),
    );

    println!("{} stitches", result.len());

    let mut es = EmbroideryStitcher::new(
        vec![ThreadColor::new(0, 0, 255, 0, "green")],
        "/tmp/spiral.csv",
    )?;
    es.set_svg("/tmp/spiral.svg")?;

    es.stitch_multi_iter(
        result,
        false,
    )
}

fn paint_spiral(width: usize, height: usize) -> BoolImage {
    let spiral = Spiral {
        width,
        height
    };
    let pixels = coordinates_for(width, height)
        .map(|(x, y)| {
            spiral.color_for(x, y)
        })
        .collect::<Vec<_>>();

    let img = BoolImage {
        width: width as i32,
        height: height as i32,
        pixels,
    };
    img
}
