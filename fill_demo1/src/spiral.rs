use embroidery_stitcher::{EmbroideryStitcher, StitchSink, ThreadColor};
use filler::baste_maze::BasteCanyonOptimizer;
use filler::{save_as_PBM, BoolImage};
use std::convert::TryFrom;

fn coordinates_for(width: usize, height: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..height).flat_map(move |row| (0..width).map(move |col| (col, row)))
}

struct Spiral {
    width: usize,
    height: usize,
}

impl Spiral {
    #[allow(clippy::cast_precision_loss)]
    fn color_for(&self, x: usize, y: usize) -> bool {
        use std::f32::consts::PI;

        let cx = self.width / 2;
        let cy = self.height / 2;
        let radius = cx.min(cy);

        let dx = i32::try_from(x).expect("wrap") - i32::try_from(cx).expect("wrap");
        let dy = i32::try_from(y).expect("wrap") - i32::try_from(cy).expect("wrap");

        let theta = (dy as f32).atan2(dx as f32);
        let r = ((dx * dx + dy * dy) as f32).sqrt();

        let q = r / 3. - theta + 10.;

        r >= radius as f32 || q % (PI * 2.) < (PI * 1.)
    }
}

fn main() -> Result<(), std::io::Error> {
    let width = 100;
    let height = 120;
    let img = paint_spiral(width, height);

    save_as_PBM(&img, "/tmp/spiral.pbm")?;

    let x_scale = 0.4;
    let y_scale = 0.4;
    baste_canyon(width, height, &img, x_scale, y_scale)?;

    Ok(())
}

#[allow(clippy::cast_possible_truncation)]
#[allow(clippy::cast_precision_loss)]
fn baste_canyon(
    width: usize,
    height: usize,
    img: &BoolImage,
    x_scale: f32,
    y_scale: f32,
) -> Result<(), std::io::Error> {
    let m1 = (width as f32 / 2. - 2., height as f32 / 2.);
    println!(
        "start color {}",
        img[(m1.0.floor() as i32, m1.1.floor() as i32)]
    );
    let result = BasteCanyonOptimizer::bridge_baste_to_flood(
        &[m1],
        img,
        (x_scale, y_scale),
        ((width - 1) as f32 * x_scale, (height - 1) as f32 * -y_scale),
    );

    println!("{} stitches", result.len());

    let mut es = EmbroideryStitcher::new(
        vec![ThreadColor::new(0, 0, 255, 0, "green")],
        "/tmp/spiral.csv",
    )?;
    es.set_svg_auto()?;

    es.stitch_multi_iter(result, false)
}

fn paint_spiral(width: usize, height: usize) -> BoolImage {
    let spiral = Spiral { width, height };
    let pixels = coordinates_for(width, height)
        .map(|(x, y)| spiral.color_for(x, y))
        .collect::<Vec<_>>();

    BoolImage {
        width: i32::try_from(width).expect("truncated"),
        height: i32::try_from(height).expect("truncated"),
        pixels,
    }
}
