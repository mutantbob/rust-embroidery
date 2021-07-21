use crate::canyon_navigator::CanyonGeometryPlus;
use crate::cracked_row::CrackDirection::*;
use crate::cracked_row::{crack_stitch_points, index_to_crack};
use crate::flood_fill::test::debug_harvest_subregion_first_stitches;
use crate::flood_fill::FloodStitchRegion;
use crate::flood_stitch_plan::StitchTreeNode::*;
use crate::flood_stitch_plan::{
    sequence_regions, FloodStitchIdea, FloodStitchPlan, StitchTreeNode,
};
use crate::pixel_run::{find_horiz_runs, PixelRun};
use crate::svg_diag::SVGCanyonDiagram;
use crate::{Narrator, RGBImage, StitchFillPattern, StitchFillPlan};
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
    StitchFillPlan::new(0., 1., StitchFillPattern::tatami(4.), 0.)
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

#[test]
fn test_crackings_1() {
    let region0_ = rectangular_pixel_run(10, 20, 0, 10);
    let region0 = FloodStitchRegion::new(&region0_);

    {
        let plan: FloodStitchPlan =
            FloodStitchIdea::new(region0.clone(), vec![], vec![], 0).into_plan(true, true);

        let x = plan.cracks_for_row(0, 0.1, &mut Narrator::none());
        assert_eq!(0, x.cracks.len());
    }

    let region1 = rectangular_pixel_run(15, 30, 10, 20);

    {
        let (idea, _orphans) = sequence_regions(
            vec![region0, FloodStitchRegion::new(&region1)],
            &None,
            &mut None,
        )
        .unwrap();

        let plan = idea.into_plan(true, true);
        let x = plan.cracks_for_row(plan.region.row_count - 1, 0.1, &mut Narrator::none());
        assert_eq!(1, x.cracks.len());
    }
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

pub fn dump_stitches(node: StitchTreeNode) {
    let basename = "/tmp/x";
    dump_stitches_(node, basename)
        .unwrap_or_else(|e| panic!("failed to save to {}\n{}", basename, e));
}

pub fn dump_stitches_(node: StitchTreeNode, basename: &str) -> Result<(), std::io::Error> {
    let mut es = EmbroideryStitcher::new(
        vec![ThreadColor::new(1, 0, 0, 255, "blue")],
        &format!("{}.csv", basename),
    )?;
    let _ = es.set_svg(&format!("{}.svg", basename));

    let mut stitches = Vec::new();
    node.transfer(&mut stitches);
    for xy in stitches {
        es.stitch(xy)?;
    }
    Ok(())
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

#[test]
pub fn test_single_line_surrounded_cracks() {
    let y0 = 0;
    let y1 = 5;
    let y2 = y1 + 1;
    let y3 = 10;
    let regions = vec![
        FloodStitchRegion::new(&rectangular_pixel_run(0, 7, y0, y1)),
        FloodStitchRegion::new(&rectangular_pixel_run(10, 17, y0, y1)),
        FloodStitchRegion::new(&rectangular_pixel_run(0, 40, y1, y2)),
        FloodStitchRegion::new(&rectangular_pixel_run(5, 10, y2, y3)),
    ];

    let (idea, _orphans) = sequence_regions(regions, &None, &mut None).unwrap();

    println!("{:#?}", &idea);

    let pitch = 1.;

    let plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.), 0.);

    let tree = idea.into_plan(true, true).stitch_(
        &plan,
        pitch,
        CanyonGeometryPlus::None,
        &mut SVGCanyonDiagram::none(),
    );
    println!("{:#?}", tree);

    dump_stitches(tree);
}

#[test]
pub fn test_single_line_surrounded_cracks2() {
    let y0 = 0;
    let y1 = 5;
    let y2 = y1 + 1;
    let y3 = 10;
    let regions = vec![
        // FloodStitchRegion::new(&rectangular_pixel_run(0,7, y0,y1)),
        FloodStitchRegion::new(&rectangular_pixel_run(10, 17, y0, y1)),
        FloodStitchRegion::new(&rectangular_pixel_run(20, 47, y0, y1)),
        FloodStitchRegion::new(&rectangular_pixel_run(0, 40, y1, y2)),
        FloodStitchRegion::new(&rectangular_pixel_run(1, 60, y2, y3)),
    ];

    let (stitch_idea, _orphans) = sequence_regions(regions, &None, &mut None).unwrap();

    println!("{:?}", &stitch_idea);

    assert_eq!(stitch_idea.tag, 0);
    {
        assert_eq!(stitch_idea.successors.len(), 1);
        let s2 = &stitch_idea.successors[0];
        assert_eq!(s2.tag, 2);
        assert_eq!(s2.predecessors.len(), 0);
        assert_eq!(s2.successors.len(), 2);
        assert_eq!(s2.successors[0].tag, 3);
        assert_eq!(s2.successors[1].tag, 1);

        let plan2 = s2.clone().into_plan(
            stitch_idea.region.left_to_right_for_other(true, &s2.region),
            true,
        );
        assert_eq!(plan2.row_left_to_right(0), false);
    }

    let pitch = 1.;

    let fill_plan = StitchFillPlan::new(0.0, pitch, StitchFillPattern::tatami(4.), 0.);

    let flood_plan = stitch_idea.into_plan(true, true);
    assert_eq!(flood_plan.row_left_to_right(0), true);
    assert_eq!(flood_plan.row_left_to_right(y1 as usize), false);
    let tree = flood_plan.stitch_(
        &fill_plan,
        pitch,
        CanyonGeometryPlus::None,
        &mut SVGCanyonDiagram::none(),
    );

    println!("{:#?}", &tree);

    {
        let x1 = tree
            .as_subregion()
            .and_then(|(_tag, tree0)| tree0.nodes[2].as_subregion());
        let (tag, subnodes) = x1.unwrap();

        assert_eq!(tag, 2);

        for subnode in &subnodes.nodes {
            match subnode {
                SubRegion(tag2, _) => println!("subregion({}, _)", tag2),
                Empty => {}
                Plain(stitches) => println!("plain ({:?})", stitches),
                Canyon(_) => println!("canyon"),
            }
        }

        let region_stitches: Vec<(usize, Option<(f32, f32)>)> =
            debug_harvest_subregion_first_stitches(subnodes);
        println!(" first stitches of regions = {:?}", region_stitches);
    }

    dump_stitches(tree);
}
