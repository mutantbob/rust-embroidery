use crate::baste_maze;
use crate::canyon_navigator::CanyonGeometryPlus;
use crate::flood_fill::{FloodStitchRegion, ScaleInfo};
use crate::flood_stitch_plan::spans_touching;
use crate::flood_stitch_plan::FloodStitchIdea;
use crate::stitch_baste_ending_near;
use crate::svg_diag::SVGCanyonDiagram;
use crate::svg_diag::{CanyonDiagnostic, NoCanyonDiagram, SVGRegionDebug};
use crate::BoolImage;
use crate::CanyonGeometry;
use crate::CanyonParams;
use crate::FloodStitchPlan;
use crate::Narrator;
use crate::StitchFillPlan;
use crate::StitchTreeNode;
use embroidery_stitcher::{EmbroideryStitcher, StitchSink};
use std::cmp::Ordering;
use std::convert::TryFrom;

/// # Errors
///
/// if the file I/O calls malfunction, they get propagated.
pub fn stitch_point_list(
    es: &mut EmbroideryStitcher,
    point_list: &mut Vec<(f32, f32)>,
) -> Result<(), std::io::Error> {
    let mut first: bool = true;
    for p in point_list.iter() {
        if first {
            es.jump(*p)?;
            first = false;
        } else {
            es.stitch(*p)?;
        }
    }

    point_list.clear();

    Ok(())
}

pub fn find_index_of_least<T, F>(list: &[T], excluded: &[bool], cmp: F) -> Option<usize>
where
    F: Fn(&T, &T) -> Ordering,
{
    if list.is_empty() {
        return None;
    }
    let mut rval = None;

    for i in 0..list.len() {
        if excluded[i] {
            continue;
        }

        match rval {
            Some(other) => {
                if Ordering::Less == cmp(&list[i], &list[other]) {
                    rval = Some(i);
                }
            }
            None => rval = Some(i),
        }
    }

    rval
}

/// @deprecated
pub fn sequence_regions(
    regions: Vec<FloodStitchRegion>,
    scale_info: &Option<ScaleInfo>,
    region_debug: &mut Option<SVGRegionDebug>,
) -> Option<(FloodStitchIdea, Vec<FloodStitchRegion>)> {
    let mut handled = vec![false; regions.len()];

    let first_idx = find_index_of_least(&regions, &handled, |a, b| a.min_row.cmp(&b.min_row))?;

    let rval = recurse_region_sequence(&regions, &mut handled, first_idx);

    let n = handled.iter().filter(|&h| !h).count();
    if n > 0 {
        println!("ugh, did not sequence all the regions ({n} remaining)",);
        println!("handled = {handled:?}",);
    }

    if let Some(svg) = region_debug.as_mut() {
        for (i, region) in regions.iter().enumerate() {
            let _ = svg.dump_region(region, Some(&format!("{i}",)), scale_info);
        }

        let _ = svg.dump_flood_plan(&rval, scale_info);
    }

    let orphans = regions
        .into_iter()
        .enumerate()
        .filter(|(i, _r)| !handled[*i])
        .map(|(_i, r)| r)
        .collect();

    Some((rval, orphans))
}

/// # Panics
///
/// if scalar value conversions malfunction
pub fn recurse_region_sequence(
    regions: &[FloodStitchRegion],
    handled: &mut Vec<bool>,
    target_idx: usize,
) -> FloodStitchIdea {
    let curr = &regions[target_idx];
    handled[target_idx] = true;

    //let cmp :Box<dyn Fn(&usize,&usize)->Ordering> = region_comparator_startx_rev(regions, true);

    let mut successors: Vec<FloodStitchIdea> = Vec::new();
    {
        let y1 = curr.min_row + i32::try_from(curr.row_count).expect("wrap");
        let mut successor_indices: Vec<usize> = (0..regions.len())
            .filter(|i: &usize| {
                let r2 = &regions[*i];
                !handled[*i] && r2.min_row == y1 && spans_touching(curr, r2)
            })
            .collect();

        //println!("recurse_region_sequence( #{} )", target_idx);
        if !successor_indices.is_empty() {
            //println!("  successor planning for #{} [{}]", target_idx, successor_indices.len());

            //successor_indices.sort_by(&cmp);

            /*
            println!("  successors:\t{:?})", successor_indices);
            for idx2 in successor_indices.iter() {
                println!("    successor #{} xspan[0].x={}", idx2, regions[*idx2].x_spans[0].0);
            }
            */

            successors.push(recurse_region_sequence(
                regions,
                handled,
                successor_indices.remove(0),
            ));
            while !successor_indices.is_empty() {
                let child_idx = successor_indices.remove(0);
                if !handled[child_idx] {
                    successors.push(recurse_region_sequence(regions, handled, child_idx));
                }
            }
            //successors.reverse();
        }
    }

    let mut predecessors: Vec<FloodStitchIdea> = Vec::new();
    {
        // XXX insufficiently tested code
        let y1 = curr.min_row;
        let mut predecessor_indices: Vec<usize> = (0..regions.len())
            .filter(|&i| {
                let r2 = &regions[i];
                let y2 = r2.min_row + i32::try_from(r2.row_count).expect("wrap");
                !handled[i] && y2 == y1 && spans_touching(r2, curr)
            })
            .collect();

        if !predecessor_indices.is_empty() {
            println!(
                "  predecessor planning for #{target_idx} [{}]",
                predecessor_indices.len()
            );

            //predecessor_indices.sort_by(&cmp);

            println!("  predecessors:\t{predecessor_indices:?}",);

            for idx2 in &predecessor_indices {
                println!(
                    "    predecessor #{} xspan[0].x={}",
                    idx2, regions[*idx2].x_spans[0].0
                );
            }

            while !predecessor_indices.is_empty() {
                let child_idx = predecessor_indices.remove(0);
                if !handled[child_idx] {
                    predecessors.push(recurse_region_sequence(regions, handled, child_idx));
                }
            }
            //predecessors.reverse();

            if curr.row_count < 2 {
                // XXX ugh
                let row0 = curr.min_row;
                successors.append(&mut predecessors);
                //successors.sort_by(region_comparator_startx_rev0(true));

                if false {
                    let crack_for = |a: &FloodStitchIdea| {
                        let subplan_y_greater = a.region.min_row >= row0;
                        let row9 = if subplan_y_greater {
                            0
                        } else {
                            a.region.row_count - 1
                        };
                        a.crack(|x| x, row9, true)
                    };
                    for x in &successors {
                        println!("crack is {:?} for {x:?}", crack_for(x),);
                    }
                }

                assert!(predecessors.is_empty(), "I don't know how append() works");
            }
        }
    }

    FloodStitchIdea {
        region: curr.clone(),
        successors,
        predecessors,
        tag: target_idx,
    }
}

#[must_use]
pub fn degenerate(idea: &FloodStitchIdea) -> bool {
    if idea.region.row_count != 1 {
        return false;
    }

    let x0 = idea.region.x_spans[0];
    if x0.0 < x0.1 {
        return false;
    }

    idea.successors.is_empty() && idea.predecessors.is_empty()
}

pub fn assemble_contiguous_regions(
    regions: &[FloodStitchRegion],
    region_debug: &mut Option<SVGRegionDebug>,
    scale_info: &Option<ScaleInfo>,
) -> Vec<FloodStitchIdea> {
    let mut handled = vec![false; regions.len()];
    let mut ideas: Vec<FloodStitchIdea> = Vec::new();
    loop {
        let first_idx = find_index_of_least(regions, &handled, |a, b| a.min_row.cmp(&b.min_row));
        if let Some(first_idx) = first_idx {
            let idea = recurse_region_sequence(regions, &mut handled, first_idx);
            if degenerate(&idea) {
                println!("skipping degenerate region {idea:?}",);
            } else {
                ideas.push(idea);
            }
        } else {
            break;
        }
    }

    if let Some(svg) = region_debug.as_mut() {
        for (i, region) in regions.iter().enumerate() {
            let _ = svg.dump_region(region, Some(&format!("{i}",)), scale_info);
        }

        for idea in &ideas {
            let _ = svg.dump_flood_plan(idea, scale_info);
        }
    }
    ideas
}

pub fn image_to_stitches(
    stitch_points: &mut Vec<(f32, f32)>,
    bool_image: &BoolImage,
    plan: &StitchFillPlan,
    x_scale: f32,
    do_baste_maze: bool,
) {
    println!("regionize");
    let regions = crate::flood_fill::regionize_bw(bool_image);
    println!("{regions:?}",);

    image_to_stitches2(
        stitch_points,
        bool_image,
        plan,
        x_scale,
        do_baste_maze,
        &regions,
    );
}

/// # Panics
///
/// if scalar value conversions malfunction
#[allow(clippy::cast_possible_truncation)]
#[allow(clippy::cast_sign_loss)]
pub fn image_to_stitches2(
    stitch_points: &mut Vec<(f32, f32)>,
    bool_image: &BoolImage,
    plan: &StitchFillPlan,
    x_scale: f32,
    do_baste_maze: bool,
    regions: &[FloodStitchRegion],
) {
    let mut region_debug = SVGRegionDebug::new("/tmp/sequence.svg").ok();

    let mut tack = if do_baste_maze {
        let tack: Vec<(f32, f32)> = baste_maze(
            bool_image,
            (plan.pitch / x_scale * 8.) as usize,
            8,
            (x_scale, plan.pitch),
            None,
        );
        let tack: Vec<(f32, f32)> = tack
            .iter()
            .map(|xy| (xy.0 * x_scale, -xy.1 * plan.pitch))
            .collect();
        Some(tack)
    } else {
        None
    };

    let ideas = assemble_contiguous_regions(
        regions,
        &mut region_debug,
        &Some(ScaleInfo {
            x: x_scale,
            y: plan.pitch,
        }),
    );

    if let Some(tack) = tack.take() {
        if let Some(idea) = ideas.first() {
            let mission = idea.clone().into_plan(true, true);

            let (x0, y0) = mission.first_stitch_point(
                |row| -plan.y_for_row(i32::try_from(row).expect("wrap")),
                x_scale,
            );

            let run = bridge_from_baste_maze_to_flood_start(
                x_scale,
                plan.pitch,
                &tack,
                &mission,
                (x0, y0),
            );
            stitch_points.extend(run.iter());
        }
    }

    let nodes = ideas.into_iter().map(|idea| {
        let mission = idea.into_plan(true, true);

        mission.stitch_(
            plan,
            x_scale,
            CanyonGeometryPlus::None,
            &mut NoCanyonDiagram::new(),
        )
    });

    for node in nodes {
        stitch_points.extend(node);
    }
}

// add the tack stitch cycle to stitch_points, ending at the tack point closest to flood_stitch_start
pub fn bridge_from_baste_maze_to_flood_start(
    x_scale: f32,
    y_scale: f32,
    tack: &[(f32, f32)],
    region_sequence: &FloodStitchPlan,
    flood_stitch_start: (f32, f32),
) -> StitchTreeNode {
    let mut stitch_points = Vec::new();
    if let Some(idx0) = stitch_baste_ending_near(tack, flood_stitch_start, &mut stitch_points) {
        let params = CanyonParams {
            scale_x: x_scale,
            scale_y: y_scale,
            run_quantum: 1., // XXX
        };
        println!(
            "calculate regions_from_point_to_plan_start(); starting at {}",
            region_sequence.tag
        );
        if let Some(route) =
            params.regions_from_point_to_plan_start_old(tack[idx0], region_sequence)
        {
            let geom = CanyonGeometry::concat(&route);
            #[cfg(feature = "canyon-debug")]
            let mut diag = SVGCanyonDebug::new();
            #[cfg(not(feature = "canyon-debug"))]
            let mut diag = SVGCanyonDiagram::new("/tmp/canyons.svg");
            diag.set_start_point(&geom, tack[idx0], |xy| xy);
            let run = params.calculate_run(tack[idx0], &geom, &mut Narrator::stdout(), &mut diag);
            println!("baste to stitch [{}]", run.count_points());
            stitch_points.extend(run);
        }

        StitchTreeNode::Plain(stitch_points)
    } else {
        StitchTreeNode::Empty
    }
}

#[cfg(test)]
mod test {
    use crate::canyon_navigator::CanyonGeometryPlus;
    use crate::flood_fill::test::{dump_stitches, rectangular_pixel_run, tatami4};
    use crate::flood_fill::FloodStitchRegion;
    use crate::flood_stitch_plan::StitchTreeNode::{Canyon, Plain, SubRegion};
    use crate::flood_stitch_plan::{FloodStitchIdea, FloodStitchPlan, StitchTree, StitchTreeNode};
    use crate::old::{recurse_region_sequence, sequence_regions};
    use crate::pixel_run::PixelRun;
    use crate::svg_diag::SVGCanyonDiagram;
    use crate::{Narrator, StitchFillPattern, StitchFillPlan};
    use embroidery_stitcher::EmbroideryStitcher;
    use StitchTreeNode::Empty;

    pub fn guess_first_non_canyon_stitch(node: &StitchTreeNode) -> Option<&(f32, f32)> {
        match node {
            StitchTreeNode::SubRegion(_tag, subtree) => {
                for subnode in &subtree.nodes {
                    if let Some(xy) = guess_first_non_canyon_stitch(&subnode) {
                        return Some(xy);
                    }
                }
                None
            }
            StitchTreeNode::Plain(stitches) => stitches.first(),
            Empty => None,
            StitchTreeNode::Canyon(_) => None,
        }
    }

    pub fn debug_harvest_subregion_first_stitches(
        subnodes: &StitchTree,
    ) -> Vec<(usize, Option<(f32, f32)>)> {
        subnodes
            .nodes
            .iter()
            .filter_map(|subnode| {
                if let StitchTreeNode::SubRegion(tag, _nodes) = subnode {
                    Some((*tag, guess_first_non_canyon_stitch(&subnode).copied()))
                } else {
                    None
                }
            })
            .collect()
    }

    fn rect(min_row: i32, row_count: usize, min_x: i32, max_x: i32) -> FloodStitchRegion {
        let x_spans = (0..row_count).map(|_row| (min_x, max_x)).collect();
        FloodStitchRegion {
            min_row,
            row_count,
            x_spans,
        }
    }

    #[test]
    fn test1() {
        let r1 = FloodStitchRegion::new(&vec![
            PixelRun {
                row: 0,
                min_x: 0,
                max_x: 99,
            },
            PixelRun {
                row: 1,
                min_x: 1,
                max_x: 98,
            },
        ]);
        let r2 = FloodStitchRegion::new(&vec![
            PixelRun {
                row: 2,
                min_x: 10,
                max_x: 20,
            },
            PixelRun {
                row: 3,
                min_x: 10,
                max_x: 20,
            },
        ]);
        let r3 = FloodStitchRegion::new(&vec![
            PixelRun {
                row: 2,
                min_x: 70,
                max_x: 80,
            },
            PixelRun {
                row: 3,
                min_x: 70,
                max_x: 80,
            },
        ]);
        match sequence_regions(vec![r1, r2, r3], &None, &mut None) {
            None => assert!(false),
            Some((plan, orphans)) => {
                //assert_eq!(!plan.row_increasing, false);

                assert_eq!(orphans.len(), 0);

                assert_eq!(plan.tag, 0);
                assert_eq!(plan.successors.len(), 2);

                let plan2: &FloodStitchPlan = &plan.successors[1].clone().into_plan(true, true);
                println!("{:?}", plan2);
                assert_eq!(plan2.tag, 2);
                assert_eq!(plan2.region.min_row, 2);
                assert_eq!(plan2.region.x_spans[0].0, 70);
                //assert_eq!(!plan2.row_increasing, true);
                assert_eq!(plan2.row0_left_to_right, true);

                let plan3: &FloodStitchPlan = &plan.successors[0].clone().into_plan(true, true);
                println!("{:?}", plan3);
                assert_eq!(plan3.tag, 1);
                assert_eq!(plan3.region.min_row, 2);
                assert_eq!(plan3.region.x_spans[0].0, 10);
                //assert_eq!(!plan3.row_increasing, false);
                assert_eq!(plan3.row0_left_to_right, true);
            }
        }
    }

    #[test]
    fn test2() {
        let r1 = FloodStitchRegion::new(&vec![
            PixelRun {
                row: 0,
                min_x: 0,
                max_x: 99,
            },
            PixelRun {
                row: 1,
                min_x: 1,
                max_x: 98,
            },
        ]);
        let r2 = FloodStitchRegion::new(&vec![
            PixelRun {
                row: 2,
                min_x: 10,
                max_x: 20,
            },
            PixelRun {
                row: 3,
                min_x: 10,
                max_x: 20,
            },
        ]);
        let r3 = FloodStitchRegion::new(&vec![
            PixelRun {
                row: 4,
                min_x: 60,
                max_x: 80,
            },
            PixelRun {
                row: 5,
                min_x: 60,
                max_x: 80,
            },
        ]);
        let r4 = FloodStitchRegion::new(&vec![
            PixelRun {
                row: 2,
                min_x: 70,
                max_x: 80,
            },
            PixelRun {
                row: 3,
                min_x: 70,
                max_x: 80,
            },
        ]);
        match sequence_regions(vec![r1, r2, r3, r4], &None, &mut None) {
            None => assert!(false),
            Some((plan, orphans)) => {
                //assert_eq!(!plan.row_increasing, false);

                assert_eq!(orphans.len(), 0);

                assert_eq!(plan.successors.len(), 2);
                assert_eq!(plan.tag, 0);

                {
                    let plan2: &FloodStitchPlan = &plan.successors[1].clone().into_plan(true, true);
                    println!("{:?}", plan2);
                    assert_eq!(plan2.region.min_row, 2);
                    assert_eq!(plan2.tag, 3);
                    assert_eq!(plan2.region.x_spans[0].0, 70);
                    //assert_eq!(plan2.row_increasing, false);
                    assert_eq!(plan2.row0_left_to_right, true);

                    assert_eq!(plan2.successors.len(), 1);
                    let plan3 = &plan2.successors[0];
                    assert_eq!(plan3.region.min_row, 4);
                    assert_eq!(plan3.tag, 2);
                    //assert_eq!(plan3.row_increasing, false);
                }

                let plan4: &FloodStitchPlan = &plan.successors[0].clone().into_plan(true, true);
                println!("{:?}", plan4);
                assert_eq!(plan4.region.min_row, 2);
                assert_eq!(plan4.region.x_spans[0].0, 10);
                //assert_eq!(!plan4.row_increasing, false);
                assert_eq!(plan4.row0_left_to_right, true);
            }
        }
    }

    #[test]
    fn test_huge_transition_1() -> Result<(), std::io::Error> {
        use embroidery_stitcher::ThreadColor;

        let (idea, _orphans) = sequence_regions(
            vec![rect(10, 10, 20, 30), rect(20, 5, -10, 30)],
            &None,
            &mut None,
        )
        .unwrap();

        let plan = idea.into_plan(true, true);

        let pitch = 1.;
        let stitch_plan = tatami4(pitch);
        let mut point_list = Vec::new();
        plan.stitch(
            &mut point_list,
            &stitch_plan,
            pitch,
            CanyonGeometryPlus::None,
            &mut SVGCanyonDiagram::none(),
        );
        let mut es = EmbroideryStitcher::new(
            vec![ThreadColor::new(1, 0, 0, 0, "lack")],
            "/tmp/huge_transition1.csv",
        )?;
        let _ = es.set_svg("/tmp/huge_transition1.svg");

        super::super::stitch_point_iter(&mut es, point_list)?;

        Ok(())
    }

    #[test]
    fn test_huge_transition_2() -> Result<(), std::io::Error> {
        use embroidery_stitcher::ThreadColor;

        let (idea, _orphans) = sequence_regions(
            vec![rect(10, 9, 20, 30), rect(19, 5, 20, 60)],
            &None,
            &mut None,
        )
        .unwrap();

        let pitch = 1.;
        let stitch_plan = StitchFillPlan::tatami(pitch, 4.);
        let mut point_list = Vec::new();
        let plan = idea.into_plan(true, true);
        plan.stitch(
            &mut point_list,
            &stitch_plan,
            pitch,
            CanyonGeometryPlus::None,
            &mut SVGCanyonDiagram::none(),
        );
        let mut es = EmbroideryStitcher::new(
            vec![ThreadColor::new(1, 0, 0, 0, "lack")],
            "/tmp/huge_transition2.csv",
        )?;
        let _ = es.set_svg("/tmp/huge_transition2.svg");

        super::super::stitch_point_iter(&mut es, point_list)?;

        Ok(())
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

    fn plan_1() -> FloodStitchIdea {
        let region0 = FloodStitchRegion::new(&[PixelRun {
            row: 0,
            min_x: -40,
            max_x: 40,
        }]);
        let region1 = FloodStitchRegion::new(&rectangular_pixel_run(-30, -20, -10, 0));
        let region2 = FloodStitchRegion::new(&rectangular_pixel_run(-10, 0, -10, 0));
        let region3 = FloodStitchRegion::new(&rectangular_pixel_run(-20, -10, 1, 10));

        let regions = vec![region0, region1, region2, region3];
        let mut handled = vec![false; regions.len()];
        let idea = recurse_region_sequence(&regions, &mut handled, 0);

        println!("idea = {:#?}", &idea);

        assert!(!handled.iter().any(|h| !h));
        idea
    }

    #[test]
    fn test_crack_generation1() {
        let mut narrator = Narrator::none();

        let plan = plan_1().into_plan(true, true);

        assert_eq!(plan.successors.len(), 3);

        let fill_plan = tatami4(0.1);

        let cracks = plan.cracks_for_row(0, 1.1, &mut narrator);
        println!("cracks = {:?}", cracks);
        let runs = plan.cracked_runs_for_row(0, 1.1, &fill_plan, &mut narrator);
        println!("runs = {:?}", runs);

        // XXx were you going to test anything else?
    }

    #[test]
    fn test_crack_generation2() {
        let mut narrator = Narrator::none();

        let row_increasing = false;
        let plan = plan_1().into_plan(true, row_increasing);

        assert_eq!(plan.successors.len(), 3);

        let pitch = 1.0;

        let fill_plan = tatami4(pitch);

        let cracks = plan.cracks_for_row(0, pitch, &mut narrator);
        println!("cracks = {:?}", cracks);
        let runs = plan.cracked_runs_for_row(0, pitch, &fill_plan, &mut narrator);
        println!("runs = {:?}", runs);

        let node = plan.stitch_(
            &fill_plan,
            pitch,
            CanyonGeometryPlus::None,
            &mut SVGCanyonDiagram::none(),
        );

        println!("{:#?}", node);

        if let StitchTreeNode::SubRegion(_tag, subnodes) = &node {
            if true {
                let region_stitches: Vec<(usize, Option<(f32, f32)>)> =
                    debug_harvest_subregion_first_stitches(subnodes);
                println!(" first stitches of regions = {:?}", region_stitches);
            } else {
                for subnode in &subnodes.nodes {
                    let tag = if let StitchTreeNode::SubRegion(tag, _nodes) = subnode {
                        tag
                    } else {
                        continue;
                    };
                    println!(
                        "first stitch of {} = {:?}",
                        tag,
                        guess_first_non_canyon_stitch(&subnode)
                    );
                }
            }
        } else {
            assert!(false, "root stitch node was not a subregion");
        }

        let _ = dump_stitches(node);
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

        dump_stitches(tree).unwrap();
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

            let row_increasing = true;
            let confused = false
                && stitch_idea
                    .region
                    .left_to_right_for_other(true, row_increasing, &s2.region);
            let plan2 = s2.clone().into_plan(confused, row_increasing);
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

        dump_stitches(tree).unwrap();
    }
}
