use crate::canyon_navigator::{
    calc_clamped_dx_dy_for_length, calculate_run, CanyonGeometry, CanyonGeometryPlus, CanyonParams,
    CanyonPrelude,
};
use crate::flood_fill::FloodStitchRegion;
use crate::flood_stitch_plan::{FloodStitchIdea, StitchTreeNode};
use crate::optimize::{AdjacentRegion, FloodStitchPlan2};
use crate::svg_diag::{NoCanyonDiagram, SVGCanyonDiagram};
use crate::tests::rectangular_pixel_run;
use crate::{paint_regions, save_as_PBM, Narrator, StitchFillPlan};
use assert_approx_eq::assert_approx_eq;
use embroidery_stitcher::{EmbroideryStitcher, StitchSink, ThreadColor};

#[test]
fn test1() {
    println!("test1()");
    let r1: FloodStitchRegion = FloodStitchRegion {
        min_row: 10,
        row_count: 5,
        x_spans: vec![(40, 50), (40, 50), (40, 50), (40, 50), (40, 50)],
    };
    let plan = FloodStitchIdea::new(r1, vec![], vec![], 0).into_plan(true, false);

    let pitch = 1.;
    let xy1 = (42. * pitch, -10. * pitch);
    let canyon: CanyonGeometry = CanyonGeometry::concat(&plan);
    let node = calculate_run(
        xy1,
        pitch,
        pitch,
        &canyon,
        4.,
        &mut super::Narrator::none(),
        &mut SVGCanyonDiagram::new("/tmp/canyon_test1.svg"),
    );
    let point_list = node.into_point_list();

    println!("debug {:?}", point_list);

    assert_eq!(point_list.len(), 2);
    assert!(point_list[0].0 > 40. * pitch);
    assert!(point_list[0].0 < 50. * pitch);
}

#[test]
fn test2() {
    let r1 = FloodStitchRegion::new(&rectangular_pixel_run(-30, -20, -10, 0));
    let plan = FloodStitchIdea::new(r1, vec![], vec![], 0).into_plan(true, true);
    let canyon = CanyonGeometry::concat(&plan);
    let node = calculate_run(
        (-20.0, 0.0),
        1.0,
        1.0,
        &canyon,
        4.,
        &mut Narrator::none(),
        &mut SVGCanyonDiagram::none(),
    );
    println!("{:?}", node);
}

#[test]
fn test_incompatible_1() {
    let r1 = FloodStitchRegion::new(&rectangular_pixel_run(10, 20, 0, 10));
    // let r2 = FloodStitchRegion::new(&rectangular_pixel_run(30, 40, 0, 10));
    let r3 = FloodStitchRegion::new(&rectangular_pixel_run(10, 40, 10, 20));
    let idea1 = FloodStitchIdea::new(r1.clone(), vec![], vec![], 1);
    let idea3 = FloodStitchIdea::new(r3.clone(), vec![], vec![], 3);

    let xy0 = (0.0, 0.0);

    {
        let cp = CanyonPrelude::new(1.0, 1.0, CanyonGeometryPlus::None);
        let p3 = idea3.clone().into_plan(true, true);
        assert_eq!(cp.incompatible(&p3), false)
    }
    {
        let p1 = idea1.clone().into_plan(true, true);
        let p3 = idea3.clone().into_plan(true, true);
        let cp = CanyonPrelude::new(
            1.0,
            1.0,
            CanyonGeometryPlus::Complex(xy0, CanyonGeometry::from_root_region(&p1)),
        );
        assert_eq!(cp.incompatible(&p3), false)
    }
    {
        let p1 = idea1.clone().into_plan(true, true);
        let p3 = idea3.clone().into_plan(true, false);
        let cp = CanyonPrelude::new(
            1.0,
            1.0,
            CanyonGeometryPlus::Complex(xy0, CanyonGeometry::from_root_region(&p1)),
        );
        assert_eq!(cp.incompatible(&p3), true)
    }
    {
        let p1 = idea1.clone().into_plan(true, true);
        let p3 = idea3.clone().into_plan(true, true);
        let cp = CanyonPrelude::new(
            1.0,
            1.0,
            CanyonGeometryPlus::Complex(xy0, CanyonGeometry::from_root_region(&p3)),
        );
        assert_eq!(cp.incompatible(&p1), true)
    }

    {
        let p1 = idea1.clone().into_plan(true, false);
        let p3 = idea3.clone().into_plan(true, false);
        let cp = CanyonPrelude::new(
            1.0,
            1.0,
            CanyonGeometryPlus::Complex(xy0, CanyonGeometry::from_root_region(&p3)),
        );
        assert_eq!(cp.incompatible(&p1), false)
    }
}

#[test]
fn test_calc_clamped_dx_dy_for_length() {
    {
        let (dx, dy) = calc_clamped_dx_dy_for_length(5., 0.75, 10., &mut Narrator::none());
        assert_eq!(dx, 3.0);
        assert_eq!(dy, 4.0);
    }
    {
        let (dx, dy) = calc_clamped_dx_dy_for_length(7., 0.75, 4., &mut Narrator::none());
        println!("{},{}", dx, dy);
        assert_eq!(dx, 3.0);
        assert_eq!(dy, 4.0);
    }
    {
        let (dx, dy) = calc_clamped_dx_dy_for_length(5., 0.75, -10., &mut Narrator::none());
        assert_eq!(dx, -3.0);
        assert_eq!(dy, -4.0);
    }
    {
        let (dx, dy) = calc_clamped_dx_dy_for_length(7., 0.75, -4., &mut Narrator::none());
        println!("{},{}", dx, dy);
        assert_eq!(dx, -3.0);
        assert_eq!(dy, -4.0);
    }
}

#[test]
fn test_preconcatenated() {
    let r1 = FloodStitchRegion::new(&rectangular_pixel_run(1, 9, 0, 10));
    let r2 = FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20));

    let cg2 = CanyonGeometry::from_single_region(&r2, true, true);

    let fsp = FloodStitchPlan2 {
        tag: 1,
        row0_left_to_right: true,
        row_increasing: true,
        region: r1,
        children: AdjacentRegion::None,
    };

    let cg = cg2.preconcatenated(&fsp.region, fsp.row_increasing, fsp.row0_left_to_right);

    assert_eq!(cg.min_row, 0);
    assert_eq!(cg.row_count, 20);

    for r0 in 0..cg.row_count {
        assert_eq!(cg.x_spans[r0].0, if r0 < 10 { 1 } else { 0 });
        assert_eq!(cg.x_spans[r0].1, if r0 < 10 { 9 } else { 10 });
    }

    let (x1, _y1) = cg.first_stitch_point(|row| row as f32, 1.0);

    assert_eq!(x1, fsp.first_stitch_col() as f32);
}

#[test]
fn test_canyon_first_stitch_point_1() {
    let r1 = FloodStitchRegion::new(&rectangular_pixel_run(1, 9, 0, 10));
    let r2 = FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 20));

    let fsp2 = FloodStitchPlan2 {
        tag: 2,
        row0_left_to_right: true,
        row_increasing: true,
        region: r2,
        children: AdjacentRegion::None,
    };

    let cg2 = CanyonGeometry::from_single_region(
        &fsp2.region,
        fsp2.row_increasing,
        fsp2.row0_left_to_right,
    );

    let fsp1 = FloodStitchPlan2 {
        tag: 1,
        row0_left_to_right: true,
        row_increasing: true,
        region: r1,
        children: AdjacentRegion::None,
    };

    let cg = cg2.preconcatenated(&fsp1.region, fsp1.row_increasing, fsp1.row0_left_to_right);

    let x_scale = 0.1;
    let y_scale = 0.1;
    let (x1, y1) = cg.first_stitch_point(|row| -row as f32 * y_scale, x_scale);

    assert_eq!(y1, fsp1.region.min_row as f32 * y_scale);
    assert_eq!(x1, fsp1.first_stitch_col() as f32 * x_scale);

    let mut first_row = Vec::new();
    fsp1.stitch_a_row(
        0,
        &StitchFillPlan::tatami(y_scale, 4.0),
        x_scale,
        &mut first_row,
    );
    assert_approx_eq!(x1, first_row[0].0);
    assert_approx_eq!(y1, first_row[0].1);
}

#[test]
fn test_canyon_first_stitch_point_2() {
    let r1 = FloodStitchRegion::new(&rectangular_pixel_run(1, 9, 0, 10));
    let r2 = FloodStitchRegion::new(&rectangular_pixel_run(0, 10, 10, 19));

    let cg1 = CanyonGeometry::from_single_region(&r1, false, true);

    let fsp = FloodStitchPlan2 {
        tag: 2,
        row0_left_to_right: false,
        row_increasing: false,
        region: r2,
        children: AdjacentRegion::None,
    };

    let cg = cg1.concatenated(&fsp.region, fsp.row_increasing, fsp.row0_left_to_right);

    let x_scale = 0.1;
    let y_scale = 0.1;
    let (x1, _y1) = cg.first_stitch_point(|row| -row as f32 * y_scale, x_scale);

    assert_eq!(x1, fsp.first_stitch_col() as f32 * x_scale);

    let mut first_row = Vec::new();
    fsp.stitch_a_row(
        fsp.region.row_count - 1,
        &StitchFillPlan::tatami(y_scale, 4.0),
        x_scale,
        &mut first_row,
    );
    assert_approx_eq!(x1, first_row[0].0);
}

#[test]
fn test_canyon_first_stitch_point_3() {
    let cg1 = CanyonGeometry {
        min_row: 201,
        row_count: 3,
        x_spans: vec![(652, 725), (653, 726), (653, 727)],
        row_increasing: false,
        row0_left_to_right: false,
    };

    let r2 = FloodStitchRegion {
        min_row: 204,
        row_count: 23,
        x_spans: vec![
            (694, 728),
            (695, 729),
            (696, 731),
            (698, 732),
            (699, 733),
            (701, 735),
            (702, 736),
            (704, 738),
            (705, 740),
            (706, 741),
            (708, 743),
            (710, 745),
            (712, 746),
            (714, 748),
            (716, 750),
            (718, 752),
            (720, 755),
            (722, 757),
            (724, 760),
            (726, 763),
            (728, 767),
            (731, 774),
            (734, 790),
        ],
    };

    let fsp = FloodStitchPlan2 {
        tag: 2,
        row0_left_to_right: true,
        row_increasing: false,
        region: r2,
        children: AdjacentRegion::None,
    };

    let cg = cg1.concatenated(&fsp.region, fsp.row_increasing, fsp.row0_left_to_right);

    let x_scale = 0.1;
    let y_scale = 0.1;
    let (x1, y1) = cg.first_stitch_point(|row| -row as f32 * y_scale, x_scale);

    println!("ri {}; l2r {}", cg.row_increasing, cg.row0_left_to_right);

    let x2 = fsp.first_stitch_col() as f32 * x_scale;

    let mut first_row = Vec::new();
    fsp.stitch_a_row(
        fsp.region.row_count - 1,
        &StitchFillPlan::tatami(y_scale, 4.0),
        x_scale,
        &mut first_row,
    );
    assert_eq!(x2, first_row[0].0, "fsp mismatch X");
    assert_eq!(y1, first_row[0].1, "fsp mismatch Y");

    assert_eq!(x1, x2, "canyon/fsp mismatch");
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

#[test]
fn test_cramped_stitch_1() {
    let cg = CanyonGeometry::from_single_region(&cramped_region_1(), false, false);

    let pitch = 0.27;

    let params = CanyonParams {
        scale_x: 1.0,
        scale_y: 1.0,
        run_quantum: 4.0 / pitch,
    };

    let mut narrator = Narrator::none();
    narrator.maybe_log_str("test");
    let x = params.calculate_run(
        (2.0 / 0.27, -2.43 / 0.27),
        &cg,
        &mut narrator,
        &mut SVGCanyonDiagram::none(),
    );

    println!("stitches = {:?}", x);

    for (x, y) in x.into_point_list() {
        let row = (-y / params.scale_y).floor() as i32 - cg.min_row;
        let col = x / params.scale_x;
        assert!(
            row >= 0 && row < cg.row_count as i32,
            "y={} maps to row {} which is out of bounds [0..{})",
            y,
            row,
            cg.row_count
        );
        let (col1, col2) = cg.x_spans[row as usize];
        assert!(col1 as f32 <= col, "x={} too low < {}", col, col1);
        assert!(col <= col2 as f32, "x={} too high > {}", col, col2);
    }
}

#[test]
fn test_horiz_1() {
    let params = CanyonParams {
        scale_x: 1.0,
        scale_y: 1.0,
        run_quantum: 4.0,
    };

    let mut x_spans: Vec<_> = (0..11).map(|_row| (0, 20)).collect();

    x_spans.extend((11..20).map(|_row| (9, 20)));

    let geom = CanyonGeometry {
        min_row: 0,
        row_count: x_spans.len(),
        x_spans,
        row_increasing: false,
        row0_left_to_right: false,
    };

    assert_eq!(
        (21., -19.),
        geom.first_stitch_point(|row| params.y_for_row(row), params.scale_x)
    );

    let result = params.calculate_run(
        (0., -10.),
        &geom,
        &mut Narrator::none(),
        &mut SVGCanyonDiagram::none(),
    );

    match result {
        StitchTreeNode::Canyon(stitches) => {
            let mut iter = stitches.iter();

            while let Some(&(x, y)) = iter.next() {
                if x < params.x_for_col(9) {
                    assert_eq!(y, -10.);
                } else {
                    break;
                }
            }
        }

        StitchTreeNode::Empty => panic!("expected Plain, not {:?}", StitchTreeNode::Empty),
        StitchTreeNode::Plain(_) => panic!("expected Canyon, not {:?}", "Plain"),
        StitchTreeNode::SubRegion(_, _) => panic!("expected Plain, not {:?}", "SubRegion"),
    }
}

#[test]
fn test_horiz_2() {
    let params = CanyonParams {
        scale_x: 1.0,
        scale_y: 1.0,
        run_quantum: 4.0,
    };

    let mut x_spans: Vec<_> = (0..10).map(|_row| (9, 20)).collect();

    x_spans.extend((10..20).map(|_row| (0, 20)));

    let geom = CanyonGeometry {
        min_row: 0,
        row_count: x_spans.len(),
        x_spans,
        row_increasing: true,
        row0_left_to_right: false,
    };

    assert_eq!(
        (21., 0.),
        geom.first_stitch_point(|row| params.y_for_row(row), params.scale_x)
    );

    let result = params.calculate_run(
        (0., -10.),
        &geom,
        &mut Narrator::none(),
        &mut SVGCanyonDiagram::none(),
    );

    match result {
        StitchTreeNode::Canyon(stitches) => {
            println!("{:?}", &stitches);
            let mut iter = stitches.iter();

            while let Some(&(x, y)) = iter.next() {
                if x < params.x_for_col(9) {
                    assert_eq!(y, -10.);
                } else {
                    break;
                }
            }
        }

        StitchTreeNode::Empty => panic!("expected Canyon, not Empty"),
        StitchTreeNode::Plain(_) => panic!("expected Canyon, not {:?}", "Plain"),
        StitchTreeNode::SubRegion(_, _) => panic!("expected Canyon, not {:?}", "SubRegion"),
    }
}

#[test]
fn test_problem_2() -> Result<(), std::io::Error> {
    let start_xy = (19.832401, -52.513966);
    let geom = CanyonGeometry {
        min_row: 168,
        row_count: 31,
        x_spans: vec![
            (71, 144),
            (70, 144),
            (70, 144),
            (70, 144),
            (70, 144),
            (70, 144),
            (69, 144),
            (69, 144),
            (69, 144),
            (70, 144),
            (70, 144),
            (70, 144),
            (70, 144),
            (70, 144),
            (71, 144),
            (71, 143),
            (71, 143),
            (71, 143),
            (71, 142),
            (72, 142),
            (124, 142),
            (126, 141),
            (127, 141),
            (127, 140),
            (128, 140),
            (128, 139),
            (128, 138),
            (128, 138),
            (127, 137),
            (127, 136),
            (125, 136),
        ],
        row_increasing: false,
        row0_left_to_right: true,
    };

    if true {
        let img = paint_regions(
            &[FloodStitchRegion {
                min_row: geom.min_row,
                row_count: geom.row_count,
                x_spans: geom.x_spans.clone(),
            }],
            (200, 250),
        );
        save_as_PBM(&img, "/tmp/test_problem_2.pbm")?;
    }

    let params = CanyonParams {
        scale_x: 0.2793296,
        scale_y: 0.2793296,
        run_quantum: 0.4,
    };

    let mut narrator = Narrator::new("/tmp/test_problem_2.txt");

    let _ = params.calculate_run(start_xy, &geom, &mut narrator, &mut NoCanyonDiagram::new());

    Ok(())
}

#[test]
fn test_problem_3() -> Result<(), std::io::Error> {
    let params = CanyonParams {
        scale_x: 0.2793296,
        scale_y: 0.2793296,
        run_quantum: 4.0,
    };
    let start = (38.0, -52.234634);
    let geom = CanyonGeometry {
        min_row: 188,
        row_count: 11,
        x_spans: vec![
            (124, 142),
            (126, 141),
            (127, 141),
            (127, 140),
            (128, 140),
            (128, 139),
            (128, 138),
            (128, 138),
            (127, 137),
            (127, 136),
            (125, 136),
        ],
        row_increasing: false,
        row0_left_to_right: true,
    };

    if true {
        let img = paint_regions(
            &[FloodStitchRegion {
                min_row: geom.min_row,
                row_count: geom.row_count,
                x_spans: geom.x_spans.clone(),
            }],
            (200, 250),
        );
        save_as_PBM(&img, "/tmp/test_problem_3.pbm")?;
    }

    let mut narrator = Narrator::new("/tmp/test_problem_3.txt");

    let _ = params.calculate_run(start, &geom, &mut narrator, &mut NoCanyonDiagram::new());

    Ok(())
}

#[test]
fn test_problem_3b() -> Result<(), std::io::Error> {
    let geom = CanyonGeometry {
        min_row: 100,
        row_count: 41,
        x_spans: (0..41)
            .map(|i| if i == 0 { (0, 50) } else { (20, 30) })
            .collect(),
        row_increasing: true,
        row0_left_to_right: true,
    };
    let params = CanyonParams {
        scale_x: 0.2,
        scale_y: 0.2,
        run_quantum: 4.0,
    };
    let start = (
        params.x_for_col(20),
        params.y_for_row(geom.min_row + geom.x_spans.len() as i32 - 1),
    );

    let mut narrator = Narrator::new("/tmp/test_problem_3b.txt");

    let fsp = geom.first_stitch_point(|row| params.y_for_row(row), params.scale_x);

    println!(
        "first stitch point {:?} is ({},{})",
        fsp,
        fsp.0 / params.scale_x,
        -fsp.1 / params.scale_y
    );

    let answer = params.calculate_run(start, &geom, &mut narrator, &mut NoCanyonDiagram::new());

    if let Some(lcp) = answer.iter().last() {
        println!(
            "last canyon point {:?} is ({},{})",
            lcp,
            lcp.0 / params.scale_x,
            -lcp.1 / params.scale_y
        );
    }

    let mut es = EmbroideryStitcher::new(
        vec![ThreadColor::new(0, 0, 0, 0, "black")],
        "/tmp/test_problem_3b.csv",
    )?;

    es.stitch_multi_iter(answer, false)?;

    Ok(())
}

#[test]
fn test_problem_3c() -> Result<(), std::io::Error> {
    let geom = CanyonGeometry {
        min_row: 100,
        row_count: 41,
        x_spans: (0..41)
            .rev()
            .map(|i| if i == 0 { (0, 50) } else { (20, 30) })
            .collect(),
        row_increasing: false,
        row0_left_to_right: true,
    };
    let params = CanyonParams {
        scale_x: 0.2,
        scale_y: 0.2,
        run_quantum: 4.0,
    };

    println!("final row of canyon {:?}", geom.x_spans.last().unwrap());

    let start = (params.x_for_col(30), params.y_for_row(geom.min_row));

    let mut narrator = Narrator::new("/tmp/test_problem_3c.txt");

    let fsp = geom.first_stitch_point(|row| params.y_for_row(row), params.scale_x);

    println!(
        "first stitch point {:?} is ({},{})",
        fsp,
        fsp.0 / params.scale_x,
        -fsp.1 / params.scale_y
    );

    let answer = params.calculate_run(start, &geom, &mut narrator, &mut NoCanyonDiagram::new());

    if let Some(lcp) = answer.iter().last() {
        println!(
            "last canyon point {:?} is ({},{})",
            lcp,
            lcp.0 / params.scale_x,
            -lcp.1 / params.scale_y
        );
    }

    let mut es = EmbroideryStitcher::new(
        vec![ThreadColor::new(0, 0, 0, 0, "black")],
        "/tmp/test_problem_3c.csv",
    )?;

    es.stitch_multi_iter(answer, false)?;
    es.stitch(fsp)?;

    Ok(())
}

#[test]
fn test_canyon_geometry_stitch() {
    use crate::optimize::AdjacentRegion;

    let canyon_pre = CanyonGeometry {
        min_row: 24,
        row_count: 16,
        x_spans: vec![
            (10, 60),
            (10, 60),
            (10, 60),
            (10, 60),
            (10, 60),
            (10, 60),
            (10, 60),
            (10, 60),
            (50, 60),
            (50, 60),
            (50, 60),
            (50, 60),
            (50, 60),
            (50, 60),
            (50, 60),
            (50, 60),
        ],
        row_increasing: false,
        row0_left_to_right: false,
    };

    let r8 = FloodStitchRegion {
        min_row: 40,
        row_count: 8,
        x_spans: vec![
            (10, 60),
            (10, 60),
            (10, 60),
            (10, 60),
            (10, 60),
            (10, 60),
            (10, 60),
            (10, 60),
        ],
    };

    let fsp = FloodStitchPlan2 {
        tag: 0,
        row0_left_to_right: true,
        row_increasing: false,
        region: r8,
        children: AdjacentRegion::None,
    };

    let canyon_pre =
        canyon_pre.concatenated(&fsp.region, fsp.row_increasing, fsp.row0_left_to_right);

    let y_scale = 0.1;
    let x_scale = 0.1;
    let (x1, y1) = canyon_pre.first_stitch_point(|row| -y_scale * row as f32, x_scale);

    let _col = fsp.first_stitch_col();

    let tree = fsp.stitch(
        CanyonGeometryPlus::None,
        &StitchFillPlan::tatami(0.1, 4.0),
        &CanyonParams {
            scale_x: x_scale,
            scale_y: y_scale,
            run_quantum: 0.4,
        },
    );

    let (x, y) = tree.into_iter().next().unwrap();
    println!("{},{}", x, y);

    assert_approx_eq!(y1, y);
    assert_approx_eq!(x1, x);
}
