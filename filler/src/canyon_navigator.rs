use crate::flood_fill::FloodStitchRegion;
use crate::flood_stitch_plan::{FloodStitchIdea, FloodStitchPlan, StitchTreeNode};
use crate::svg_diag::CanyonDiagnostic;
use crate::Narrator;
use std::cmp::{max, min};
use std::fmt::{Debug, Formatter};

/*
this module contains logic to stitch down the "middle" of flood filled regions in preparation for
"flood stitching" backwards.
The goal is that this run stitch will be buried by the subsequent flood stitching.
*/

pub struct CanyonGeometry {
    pub min_row: i32,
    pub row_count: usize,
    pub x_spans: Vec<(i32, i32)>,
    /// will the x_spans be stitched from row 0..row_count ?
    pub row_increasing: bool,
    pub row0_left_to_right: bool,
}

impl CanyonGeometry {
    pub fn from_root_region(plan: &FloodStitchPlan) -> CanyonGeometry {
        CanyonGeometry::from_single_region(
            &plan.region,
            plan.row_increasing,
            plan.row0_left_to_right,
        )
    }

    pub fn from_single_region(
        region: &FloodStitchRegion,
        row_increasing: bool,
        row0_left_to_right: bool,
    ) -> CanyonGeometry {
        CanyonGeometry {
            min_row: region.min_row,
            row_count: region.row_count,
            x_spans: region.x_spans.clone(),
            row_increasing,
            row0_left_to_right,
        }
    }

    ///
    pub fn concat(plan: &FloodStitchPlan) -> CanyonGeometry {
        let min_row = plan.region.min_row;
        let mut x_spans: Vec<(i32, i32)> = Vec::new();

        let row0_l2r = plan.row0_left_to_right;

        x_spans.append(&mut plan.region.x_spans.clone());
        if let Some(succ) = plan.successors.first() {
            Self::append_x_spans_recurse(succ, &mut x_spans);
        }
        let row_count = x_spans.len();

        CanyonGeometry {
            min_row,
            row_count,
            x_spans,
            row_increasing: plan.row_increasing,
            row0_left_to_right: row0_l2r,
        }
    }

    fn append_x_spans_recurse(idea: &FloodStitchIdea, x_spans: &mut Vec<(i32, i32)>) {
        let mut spans_copy = idea.region.x_spans.clone();
        x_spans.append(&mut spans_copy);
        if let Some(succ) = idea.successors.first() {
            Self::append_x_spans_recurse(succ, x_spans)
        }
    }

    #[allow(clippy::collapsible_if)]
    pub fn concatenated(&self, next_region: &FloodStitchRegion) -> CanyonGeometry {
        if next_region.min_row != self.min_row + self.row_count as i32 {
            println!("self = {:#?}", self);
            println!("next = {:#?}", &next_region);
            panic!(
                "concatenation incorrect; {} != {}+{}",
                next_region.min_row, self.min_row, self.row_count
            )
        }
        if self.row_increasing {
            panic!("is the world backwards?");
        }
        let row_count = self.row_count + next_region.row_count;
        let mut x_spans = self.x_spans.clone();
        x_spans.extend_from_slice(&next_region.x_spans);

        CanyonGeometry {
            min_row: self.min_row,
            row_count,
            x_spans,
            row_increasing: self.row_increasing,
            row0_left_to_right: self.row0_left_to_right,
        }
    }

    /// return a CanyonGeometry with the spans from `region` in the beginnning, and the spans from `self` at the end
    #[allow(clippy::collapsible_if)]
    pub fn preconcatenated(
        &self,
        region: &FloodStitchRegion,
        region_row_increasing: bool,
    ) -> CanyonGeometry {
        if region.min_row + region.row_count as i32 != self.min_row {
            panic!(
                "preconcatenation incorrect; {}+{} != {}",
                region.min_row, region.row_count, self.min_row
            )
        }
        if !self.row_increasing {
            panic!("is the world backwards? self.increasing={}; prev.row_increasing={}; self.min_row={}, self.row_count={}, prev.min_row={}", self.row_increasing, region_row_increasing, self.min_row, self.row_count, region.min_row);
        }
        let row_count = self.row_count + region.row_count;
        let mut x_spans = region.x_spans.clone();
        x_spans.extend_from_slice(&self.x_spans);

        CanyonGeometry {
            min_row: region.min_row,
            row_count,
            x_spans,
            row_increasing: self.row_increasing,
            row0_left_to_right: self.row0_left_to_right,
        }
    }

    pub fn row_left_to_right(&self, row: usize) -> bool {
        self.row0_left_to_right == (row % 2 == 0)
    }

    pub fn first_stitch_point<F>(&self, y_mapping: F, x_scale: f32) -> (f32, f32)
    where
        F: Fn(i32) -> f32,
    {
        let row = if self.row_increasing {
            0
        } else {
            self.row_count - 1
        };
        let left_to_right = self.row_left_to_right(row) == self.row_increasing;
        let x = if left_to_right {
            self.x_spans[row].0
        } else {
            self.x_spans[row].1
        };
        let x = x as f32 * x_scale;

        let y = y_mapping(row as i32 + self.min_row);

        //println!("first_stitch_point = {},{}; row={}", x, y, row);

        (x, y)
    }
}

impl Debug for CanyonGeometry {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        f.debug_struct("CanyonGeometry")
            .field("min_row", &self.min_row)
            .field("row_count", &self.row_count)
            .field("x_spans", &format!("{:?}", self.x_spans))
            .field("row_increasing", &self.row_increasing)
            .field("row0_left_to_right", &self.row0_left_to_right)
            .finish()
    }
}

//

#[derive(Debug, Clone)]
pub struct CanyonParams {
    pub scale_x: f32,
    pub scale_y: f32,
    pub run_quantum: f32,
}

#[derive(Debug)]
pub enum CanyonResult {
    HitCorner(f32, f32), // dxdy, y2
    HomeRun(f32, f32),   //end_x, end_y
    Jump(f32, f32),      // next_x, next_y
}

impl CanyonParams {
    /// stitches from `start_xy` to the begining of `plan` .  The stitches are appended to `point_list`
    pub fn calculate_run<D>(
        &self,
        mut start_xy: (f32, f32),
        meta: &CanyonGeometry,
        narrator: &mut Narrator,
        diag: &mut D,
    ) -> StitchTreeNode
    where
        D: CanyonDiagnostic,
    {
        //println!("{:?}", meta);
        narrator.maybe_log(|| format!("calculate_run( start={:?},", start_xy));
        narrator.maybe_log(|| format!("\t{:?},...)", &meta));

        let mut point_list = Vec::new();
        loop {
            narrator.maybe_log(|| format!("increasing? {}", meta.row_increasing));
            // this next bit is backwards, because if the region is stitched row_increasing,
            // then the canyon run to get there will be row_decreasing?
            let cr: CanyonResult = if meta.row_increasing {
                self.one_pass_decreasing(start_xy, &meta, narrator, diag)
            } else {
                self.one_pass_increasing(start_xy, &meta, narrator, diag)
            };
            narrator.maybe_log(|| format!("one_pass({}) = {:?}", meta.row_increasing, cr));
            match cr {
                CanyonResult::HitCorner(dxdy, y4) => {
                    let (x0, y0) = start_xy;
                    let max_dy = y4 - y0;
                    let (dx, dy) =
                        calc_clamped_dx_dy_for_length(self.run_quantum, dxdy, max_dy, narrator);
                    narrator.maybe_log(|| {
                        format!(
                            "dx={}; dy={}; y4={}; max_dy={}; run_quantum={}",
                            dx, dy, y4, max_dy, self.run_quantum
                        )
                    });
                    let y1 = y0 + dy;
                    let next_xy = (x0 + dx, y1);

                    diag.log_one_stitch(start_xy, next_xy);

                    narrator.maybe_log(|| format!("stitch point {:?}", next_xy));
                    point_list.push(next_xy);
                    start_xy = next_xy;
                }
                CanyonResult::HomeRun(x9, y9) => {
                    diag.log_one_stitch(start_xy, (x9, y9));

                    stitch_home_run_2(&mut point_list, start_xy, (x9, y9), self.run_quantum);
                    break;
                }
                CanyonResult::Jump(x2, y2) => {
                    let next_xy = (x2, y2);
                    diag.log_one_stitch(start_xy, next_xy);
                    narrator.maybe_log(|| format!("stitch point {:?}", next_xy));
                    point_list.push(next_xy);
                    start_xy = next_xy;
                }
            }
        }

        for i in 0..point_list.len() {
            if point_list[i].0.is_nan() {
                panic!("NaN at [{}/{}].0", i, point_list.len());
            }
            if point_list[i].1.is_nan() {
                panic!("NaN at [{}].1", i);
            }
        }

        StitchTreeNode::Canyon(point_list)
    }

    /// is start_xy.x outside the bounds of plan.x_spans[row2]
    pub fn must_be_horizontal(
        &self,
        start_xy: (f32, f32),
        plan: &CanyonGeometry,
        row2: usize,
    ) -> Option<CanyonResult> {
        let next_row = plan.x_spans[row2];
        let x1 = self.x_for_col(next_row.0);
        let x2 = self.x_for_col(next_row.1);

        let (x0, y0) = start_xy;

        if x0 < x1 {
            let x9 = (x0 + self.run_quantum).min(0.5 * (x1 + x2));
            Some(CanyonResult::Jump(x9, y0))
        } else if x0 > x2 {
            let x9 = (x0 - self.run_quantum).max(0.5 * (x1 + x2));
            Some(CanyonResult::Jump(x9, y0))
        } else {
            None
        }
    }

    #[allow(clippy::needless_return)]
    pub fn one_pass_increasing<D>(
        &self,
        start_xy: (f32, f32),
        plan: &CanyonGeometry,
        narrator: &mut Narrator,
        diag: &mut D,
    ) -> CanyonResult
    where
        D: CanyonDiagnostic,
    {
        narrator.maybe_log(|| format!("one_pass_increasing(,{:?},", start_xy));

        let (x0, y0) = start_xy;
        //println!("calculate_run(,{:?},", start_xy);
        let y_for_subrow = |row: i32| -(plan.min_row + row) as f32 * self.scale_y;

        {
            let end_y = y_for_subrow(plan.row_count as i32);
            if y0 < end_y {
                // because y coordinates flip when going from row space to embroidery space
                panic!("y0={} < end_y={}", y0, end_y);
            }
        }

        narrator.maybe_log(|| {
            format!(
                "goal is row {}; y {}",
                plan.row_count - 1,
                y_for_subrow(plan.row_count as i32 - 1)
            )
        });

        let y1 = y_for_subrow(0);
        let mut row0 = max(0, 1 + ((y1 - y0) / self.scale_y + 0.00001).floor() as i32) as usize;
        narrator.maybe_log(|| format!("row for {}-{} = ({}-1) *{}  ", y1, y0, row0, self.scale_y));
        /*println!(
            "row for {}-{} = ({}-1) *{}  ;\t <{}",
            y1, y0, row0, self.scale_y, plan.row_count
        );*/
        if row0 < plan.row_count {
            if let Some(answer) = self.must_be_horizontal(start_xy, plan, row0) {
                //println!("must be horizontal {:?}", &answer);
                return answer;
            }

            let (mut min_dxdy, mut max_dxdy) =
                match calc_dxdys(x0, y0, &plan, row0, self.scale_x, self.scale_y, diag) {
                    Ok(minmax) => minmax,
                    Err(_msg) => {
                        row0 += 1;
                        if row0 < plan.row_count {
                            calc_dxdys(x0, y0, &plan, row0, self.scale_x, self.scale_y, diag)
                                .unwrap()
                        } else {
                            let (x9, y9) = plan.first_stitch_point(
                                |row| -(row as f32 * self.scale_y),
                                self.scale_x,
                            );
                            if true {
                                return CanyonResult::HomeRun(x9, y9);
                            } else {
                                panic!("{}", _msg)
                            }
                        }
                    }
                };

            if row0 < plan.row_count {
                for i in (row0)..plan.row_count {
                    let (min, max) =
                        calc_dxdys(x0, y0, &plan, i, self.scale_x, self.scale_y, diag).unwrap();
                    narrator.maybe_log(|| format!("dx/dy in [{} .. {}]", min, max));

                    if max < min_dxdy {
                        let y2 = y_for_subrow(i as i32 - 1);
                        narrator.maybe_log(|| {
                            format!(
                                "hit corner max={}<{} ; y2={}; row={}+{}",
                                max, min_dxdy, y2, plan.min_row, i
                            )
                        });
                        return CanyonResult::HitCorner(min_dxdy, y2);
                    } else if min > max_dxdy {
                        let y2 = y_for_subrow(i as i32 - 1);
                        narrator.maybe_log(|| {
                            format!("hit corner min={}>{} ; row={}", min, max_dxdy, i)
                        });
                        return CanyonResult::HitCorner(max_dxdy, y2);
                    }

                    if min > min_dxdy {
                        min_dxdy = min;
                    }
                    if max < max_dxdy {
                        max_dxdy = max;
                    }
                }
            }

            return self.handle_tail(start_xy, plan, min_dxdy, max_dxdy);
        } else {
            let (x9, y9) =
                plan.first_stitch_point(|row| -(row as f32 * self.scale_y), self.scale_x);
            return CanyonResult::HomeRun(x9, y9);
        }
    }

    /// Find a route from start_x to the top of the region
    #[allow(clippy::needless_return)]
    pub fn one_pass_decreasing<D>(
        &self,
        start_xy: (f32, f32),
        plan: &CanyonGeometry,
        narrator: &mut Narrator,
        diag: &mut D,
    ) -> CanyonResult
    where
        D: CanyonDiagnostic,
    {
        let (x0, y0) = start_xy;
        narrator.maybe_log(|| format!("one_pass_decreasing(,{:?},", start_xy));
        let y_for_world = |row: i32| -(row as f32 * self.scale_y);
        let y_for_subrow = |row| y_for_world(plan.min_row + row);

        let y1 = y_for_subrow(0);
        let row0 = ((y1 - y0) / self.scale_y - 0.00001).ceil() as i32 - 1;
        let row0 = min(plan.row_count as i32 - 1, row0);

        narrator.maybe_log(|| format!("goal is row {}; y {}", 0, y1));

        let y1b = y_for_subrow(row0);

        narrator.maybe_log(|| format!("row for {} = {} *{} +{}", y0, row0, self.scale_y, y1));
        if row0 >= 0 && 0. != y1b - y0 {
            let row0 = row0 as usize;

            if let Some(answer) = self.must_be_horizontal(start_xy, plan, row0) {
                //println!("must be horizontal {:?}", &answer);
                return answer;
            }

            let (mut min_dxdy, mut max_dxdy) =
                calc_dxdys(x0, y0, &plan, row0, self.scale_x, self.scale_y, diag).unwrap();

            for i in (1..row0).rev() {
                let (min, max) =
                    calc_dxdys(x0, y0, &plan, i, self.scale_x, self.scale_y, diag).unwrap();

                if max < min_dxdy {
                    let y2 = y_for_subrow(i as i32);
                    narrator
                        .maybe_log(|| format!("hit corner max={}<{} ; row={}", max, min_dxdy, i));
                    return CanyonResult::HitCorner(min_dxdy, y2);
                } else if min > max_dxdy {
                    let y2 = y_for_subrow(i as i32);
                    narrator
                        .maybe_log(|| format!("hit corner min={}>{} ; row={}", min, max_dxdy, i));
                    return CanyonResult::HitCorner(max_dxdy, y2);
                }

                if min > min_dxdy {
                    min_dxdy = min;
                }
                if max < max_dxdy {
                    max_dxdy = max;
                }
            }

            return self.handle_tail(start_xy, plan, min_dxdy, max_dxdy);
        } else {
            let (x9, y9) = plan.first_stitch_point(y_for_world, self.scale_x);
            return CanyonResult::HomeRun(x9, y9);
        }
    }

    #[allow(clippy::needless_return)]
    fn handle_tail(
        &self,
        start_xy: (f32, f32),
        plan: &CanyonGeometry,
        min_dxdy: f32,
        max_dxdy: f32,
        // narrator: &mut Narrator
    ) -> CanyonResult {
        // narrator.maybe_log(||format!("handle_tail({:?},,{},{}", start_xy, min_dxdy, max_dxdy));

        let (x9, y9) =
            plan.first_stitch_point(|row| (0. - row as f32 * self.scale_y), self.scale_x);
        // narrator.maybe_log(||format!("region first_stitch_point = {},{} / canyon end", x9,y9));

        let dxdy = (x9 - start_xy.0) / (y9 - start_xy.1);
        // narrator.maybe_log(||format!("dxdy   {} <=? {} <=? {}", min_dxdy, dxdy, max_dxdy));

        if dxdy < min_dxdy {
            return CanyonResult::HitCorner(min_dxdy, y9);
        } else if dxdy > max_dxdy {
            return CanyonResult::HitCorner(max_dxdy, y9);
        } else {
            return CanyonResult::HomeRun(x9, y9);
        }
    }

    pub fn point_in_region(
        &self,
        region: &FloodStitchRegion,
        (start_x, start_y): (f32, f32),
    ) -> bool {
        let row: i32 = (-start_y / self.scale_y).round() as i32 - region.min_row;
        if 0 <= row && row < region.row_count as i32 {
            let x_span = region.x_spans[row as usize];
            if x_span.0 as f32 * self.scale_x <= start_x
                && start_x <= x_span.1 as f32 * self.scale_x
            {
                //the start_x,start_y happens inside the region
                return true;
            }
        }

        false
    }

    pub fn regions_from_point_to_plan_start_old(
        &self,
        (start_x, start_y): (f32, f32),
        orig: &FloodStitchPlan,
    ) -> Option<FloodStitchPlan> {
        //println!("regions_from_point_to_plan_start({:?}, orig", (start_x, start_y));

        fn hollow_copy(src: &FloodStitchPlan) -> FloodStitchPlan {
            //FloodStitchPlan::new(src.region.clone(), src.row0_left_to_right, src.tag)
            FloodStitchPlan {
                region: src.region.clone(),
                successors: vec![],
                predecessors: vec![],
                tag: src.tag,
                row0_left_to_right: src.row0_left_to_right,
                row_increasing: src.row_increasing,
            }
        }

        if self.point_in_region(&orig.region, (start_x, start_y)) {
            return Some(hollow_copy(orig));
        }

        for successor in orig.successors.iter() {
            if let Some(rval) =
                self.regions_from_point_to_idea_start((start_x, start_y), &successor)
            {
                let mut r2 = hollow_copy(orig);
                r2.successors.push(rval);
                return Some(r2);
            }
        }

        None
    }

    pub fn regions_from_point_to_idea_start(
        &self,
        (start_x, start_y): (f32, f32),
        orig: &FloodStitchIdea,
    ) -> Option<FloodStitchIdea> {
        //println!("regions_from_point_to_plan_start({:?}, orig", (start_x, start_y));

        fn hollow_copy(src: &FloodStitchIdea) -> FloodStitchIdea {
            //FloodStitchPlan::new(src.region.clone(), src.row0_left_to_right, src.tag)
            FloodStitchIdea {
                region: src.region.clone(),
                successors: vec![],
                predecessors: vec![],
                tag: src.tag,
            }
        }

        if self.point_in_region(&orig.region, (start_x, start_y)) {
            return Some(hollow_copy(orig));
        }

        for successor in orig.successors.iter() {
            if let Some(rval) =
                self.regions_from_point_to_idea_start((start_x, start_y), &successor)
            {
                let mut r2 = hollow_copy(orig);
                r2.successors.push(rval);
                return Some(r2);
            }
        }

        None
    }

    pub fn y_for_row(&self, row: i32) -> f32 {
        -row as f32 * self.scale_y
    }

    pub fn x_for_col(&self, col: i32) -> f32 {
        col as f32 * self.scale_x
    }

    pub fn xy_for(&self, col: i32, row: i32) -> (f32, f32) {
        (self.x_for_col(col), self.y_for_row(row))
    }
}

pub fn calculate_run<D>(
    start_xy: (f32, f32),
    scale_x: f32,
    scale_y: f32,
    plan: &CanyonGeometry,
    run_quantum: f32,
    narrator: &mut Narrator,
    diag: &mut D,
) -> StitchTreeNode
where
    D: CanyonDiagnostic,
{
    let params = CanyonParams {
        scale_x,
        scale_y,
        run_quantum,
    };

    params.calculate_run(start_xy, plan, narrator, diag)
}

fn stitch_home_run_2(
    point_list: &mut Vec<(f32, f32)>,
    (x0, y0): (f32, f32),
    (x9, y9): (f32, f32),
    run_quantum: f32,
) {
    let dx = x9 - x0;
    let dy = y9 - y0;
    let dist = (dx * dx + dy * dy).sqrt();
    let seg_count = (dist / run_quantum).ceil();

    for i in 1..(seg_count.ceil().ceil() as i32) {
        let x = x0 + dx * i as f32 / seg_count;
        let y = y0 + dy * i as f32 / seg_count;
        /*println!(
            "{},{} = {},{} + <{},{}>*{}/{}",
            x, y, x0, y0, dx, dy, i, seg_count
        );*/
        point_list.push((x, y));
    }
}

#[allow(clippy::needless_return)]
fn calc_dxdys<D>(
    x0: f32,
    y0: f32,
    region: &CanyonGeometry,
    row: usize,
    scale_x: f32,
    scale_y: f32,
    diag: &mut D,
) -> Result<(f32, f32), String>
where
    D: CanyonDiagnostic,
{
    let y1 = -(region.min_row + row as i32) as f32 * scale_y;
    let x1 = region.x_spans[row].0 as f32 * scale_x;
    let x2 = (region.x_spans[row].1) as f32 * scale_x;
    let dy = y1 - y0;

    diag.log_ray((x1, y1), (x2, y0));

    if dy == 0. {
        println!("doomed canyon run {:?}", region);
        let message = format!(
            "calc_dxdys y{} == y{} ; -({}+{})*{}",
            y1, y0, region.min_row, row, scale_y
        );
        diag.flag_doom(&message, region, row, x0, y0, x1, y1, x2);
        return Err(message);
    }
    let a_dxdy = (x1 - x0) / dy;
    //println!("{} = ({}-{})/({}-{})", a_dxdy, x1, x0, y1, y0);
    let b_dxdy = (x2 - x0) / dy;
    //println!("{} = ({}-{})/({}-{})", b_dxdy, x2, x0, y1, y0);

    //println!("from {},{} ;\trow={}; y1={};\tdx/dy in [{},{}]", x0,y0, row, y1, a_dxdy, b_dxdy);

    if a_dxdy < b_dxdy {
        Ok((a_dxdy, b_dxdy))
    } else {
        Ok((b_dxdy, a_dxdy))
    }
}

/// Returns a dx,dy tuple which will have length=`length`, unless `dy.abs()>max_dy.abs()`, in which case `dy` will be `max_dy` and `dx` will be scaled to match.
/// We use this to advance in a direction without exceeding a limit
/// # Arguments
/// * max_dy - this is actually allowed to be negative, and its "maximumness" is about its absolute value.  If it is negative, then the dy returned will be negative
#[allow(clippy::needless_return, clippy::collapsible_else_if)]
fn calc_clamped_dx_dy_for_length(
    length: f32,
    dxdy: f32,
    max_dy: f32,
    narrator: &mut Narrator,
) -> (f32, f32) {
    let (dx, dy) = calc_dx_dy_for_length(length, dxdy);

    if max_dy < 0.0 {
        narrator.maybe_log(|| format!("raw dx={}, dy={}, max_dy={}", dx, dy, max_dy));
        if dy.abs() > max_dy.abs() {
            let dy2 = max_dy;
            let dx = dx * dy2 / dy;
            return (dx, dy2);
        } else {
            return (-dx, -dy);
        }
    } else {
        if dy.abs() > max_dy.abs() {
            let dy2 = max_dy;
            let dx = dx * dy2 / dy;
            return (dx, dy2);
        } else {
            return (dx, dy);
        }
    }
}

fn calc_dx_dy_for_length(length: f32, dxdy: f32) -> (f32, f32) {
    let hypot = (1. + dxdy * dxdy).sqrt();
    let dx = length * dxdy / hypot;
    let dy = length / hypot;
    (dx, dy)
}

//

//

#[derive(Debug)]
pub enum CanyonGeometryPlus {
    /// no canyon geometry
    None,
    /// a start point (the last point stitched before entering the canyon)
    Start((f32, f32)),
    /// a start point, plus some geometry from chained previous regions
    Complex((f32, f32), CanyonGeometry),
}

impl CanyonGeometryPlus {
    pub fn simple_summary(&self) -> String {
        match &self {
            CanyonGeometryPlus::Complex(start_xy, geom) => format!(
                "canyon_pre : {:?} ; rows {}+{} = {}",
                start_xy,
                geom.min_row,
                geom.row_count,
                geom.min_row + geom.row_count as i32
            ),
            CanyonGeometryPlus::Start(start_xy) => format!("canyon_pre : {:?} ", start_xy),
            CanyonGeometryPlus::None => "no canyon_pre".to_string(),
        }
    }

    pub fn is_some(&self) -> bool {
        match &self {
            CanyonGeometryPlus::Complex(_, _) => true,
            CanyonGeometryPlus::Start(_) => true,
            CanyonGeometryPlus::None => false,
        }
    }

    pub fn take(&mut self) -> CanyonGeometryPlus {
        std::mem::replace(self, CanyonGeometryPlus::None)
    }

    pub fn or(self, xy: (f32, f32)) -> CanyonGeometryPlus {
        if let CanyonGeometryPlus::None = self {
            CanyonGeometryPlus::Start(xy)
        } else {
            self
        }
    }

    /// return a CanyonGeometryPlus with `region` at the start (lesser row/y) and geometry from `self` at the end (greater row/y)
    /// `row_increasing` should be true.  The resulting canyon will be stitched from greater Y to lesser Y.
    pub fn combine_canyon_prelude_forward(
        self,
        narrator: &mut Narrator,
        region: &FloodStitchRegion,
        row_increasing: bool,
        row0_left_to_right: bool,
    ) -> CanyonGeometryPlus {
        match self {
            CanyonGeometryPlus::None => {
                narrator.maybe_log_str("no canyon_pre");
                CanyonGeometryPlus::None
            }
            CanyonGeometryPlus::Start(xy) => {
                narrator.maybe_log(|| {
                    format!(
                        "canyon_pre := ({:?}, from_single_region({:#?}, {}, {})",
                        xy, region, row_increasing, row0_left_to_right
                    )
                });
                CanyonGeometryPlus::Complex(
                    xy,
                    CanyonGeometry::from_single_region(&region, row_increasing, row0_left_to_right),
                )
            }
            CanyonGeometryPlus::Complex(start_xy, canyon_pre) => {
                narrator.maybe_log(|| format!("canyon_pre is {:#?}", canyon_pre));
                narrator.maybe_log(|| {
                    format!(
                        "canyon_pre := ({:?}, canyon_pre.preconcatenated({:#?}, {}) )",
                        start_xy, region, row_increasing
                    )
                });

                CanyonGeometryPlus::Complex(
                    start_xy,
                    canyon_pre.preconcatenated(&region, row_increasing),
                )
            }
        }
    }

    pub fn combine_canyon_prelude_backward(
        self,
        narrator: &mut Narrator,
        region: &FloodStitchRegion,
        row_increasing: bool,
        row0_left_to_right: bool,
    ) -> CanyonGeometryPlus {
        match self {
            CanyonGeometryPlus::None => {
                narrator.maybe_log_str("no canyon_pre");
                CanyonGeometryPlus::None
            }
            CanyonGeometryPlus::Start(xy) => {
                narrator.maybe_log(|| {
                    format!(
                        "canyon_pre := ({:?}, from_single_region({:#?}, {}, {})",
                        xy, region, row_increasing, row0_left_to_right
                    )
                });
                CanyonGeometryPlus::Complex(
                    xy,
                    CanyonGeometry::from_single_region(&region, row_increasing, row0_left_to_right),
                )
            }
            CanyonGeometryPlus::Complex(start_xy, canyon_pre) => {
                narrator.maybe_log(|| format!("canyon_pre is {:#?}", canyon_pre));
                narrator.maybe_log(|| {
                    format!(
                        "canyon_pre := ({:?}, canyon_pre.concatenated({:#?}) )",
                        start_xy, region
                    )
                });

                CanyonGeometryPlus::Complex(start_xy, canyon_pre.concatenated(region))
            }
        }
    }
}

// a structure representing a canyon run leading to a stitch region
pub struct CanyonPrelude {
    x_scale: f32,
    y_scale: f32,
    pub canyon_pre: CanyonGeometryPlus,
}

impl CanyonPrelude {
    pub fn new(x_scale: f32, y_scale: f32, canyon_pre: CanyonGeometryPlus) -> CanyonPrelude {
        CanyonPrelude {
            x_scale,
            y_scale,
            canyon_pre,
        }
    }

    pub fn maybe_consume_canyon_pre<D>(
        &mut self,
        narrator: &mut Narrator,
        diag: &mut D,
        debug_next_point: Option<&(f32, f32)>,
    ) -> Option<StitchTreeNode>
    where
        D: CanyonDiagnostic,
    {
        if let CanyonGeometryPlus::Complex(cursor_xy, canyon_geometry) = self.canyon_pre.take() {
            let tree = {
                //let mut narrator2 = Narrator::chain("CYN:\t", narrator);
                calculate_run(
                    cursor_xy,
                    self.x_scale,
                    self.y_scale,
                    &canyon_geometry,
                    3.,
                    &mut Narrator::chain("CYN:\t", narrator),
                    diag,
                )
            };
            let count = tree.count_points();
            narrator.maybe_log(|| {
                format!(
                "canyon run; starts {:?}, ends {:?}, added {} stitches, resume stitching at {:?}",
                cursor_xy,
                tree.last_point(), // XXX fix this
                count,
                debug_next_point
            )
            });
            Some(tree)
        } else {
            None
        }
    }

    pub fn incompatible(&self, plan: &FloodStitchPlan) -> bool {
        if let CanyonGeometryPlus::Complex(_, geom) = &self.canyon_pre {
            if geom.row_increasing != plan.row_increasing {
                return true;
            }
            // println!("geom.row_increasing = {}; geom.rows {}+{}; plan.rows {}+{}", geom.row_increasing, geom.min_row, geom.row_count, plan.region.min_row, plan.region.row_count);
            if geom.row_increasing {
                let y1 = geom.min_row + geom.row_count as i32;
                // println!("{} == {}", plan.region.min_row, y1);
                plan.region.min_row != y1
            } else {
                let y1 = plan.region.min_row + plan.region.row_count as i32;
                geom.min_row != y1
            }
        } else {
            false
        }
    }
}

//

#[cfg(test)]
mod test {
    use crate::canyon_navigator::{
        calc_clamped_dx_dy_for_length, calculate_run, CanyonGeometry, CanyonGeometryPlus,
        CanyonParams, CanyonPrelude,
    };
    use crate::flood_fill::FloodStitchRegion;
    use crate::flood_stitch_plan::{FloodStitchIdea, StitchTreeNode};
    use crate::svg_diag::SVGCanyonDiagram;
    use crate::tests::rectangular_pixel_run;
    use crate::Narrator;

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
}
