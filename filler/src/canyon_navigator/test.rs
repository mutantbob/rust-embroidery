use crate::canyon_navigator::{
    calc_clamped_dx_dy_for_length, calculate_run, CanyonGeometry, CanyonGeometryPlus, CanyonParams,
    CanyonPrelude,
};
use crate::flood_fill::FloodStitchRegion;
use crate::flood_stitch_plan::{FloodStitchIdea, StitchTreeNode};
use crate::svg_diag::SVGCanyonDiagram;
use crate::tests::rectangular_pixel_run;
use crate::{paint_regions, save_as_PBM, Narrator};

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

    //panic!("debug {:?}", point_list);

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

    let cg = cg2.preconcatenated(&r1, true);

    assert_eq!(cg.min_row, 0);
    assert_eq!(cg.row_count, 20);

    for r0 in 0..cg.row_count {
        assert_eq!(cg.x_spans[r0].0, if r0 < 10 { 1 } else { 0 });
        assert_eq!(cg.x_spans[r0].1, if r0 < 10 { 9 } else { 10 });
    }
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
        (20., -19.),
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
        (20., 0.),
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
