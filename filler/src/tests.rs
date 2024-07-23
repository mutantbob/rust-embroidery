use crate::canyon_navigator::CanyonGeometryPlus;
use crate::cracked_row::CrackDirection::*;
use crate::cracked_row::{crack_stitch_points, index_to_crack};
use crate::flood_fill::FloodStitchRegion;
use crate::flood_stitch_plan::FloodStitchIdea;
use crate::flood_stitch_plan::StitchTreeNode::*;
use crate::pixel_run::{find_horiz_runs, PixelRun};
use crate::svg_diag::SVGCanyonDiagram;
use crate::{RGBImage, StitchFillPattern, StitchFillPlan};
use embroidery_stitcher::{EmbroideryStitcher, StitchSink, ThreadColor};

#[test]
fn test1() {
    let sfp = StitchFillPattern::tatami(4.);
    assert_eq!(sfp.next_col_after_x(0, 0.0), 0);
    assert_eq!(sfp.next_col_after_x(0, 0.1), 1);
    assert_eq!(sfp.next_col_after_x(0, 4.), 1);
    assert_eq!(sfp.next_col_after_x(0, 4.1), 2);

    assert_eq!(sfp.prev_col_before_x(0, 0.0), 0);
    assert_eq!(sfp.prev_col_before_x(0, 0.1), 0);
    assert_eq!(sfp.prev_col_before_x(0, 3.9), 0);
    assert_eq!(sfp.prev_col_before_x(0, 4.0), 1);
    assert_eq!(sfp.prev_col_before_x(0, 4.1), 1);

    assert_eq!(sfp.next_col_after_x(1, 0.0), 0);
    assert_eq!(sfp.next_col_after_x(1, 2.0), 0);
    assert_eq!(sfp.next_col_after_x(1, 2.1), 1);
    assert_eq!(sfp.next_col_after_x(1, 4.), 1);
    assert_eq!(sfp.next_col_after_x(1, 6.0), 1);
    assert_eq!(sfp.next_col_after_x(1, 6.1), 2);
}

fn forwards_4() -> Vec<(f32, f32)> {
    let y = 7.6;
    let stitch_points = vec![(0., y), (1., y), (2., y), (3., y)];
    stitch_points
}

#[test]
fn test2() {
    let stitch_points = forwards_4();

    assert_eq!(index_to_crack(&stitch_points, (2., OrLesser)), 2);
    assert_eq!(index_to_crack(&stitch_points, (2., OrGreater)), 2);
    assert_eq!(index_to_crack(&stitch_points, (0.9, OrLesser)), 0);
    assert_eq!(index_to_crack(&stitch_points, (0.9, OrGreater)), 1);

    let cracks = crack_stitch_points(
        &stitch_points,
        &vec![
            //(-4.,Before),
            (0.9, OrGreater),
            (2., OrGreater),
            //(77.,After)
        ],
    );

    assert_eq!(cracks.len(), 3);

    assert_eq!(cracks[0].as_slice(), &stitch_points[0..2]);
    assert_eq!(cracks[1].as_slice(), &stitch_points[1..3]);
    assert_eq!(cracks[2].as_slice(), &stitch_points[2..4]);
}

#[test]
fn test_crack_backwards() {
    let y = 7.6;
    let stitch_points = vec![(3., y), (2., y), (1., y), (0., y)];
    let _plan = fill_plan_a();
    let cracks = crack_stitch_points(
        &stitch_points,
        &vec![
            //(77., OrLesser),
            (2., OrLesser),
            (0.9, OrGreater),
            //(-4., OrLesser),
        ],
    );

    assert_eq!(cracks.len(), 3);

    assert_eq!(cracks[0].as_slice(), &stitch_points[0..2]);
    assert_eq!(cracks[1].as_slice(), &stitch_points[1..3]);
    assert_eq!(cracks[2].as_slice(), &stitch_points[2..4]);
}

fn fill_plan_a() -> StitchFillPlan {
    StitchFillPlan::tatami(1., 4.)
}

#[test]
fn test_crack_backwards2() {
    let stitch_points = backwards_4();

    assert_eq!(index_to_crack(&stitch_points, (2., OrLesser)), 1);
    assert_eq!(index_to_crack(&stitch_points, (2., OrGreater)), 1);
    assert_eq!(index_to_crack(&stitch_points, (0.9, OrLesser)), 3);
    assert_eq!(index_to_crack(&stitch_points, (0.9, OrGreater)), 2);

    //let plan = StitchFillPlan::new(0., 1., StitchFillPattern::new(vec![], 1.), 0.);
    let cracks = crack_stitch_points(
        &stitch_points,
        &vec![
            //(77., OrLesser),
            (2., OrLesser),
            (0.9, OrLesser),
            //(-4., OrLesser),
        ],
    );

    assert_eq!(cracks.len(), 3);

    assert_eq!(cracks[0].as_slice(), &stitch_points[0..2]);
    assert_eq!(cracks[1].as_slice(), &stitch_points[1..4]);
    assert_eq!(cracks[2].as_slice(), &stitch_points[3..4]);
}

fn backwards_4() -> Vec<(f32, f32)> {
    let y = 7.6;
    let stitch_points = vec![(3., y), (2., y), (1., y), (0., y)];
    stitch_points
}

fn assert_monotonous(prefix: &str, seq: Vec<f32>) {
    if seq.len() < 2 {
        return;
    }
    let mut left = seq[0];
    let right = seq[seq.len() - 1];
    if left < right {
        for i in 1..(seq.len() - 1) {
            let mid = seq[i];
            assert!(
                left <= mid && mid <= right,
                "{} is not monotonous : {:?}",
                prefix,
                seq
            );
            left = mid;
        }
    } else {
        for i in 1..seq.len() - 1 {
            let mid = seq[i];
            assert!(
                left >= mid && mid >= right,
                "{} is not monotonous : {:?}",
                prefix,
                seq
            );
            left = mid;
        }
    }
}

#[test]
fn test_canyon_1() {
    let pixel_runs: Vec<PixelRun> = (20..25)
        .map(|row| PixelRun {
            row,
            min_x: 20,
            max_x: 25,
        })
        .collect();
    let region4 = FloodStitchRegion::new(&pixel_runs);
    let stitch_plan = fill_plan_a();
    let flood_plan = FloodStitchIdea::new(region4, vec![], vec![], 4).into_plan(true, false);
    let start_xy = (22.0, -19.0);
    let node = flood_plan.stitch_(
        &stitch_plan,
        1.0,
        CanyonGeometryPlus::Start(start_xy),
        &mut SVGCanyonDiagram::new("/tmp/test_canyon_1.txt"),
    );

    println!("{:#?}", node);

    let (x1, y1) = flood_plan.first_stitch_point(|row| stitch_plan.y_for_row(row as i32), 1.0);

    println!("first stitch in region {},{}", x1, y1);

    dump_stitches_(node.iter().copied(), "/tmp/test_canyon_1").unwrap();

    if let SubRegion(_, tree) = node {
        if let (Canyon(stitches1), Plain(stitches2)) = (&tree.nodes[0], &tree.nodes[1]) {
            let seq = concat1v1(start_xy, stitches1, stitches2[0]);

            //println!("canyon xs = {:?}", seq);
            assert_monotonous("canyon stitches", seq.iter().map(|xy| xy.0).collect());
        }
    } else {
        panic!("wat")
    }
}

fn concat1v1(first: (f32, f32), middle: &[(f32, f32)], last: (f32, f32)) -> Vec<(f32, f32)> {
    let mut seq: Vec<(f32, f32)> = vec![first];
    //std::iter::once( start_xy).chain(stitches1).chain(std::iter::once(stitches2[0]))
    //.map(|&xy|xy)
    //.collect();
    seq.extend(middle);
    seq.push(last);
    seq
}

#[test]
fn test_canyon_2() {
    let pixel_runs: Vec<PixelRun> = (20..25)
        .map(|row| PixelRun {
            row,
            min_x: 20,
            max_x: 25,
        })
        .collect();
    let region4 = FloodStitchRegion::new(&pixel_runs);
    let stitch_plan = fill_plan_a();
    let flood_plan = FloodStitchIdea::new(region4, vec![], vec![], 4).into_plan(true, true);
    let start_xy = (22.0, -25.0);
    let node = flood_plan.stitch_(
        &stitch_plan,
        1.0,
        CanyonGeometryPlus::Start(start_xy),
        &mut SVGCanyonDiagram::new("/tmp/test_canyon_2.txt"),
    );

    println!("{:#?}", node);

    if let SubRegion(_, tree) = node {
        if let (Canyon(stitches1), Plain(stitches2)) = (&tree.nodes[0], &tree.nodes[1]) {
            let seq: Vec<(f32, f32)> = concat1v1(start_xy, stitches1, stitches2[0]);

            //println!("canyon xs = {:?}", seq);
            assert_monotonous("canyon stitches", seq.iter().map(|xy| xy.0).collect());
        }
    } else {
        panic!("wat")
    }
}

pub fn dump_stitches<I>(node: I)
where
    I: IntoIterator<Item = (f32, f32)>,
{
    let basename = "/tmp/fftest";
    dump_stitches_(node, basename)
        .unwrap_or_else(|e| panic!("failed to save to {}\n{}", basename, e));
}

pub fn dump_stitches_<I>(node: I, basename: &str) -> Result<(), std::io::Error>
where
    I: IntoIterator<Item = (f32, f32)>,
{
    let mut es = EmbroideryStitcher::new(
        vec![ThreadColor::new(1, 0, 0, 255, "blue")],
        &format!("{}.csv", basename),
    )?;
    let _ = es.set_svg_auto();

    es.stitch_multi_iter(node, false)
}

#[test]
fn test_canyon_3() {
    let pixel_runs: Vec<PixelRun> = (30..70)
        .map(|row| {
            let dy = 50 - row;
            let x = ((22 * 22 - dy * dy) as f32).sqrt();
            PixelRun {
                row,
                min_x: x as i32,
                max_x: 25,
            }
        })
        .collect();
    let region1 = FloodStitchRegion::new(&pixel_runs);

    let stitch_plan = fill_plan_a();

    let flood_plan = FloodStitchIdea::new(region1, vec![], vec![], 4).into_plan(true, true);
    let start_xy = (15.0, -29.0);
    let node = flood_plan.stitch_(
        &stitch_plan,
        1.0,
        CanyonGeometryPlus::Start(start_xy),
        &mut SVGCanyonDiagram::new("/tmp/test_canyon_2.txt"),
    );

    if true {
        dump_stitches(node);
        return;
    }

    println!("{:#?}", node);

    if let SubRegion(_, tree) = node {
        if let (Canyon(stitches1), Plain(stitches2)) = (&tree.nodes[0], &tree.nodes[1]) {
            let seq: Vec<(f32, f32)> = concat1v1(start_xy, stitches1, stitches2[0]);

            //println!("canyon xs = {:?}", seq);
            assert_monotonous("canyon stitches", seq.iter().map(|xy| xy.0).collect());
        }
    } else {
        panic!("wat")
    }
}

fn parse_test_image(bacon: &str, color: &(u8, u8, u8)) -> RGBImage {
    let mut rows: Vec<Vec<bool>> = Vec::new();
    {
        let mut curr_row = Vec::new();
        for ch in bacon.chars() {
            if ch == '\n' {
                rows.push(curr_row);
                curr_row = Vec::new();
            } else {
                curr_row.push(ch == '#');
            }
        }
        if !curr_row.is_empty() {
            rows.push(curr_row);
        }
    }

    let height = rows.len();
    let width = rows
        .iter()
        .map(|row| row.len())
        .max()
        .expect("why did you have zero rows?");

    let mut rgbs = Vec::new();
    for (row, bit_row) in rows.iter().enumerate() {
        for col in 0..width {
            let idx = (row * width + col) * 3;
            if col < bit_row.len() && bit_row[col] {
                rgbs.push(color.0);
                rgbs.push(color.1);
                rgbs.push(color.2);
                rgbs[idx + 1] = color.1;
                rgbs[idx + 2] = color.2;
            } else {
                rgbs.push(0);
                rgbs.push(0);
                rgbs.push(0);
            }
        }
    }

    RGBImage::new(width as i32, height as i32, rgbs)
}

/// can probably get rid of this since I completely reworked flood fill
#[test]
fn test_fill_1() {
    let fill_color = (0, 0, 255);
    let img = parse_test_image(include_str!("test_fill_1.txt"), &fill_color);

    let runs = find_horiz_runs(&img, fill_color);

    println!("{:?}", runs);
}

pub fn rectangular_pixel_run(x1: i32, x2: i32, y1: i32, y2: i32) -> Vec<PixelRun> {
    (y1..y2)
        .map(|y| PixelRun {
            row: y,
            min_x: x1,
            max_x: x2,
        })
        .collect()
}
