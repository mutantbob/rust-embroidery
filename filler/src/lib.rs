use std::fs::File;
use std::io::{ErrorKind, Write};

use crate::canyon_params::CanyonParams;
use crate::flood_fill::FloodStitchRegion;
use crate::optimize::{AdjacentRegion, FloodStitchPlan2};
pub use baste_maze::baste_maze;
#[cfg(feature = "canyon-debug")]
use canyon_debug::SVGCanyonDebug;
use canyon_navigator::{CanyonGeometry, CanyonGeometryPlus};
use embroidery_stitcher::{EmbroideryStitcher, StitchSink};
use flood_fill::L2;
use flood_stitch_plan::{FloodStitchPlan, StitchTreeNode};
use optimize::optimize_stitches;
#[cfg(not(feature = "canyon-debug"))]
use svg_diag::SVGCanyonDiagram;

pub mod baste_maze;
#[cfg(feature = "canyon-debug")]
pub mod canyon_debug;
pub mod canyon_navigator;
pub mod canyon_params;
pub mod cracked_row;
pub mod flood_fill;
pub mod flood_stitch_plan;
pub mod old;
pub mod optimize;
pub mod pixel_run;
pub mod svg_diag;

///
/// If you are having problems with
/// ``error[E0271]: type mismatch resolving `<&Vec<(f32, f32)> as IntoIterator>::Item == (f32, f32)` ``
/// try
/// `expr.iter().copied()`
pub fn stitch_point_iter<I>(
    es: &mut EmbroideryStitcher,
    point_list: I,
) -> Result<(), std::io::Error>
where
    I: IntoIterator<Item = (f32, f32)>,
{
    let mut first: bool = true;
    for p in point_list {
        if first {
            es.jump(p)?;
            first = false;
        } else {
            es.stitch(p)?;
        }
    }

    Ok(())
}

pub fn bean_stitch_point_list(
    es: &mut EmbroideryStitcher,
    point_list: &mut [(f32, f32)],
) -> Result<(), std::io::Error> {
    let prelude = vec![2, 1];
    let pattern = vec![0, 1, 0];
    let epilogue = vec![0, -1, -2];

    stitch_point_list_pattern(es, point_list, &prelude, &pattern, &epilogue)
}

pub fn stitch_point_list_pattern(
    es: &mut EmbroideryStitcher,
    point_list: &mut [(f32, f32)],
    prelude: &[usize],
    pattern: &[usize],
    epilogue: &[i32],
) -> Result<(), std::io::Error> {
    use std::cmp::max;

    let max_o: usize = pattern.iter().fold(0, |a, b| max(a, *b));

    let mut first: bool = true;
    for idx in prelude {
        if first {
            es.jump(point_list[*idx])?;
            first = false;
        } else {
            es.stitch(point_list[*idx])?;
        }
    }
    for idx in 0..(point_list.len() - max_o) {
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
        let idx = point_list.len() as i32 - 1 + *offset;
        if idx >= 0 {
            es.stitch(point_list[idx as usize])?;
        }
    }
    Ok(())
}

/**
@param fence the fraction of quant to subtract out
*/
pub fn quantize_up(x: f32, x0: f32, quant: f32, phase: f32, fence: f32) -> f32 {
    let n = ((x - x0) / quant - phase - fence).ceil();
    (n + phase) * quant + x0
}

/**
@param fence the fraction of quant to subtract out
*/
pub fn quantize_down(x: f32, x0: f32, quant: f32, phase: f32, fence: f32) -> f32 {
    let n = ((x - x0) / quant - phase - fence).floor();
    (n + phase) * quant + x0
}

#[allow(clippy::float_cmp)]
pub fn stitch_horiz_run2(
    stitch_points: &mut Vec<(f32, f32)>,
    start_x: f32,
    end_x: f32,
    row: i32,
    plan: &StitchFillPlan,
    stitch_first: bool,
    stitch_last: bool,
) {
    let y = plan.y_for_row(row);
    if end_x > start_x {
        let mut col = plan.next_col_after_x(row, start_x);
        let mut x = plan.x_for_pos(row, col);
        if stitch_first && start_x < x {
            stitch_points.push((start_x, y))
        }
        while x < end_x {
            stitch_points.push((x, y));

            col += 1;
            x = plan.x_for_pos(row, col);
        }
        if x == end_x || stitch_last && x > end_x {
            stitch_points.push((end_x, y));
        }
    } else {
        let mut col = plan.prev_col_before_x(row, start_x);
        let mut x = plan.x_for_pos(row, col);
        if stitch_first && start_x > x {
            stitch_points.push((start_x, y))
        }
        while x > end_x {
            stitch_points.push((x, y));

            col -= 1;
            x = plan.x_for_pos(row, col);
        }
        if x == end_x || stitch_last && end_x > x {
            stitch_points.push((end_x, y));
        }
    }
}

fn i_div_mod(num: i32, denom: i32) -> (i32, i32) {
    let mut remainder = num % denom;
    let mut whole = num / denom;

    if remainder < 0 {
        remainder += denom;
        whole -= 1;
    }

    (whole, remainder)
}

pub fn rotator(
    ncols: i32,
    nrows: i32,
    x_scale: f32,
    y_scale: f32,
    theta_cw: f32,
) -> impl Fn(&(f32, f32)) -> (f32, f32) {
    move |xy: &(f32, f32)| {
        rotated(
            *xy,
            ncols as f32 * x_scale / 2.,
            -nrows as f32 * y_scale / 2.,
            theta_cw,
        )
    }
}

pub fn rotator1(ncols: i32, nrows: i32, theta_cw: f32) -> impl Fn(&(f32, f32)) -> (f32, f32) {
    move |xy: &(f32, f32)| rotated(*xy, ncols as f32 / 2., -nrows as f32 / 2., theta_cw)
}

///
/// cy should probably negative,
/// because SVG's coordinate system does not match embroidery's coordinate system
pub fn rotated(xy: (f32, f32), cx: f32, cy: f32, theta_cw: f32) -> (f32, f32) {
    let x1 = xy.0 - cx;
    let y1 = xy.1 - cy;

    let ct = theta_cw.cos();
    let st = theta_cw.sin();
    let x2 = x1 * ct - y1 * st;
    let y2 = x1 * st + y1 * ct;

    (x2 + cx, y2 + cy)
}

//

pub struct RGBImage {
    pub width: i32,
    pub height: i32,
    pub rgbs: Vec<u8>,
}

impl RGBImage {
    pub fn new(w: i32, h: i32, rgbs: Vec<u8>) -> RGBImage {
        RGBImage {
            width: w,
            height: h,
            rgbs,
        }
    }

    pub fn match_at(&self, x: i32, y: i32, color: (u8, u8, u8)) -> bool {
        let rgb = &self[(x, y)];
        rgb[0] == color.0 && rgb[1] == color.1 && rgb[2] == color.2
    }
}

impl std::ops::Index<(i32, i32)> for RGBImage {
    type Output = [u8];
    fn index(&self, xy: (i32, i32)) -> &[u8] {
        let idx = ((xy.1 * self.width + xy.0) * 3) as usize;
        if idx > self.rgbs.len() {
            println!(
                "rgb index out of bounds {} = {}*{}+{}",
                idx, xy.1, self.width, xy.0
            );
        }

        &self.rgbs[idx..idx + 3]
    }
}

//

pub struct BoolImage {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<bool>,
}

impl BoolImage {
    pub fn new(width: i32, height: i32) -> BoolImage {
        let pixels = vec![false; (width * height) as usize];
        BoolImage {
            width,
            height,
            pixels,
        }
    }

    pub fn equals(src: &RGBImage, color: (u8, u8, u8)) -> BoolImage {
        let mut pixels = vec![false; (src.width * src.height) as usize];

        for (i, pixel) in pixels.iter_mut().enumerate() {
            let base = i * 3;
            *pixel = src.rgbs[base] == color.0
                && src.rgbs[base + 1] == color.1
                && src.rgbs[base + 2] == color.2
        }

        BoolImage {
            width: src.width,
            height: src.height,
            pixels,
        }
    }
}

impl std::ops::Index<(i32, i32)> for BoolImage {
    type Output = bool;
    fn index(&self, xy: (i32, i32)) -> &bool {
        let idx = (xy.1 * self.width + xy.0) as usize;
        if idx > self.pixels.len() {
            println!(
                "pixel index out of bounds {} = {}*{}+{}",
                idx, xy.1, self.width, xy.0
            );
        }

        &self.pixels[idx]
    }
}

impl std::ops::IndexMut<(i32, i32)> for BoolImage {
    // type Output = bool;
    fn index_mut(&mut self, xy: (i32, i32)) -> &mut bool {
        let idx = (xy.1 * self.width + xy.0) as usize;
        if idx > self.pixels.len() {
            println!(
                "pixel index out of bounds {} = {}*{}+{}",
                idx, xy.1, self.width, xy.0
            );
        }

        &mut self.pixels[idx]
    }
}

//

pub fn image_to_stitches2(
    stitch_points: &mut Vec<(f32, f32)>,
    img: RGBImage,
    color: (u8, u8, u8),
    plan: &StitchFillPlan,
    x_scale: f32,
    do_baste_maze: bool,
) {
    image_to_stitches3(
        stitch_points,
        img,
        color,
        plan,
        x_scale,
        None,
        do_baste_maze,
    )
}

pub fn image_to_stitches3(
    stitch_points: &mut Vec<(f32, f32)>,
    img: RGBImage,
    color: (u8, u8, u8),
    plan: &StitchFillPlan,
    x_scale: f32,
    prev_xy: Option<(f32, f32)>,
    do_baste_maze: bool,
) {
    image_to_stitches4(
        stitch_points,
        &BoolImage::equals(&img, color),
        plan,
        x_scale,
        prev_xy,
        None,
        do_baste_maze,
    )
}

pub fn image_to_stitches4(
    stitch_points: &mut Vec<(f32, f32)>,
    img: &BoolImage,
    plan: &StitchFillPlan,
    x_scale: f32,
    prev_xy: Option<(f32, f32)>,
    restrict_l2r: Option<bool>,
    do_baste_maze: bool,
) {
    println!("regionize");
    let regions = flood_fill::regionize_bw(img);
    //println!("{:?}", regions);

    //let region_debug = SVGRegionDebug::new("/tmp/sequence.svg").ok();

    let flood_plans = optimize_stitches(regions, prev_xy, (x_scale, plan.pitch), restrict_l2r);

    //println!("flood plans {:#?}", flood_plans);

    for flood_plan in flood_plans {
        let node = flood_plan.stitch(
            CanyonGeometryPlus::None,
            plan,
            &CanyonParams {
                scale_x: x_scale,
                scale_y: plan.pitch,
                run_quantum: 4.0,
            },
        );

        //println!("stitches {:#?}", node.count_points());

        if do_baste_maze {
            let (x0, y0) = node.first().unwrap();
            let tack = baste_maze(
                &paint_flood_plan(&flood_plan, (img.width as usize, img.height as usize)),
                (plan.pitch / x_scale * 8.) as usize,
                8,
                (x_scale, plan.pitch),
                Some((*x0, *y0)),
            );

            stitch_points.extend(tack);

            if true {
                match stitch_points.last() {
                    Some(end) => println!("end of bridge {:?} -vs- {},{}", end, x0, y0),
                    None => println!("no baste bridge"),
                }
            }
        }

        stitch_points.extend(node);
    }
}

fn paint_flood_plan(plan: &FloodStitchPlan2, (width, height): (usize, usize)) -> BoolImage {
    let mut rval = BoolImage::new(width as i32, height as i32);
    paint_flood_plan_recurse(plan, &mut rval);
    rval
}

fn paint_flood_plan_recurse(plan: &FloodStitchPlan2, target: &mut BoolImage) {
    let region = &plan.region;
    paint_regions_into(vec![region], target);

    match &plan.children {
        AdjacentRegion::None => {}
        AdjacentRegion::FirstUncracked(children) | AdjacentRegion::Regular(children) => {
            children.for_each(move |other| paint_flood_plan_recurse(other, target))
        }
    }
}

pub fn paint_regions<'a, I>(regions: I, (width, height): (usize, usize)) -> BoolImage
where
    I: IntoIterator<Item = &'a FloodStitchRegion>,
{
    let mut rval = BoolImage::new(width as i32, height as i32);
    paint_regions_into(regions, &mut rval);
    rval
}

fn paint_regions_into<'a, I>(regions: I, rval: &mut BoolImage)
where
    I: IntoIterator<Item = &'a FloodStitchRegion>,
{
    for region in regions {
        for (subrow, x_span) in region.x_spans.iter().enumerate() {
            let row = subrow + region.min_row as usize;
            let base = row * rval.width as usize;
            assert!(x_span.0 >= 0, "min_x<0");
            if x_span.1 >= rval.width {
                panic!(" I guessed wrong {} >= {}", x_span.1, rval.width);
            }
            if row >= rval.height as usize {
                panic!(" I guessed wrong {} >= {}", row, rval.height);
            }
            for x in x_span.0..(x_span.1 + 1) {
                let b2 = base + x as usize;
                if b2 >= rval.pixels.len() {
                    panic!(
                        "wat? {},{} -vs- {}x{} = {}",
                        x,
                        row,
                        rval.width,
                        rval.height,
                        rval.pixels.len()
                    )
                }
                rval.pixels[b2] = true
            }
        }
    }
}

pub fn stitch_baste_ending_near(
    tack: &[(f32, f32)],
    flood_stitch_start: (f32, f32),
    stitch_points: &mut Vec<(f32, f32)>,
) -> Option<usize> {
    if let Some(idx0) = index_of_closest_point(tack, flood_stitch_start) {
        println!("{:?} closest to {:?}", tack[idx0], flood_stitch_start);
        let count = tack.len();

        for i in 0..count {
            stitch_points.push(tack[(i + 1 + idx0) % count]);
        }
        Some(idx0)
    } else {
        None
    }
}

pub fn index_of_closest_point(points: &[(f32, f32)], (x0, y0): (f32, f32)) -> Option<usize> {
    if points.is_empty() {
        return None;
    }

    let mut rval = 0;
    let mut best_dist = {
        let (x1, y1) = points[rval];
        L2(x1 - x0, y1 - y0)
    };

    for (i, (x1, y1)) in points.iter().enumerate() {
        let dist = L2(x1 - x0, y1 - y0);
        if dist < best_dist {
            rval = i;
            best_dist = dist;
        }
    }

    Some(rval)
}

pub fn match_adjacent_4(img: &RGBImage, color: (u8, u8, u8), x: i32, y: i32) -> bool {
    let l0 = x > 0 && img.match_at(x - 1, y, color);
    let r0 = x + 1 < img.width && img.match_at(x + 1, y, color);
    let cu = y > 0 && img.match_at(x, y - 1, color);
    let cd = y + 1 < img.height && img.match_at(x, y + 1, color);

    l0 || r0 || cu || cd
}

pub fn match_adjacent_8(img: &RGBImage, color: (u8, u8, u8), x: i32, y: i32) -> bool {
    let l0 = x > 0 && img.match_at(x - 1, y, color);
    let lu = x > 0 && y > 0 && img.match_at(x - 1, y - 1, color);
    let ld = x > 0 && y + 1 < img.height && img.match_at(x - 1, y + 1, color);
    let r0 = x + 1 < img.width && img.match_at(x + 1, y, color);
    let ru = x + 1 < img.width && y > 0 && img.match_at(x + 1, y - 1, color);
    let rd = x + 1 < img.width && y + 1 < img.height && img.match_at(x + 1, y + 1, color);
    let cu = y > 0 && img.match_at(x, y - 1, color);
    let cd = y + 1 < img.height && img.match_at(x, y + 1, color);

    l0 || lu || ld || r0 || ru || rd || cu || cd
}

/**
fill_color: this is the color marking pixels that are the basis for the expansion
mask_color: these are pixels that are candidates for being expanded into
*/
pub fn dilate_image(
    img: &RGBImage,
    fill_color: (u8, u8, u8),
    mask_color: (u8, u8, u8),
) -> RGBImage {
    let mut new_rgbs = vec![0; (img.width * img.height * 3) as usize];

    for y in 0..img.height {
        for x in 0..img.width {
            let idx: usize = (3 * (y * img.width + x)) as usize;
            if img.match_at(x, y, mask_color) && match_adjacent_8(img, fill_color, x, y) {
                new_rgbs[idx] = fill_color.0;
                new_rgbs[idx + 1] = fill_color.1;
                new_rgbs[idx + 2] = fill_color.2;
            } else {
                new_rgbs[idx] = img.rgbs[idx];
                new_rgbs[idx + 1] = img.rgbs[idx + 1];
                new_rgbs[idx + 2] = img.rgbs[idx + 2];
            }
        }
    }

    RGBImage::new(img.width, img.height, new_rgbs)
}

pub fn better_mod(num: i32, denom: usize) -> usize {
    let mut rval = num % denom as i32;
    while rval < 0 {
        rval += denom as i32;
    }
    rval as usize
}

//

#[derive(Debug)]
pub struct StitchFillPattern {
    rows: Vec<Vec<f32>>,
    length: f32,
}

impl StitchFillPattern {
    pub fn new(rows: Vec<Vec<f32>>, length: f32) -> StitchFillPattern {
        if rows.is_empty() {
            panic!("bad stitch fill pattern, no rows");
        }
        StitchFillPattern { rows, length }
    }

    pub fn pattern_for_row(&self, row: i32) -> &Vec<f32> {
        let n_rows = self.rows.len();
        let r2: usize = better_mod(row, n_rows);

        &self.rows[r2]
    }

    pub fn x_for_pos(&self, row: i32, col: i32) -> f32 {
        let pattern = self.pattern_for_row(row);
        let p_len: i32 = pattern.len() as i32;
        let (u, j) = i_div_mod(col, p_len);

        (u as f32) * self.length + pattern[j as usize]
    }

    pub fn next_col_after_x(&self, row: i32, x: f32) -> i32 {
        let pattern = self.pattern_for_row(row);

        let cycles = (x / self.length).floor();
        let remainder = x - cycles * self.length;

        for i in 0..pattern.len() {
            //println!("next_col_after({},{})  check {} <= pattern[{}]:{}", row, x, remainder, i, pattern[i]);
            if remainder <= pattern[i] {
                //println!("return {}*{} + {}", cycles, pattern.len(), i);
                return (cycles as i32) * pattern.len() as i32 + i as i32;
            }
        }
        //println!("return (1+{})*{} ", cycles, pattern.len());

        (1 + cycles as i32) * pattern.len() as i32
    }

    pub fn prev_col_before_x(&self, row: i32, x: f32) -> i32 {
        let pattern = self.pattern_for_row(row);

        let cycles = (x / self.length).floor();
        let remainder = x - cycles * self.length;

        for i in 0..pattern.len() {
            //println!("prev_col_before_x({},{})  check {} < pattern[{}]", row, x, remainder, i);
            if remainder < pattern[i] {
                return (cycles as i32) * pattern.len() as i32 + i as i32 - 1;
            }
        }
        //println!("return {}*{} + {} -1", cycles, pattern.len(), pattern.len());

        cycles as i32 * pattern.len() as i32 + pattern.len() as i32 - 1
    }

    pub fn tatami(length: f32) -> StitchFillPattern {
        StitchFillPattern::new(vec![vec![0.], vec![0.5 * length]], length)
    }
}

#[derive(Debug)]
pub struct StitchFillPlan {
    pub y0: f32,
    pub pitch: f32,
    pub pattern: StitchFillPattern,
    pub pattern_anchor_x: f32,
}

impl StitchFillPlan {
    pub fn new(
        y0: f32,
        pitch: f32,
        pattern: StitchFillPattern,
        pattern_anchor_x: f32,
    ) -> StitchFillPlan {
        StitchFillPlan {
            y0,
            pitch,
            pattern,
            pattern_anchor_x,
        }
    }

    pub fn y_for_row(&self, row: i32) -> f32 {
        self.y0 + row as f32 * self.pitch
    }

    pub fn next_col_after_x(&self, row: i32, x: f32) -> i32 {
        self.pattern
            .next_col_after_x(row, x - self.pattern_anchor_x)
    }

    pub fn prev_col_before_x(&self, row: i32, x: f32) -> i32 {
        self.pattern
            .prev_col_before_x(row, x - self.pattern_anchor_x)
    }

    pub fn x_for_pos(&self, row: i32, col: i32) -> f32 {
        self.pattern.x_for_pos(row, col) + self.pattern_anchor_x
    }

    pub fn pattern_cycle_size(&self) -> f32 {
        self.pattern.length
    }

    pub fn tatami(pitch: f32, jump: f32) -> StitchFillPlan {
        StitchFillPlan::new(0., pitch, StitchFillPattern::tatami(jump), 0.)
    }
}

#[allow(non_snake_case)]
pub fn save_as_PPM(
    width: i32,
    height: i32,
    rgbs3: &[u8],
    file_name: &str,
) -> Result<(), std::io::Error> {
    use std::path::Path;
    let mut f = File::create(Path::new(file_name))?;
    f.write_all(format!("P6\n{} {} 255\n", width, height).as_bytes())?;
    f.write_all(rgbs3)?;
    println!("wrote {}", file_name);

    Ok(())
}

#[allow(non_snake_case)]
pub fn save_as_PBM(img: &BoolImage, ofname: &str) -> Result<(), std::io::Error> {
    let mut f = File::create(ofname)?;
    writeln!(f, "P1\n{} {}", img.width, img.height)?;
    for val in &img.pixels {
        write!(f, "{}", if *val { "1 " } else { "0 " })?;
    }
    writeln!(f)?;
    println!("wrote {}", ofname);
    Ok(())
}

//

pub struct Narrator<'c> {
    file_handle: Result<Box<dyn Write + 'c>, std::io::Error>,
}

impl<'c> Narrator<'c> {
    pub fn new(path: &str) -> Narrator<'static> {
        Narrator {
            file_handle: File::create(path).map(|f| -> Box<dyn Write> { Box::new(f) }),
        }
    }

    pub fn stdout() -> Narrator<'static> {
        Narrator {
            file_handle: Ok(Box::new(std::io::stdout())),
        }
    }

    pub fn none() -> Narrator<'static> {
        Narrator {
            file_handle: Err(std::io::Error::new(ErrorKind::Other, "never mind")),
        }
    }

    pub fn chain<'a: 'c, 'b: 'c, 'z: 'c>(
        prefix: &'b str,
        base: &'z mut Narrator<'a>,
    ) -> Narrator<'c> {
        Narrator::<'c> {
            file_handle: Ok(Box::new(NarratorWithPrefix::wrapper(prefix, base))),
        }
    }

    pub fn maybe_log<F>(&mut self, msg: F)
    where
        F: Fn() -> String,
    {
        if let Ok(ref mut fh) = self.file_handle {
            let _ = Narrator::under(fh, &msg());
        }
    }

    pub fn maybe_log_str(&mut self, msg: &str) {
        if let Ok(ref mut fh) = self.file_handle {
            let _ = Narrator::under(fh, msg);
        }
    }

    fn under(fh: &mut dyn Write, msg: &str) -> Result<(), std::io::Error> {
        fh.write_all(msg.as_bytes())?;
        fh.write_all(b"\n")?;

        Ok(())
    }

    fn write_all(&mut self, msg: &[u8]) -> Result<(), std::io::Error> {
        if let Ok(ref mut fh) = self.file_handle {
            fh.write_all(msg)
        } else {
            Ok(())
        }
    }

    fn flush(&mut self) -> Result<(), std::io::Error> {
        if let Ok(ref mut fh) = self.file_handle {
            fh.flush()
        } else {
            Ok(())
        }
    }
}

pub struct NarratorWithPrefix<'a, 'b, 'z> {
    pub base: &'z mut Narrator<'a>,
    pub prefix: &'b str,
    pub need_prefix: bool,
}

impl<'a, 'b, 'z> NarratorWithPrefix<'a, 'b, 'z> {
    fn wrapper(prefix: &'b str, base: &'z mut Narrator<'a>) -> NarratorWithPrefix<'a, 'b, 'z> {
        NarratorWithPrefix {
            prefix,
            base,
            need_prefix: true,
        }
    }
}

impl<'a, 'b, 'z> Write for NarratorWithPrefix<'a, 'b, 'z> {
    fn write(&mut self, buf: &[u8]) -> Result<usize, std::io::Error> {
        let mut cursor: usize = 0;
        while cursor < buf.len() {
            if self.need_prefix {
                self.base.write_all(self.prefix.as_bytes())?;
                self.need_prefix = false;
            }
            let subset = &buf[cursor..];
            let idx: Option<usize> = subset.iter().position(|&b8| b8 == 10);
            if let Some(idx) = idx {
                self.base.write_all(&subset[..idx + 1])?;
                cursor += idx + 1;
                self.need_prefix = true;
            } else {
                self.base.write_all(subset)?;
                break;
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<(), std::io::Error> {
        self.base.flush()
    }
}

pub struct ImageToWorld {
    scale: (f32, f32),
}

impl ImageToWorld {
    pub fn new(x: f32, y: f32) -> ImageToWorld {
        ImageToWorld { scale: (x, y) }
    }

    pub fn x_for(&self, col: i32) -> f32 {
        col as f32 * self.scale.0
    }

    pub fn y_for(&self, row: i32) -> f32 {
        -row as f32 * self.scale.1
    }

    pub fn xform(&self, col_row: (i32, i32)) -> (f32, f32) {
        (self.x_for(col_row.0), self.y_for(col_row.1))
    }

    pub fn xform_f(&self, col_row: (f32, f32)) -> (f32, f32) {
        (col_row.0 * self.scale.0, -col_row.1 * self.scale.1)
    }
}

#[cfg(test)]
mod tests;
