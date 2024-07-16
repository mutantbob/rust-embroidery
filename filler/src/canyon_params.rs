use crate::canyon_navigator::CanyonResult;
use crate::canyon_navigator::{calc_clamped_dx_dy_for_length, calc_dxdys};
use crate::flood_fill::FloodStitchRegion;
use crate::flood_stitch_plan::FloodStitchIdea;
use crate::svg_diag::CanyonDiagnostic;
use crate::CanyonGeometry;
use crate::FloodStitchPlan;
use crate::Narrator;
use crate::StitchTreeNode;
use std::cmp::{max, min};
use std::convert::TryFrom;

#[derive(Debug, Clone)]
pub struct CanyonParams {
    pub scale_x: f32,
    pub scale_y: f32,
    pub run_quantum: f32,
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
        narrator.maybe_log(|| format!("calculate_run({self:?}, start={start_xy:?},",));
        narrator.maybe_log(|| format!("\t{:?},...)", &meta));

        let mut point_list = Vec::new();
        loop {
            narrator.maybe_log(|| format!("increasing? {}", meta.row_increasing));
            // this next bit is backwards, because if the region is stitched row_increasing,
            // then the canyon run to get there will be row_decreasing?
            let cr: CanyonResult = if meta.row_increasing {
                self.one_pass_decreasing(start_xy, meta, narrator, diag)
            } else {
                self.one_pass_increasing(start_xy, meta, narrator, diag)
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

                    narrator.maybe_log(|| format!("stitch point {next_xy:?}",));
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
                    narrator.maybe_log(|| format!("stitch point {next_xy:?}",));
                    point_list.push(next_xy);
                    start_xy = next_xy;
                }
            }
        }

        Self::explode_if_nan(&point_list);

        StitchTreeNode::Canyon(point_list)
    }

    fn explode_if_nan<'a>(point_list: impl IntoIterator<Item = &'a (f32, f32)>) {
        for (i, point) in point_list.into_iter().enumerate() {
            assert!(!point.0.is_nan(), "NaN at [{}].0", i);

            assert!(!point.1.is_nan(), "NaN at [{}].1", i);
        }
    }

    /// is `start_xy.x` outside the bounds of `plan.x_spans[row2]`
    pub fn must_be_horizontal(
        &self,
        start_xy: (f32, f32),
        plan: &CanyonGeometry,
        row2: usize,
        narrator: &mut Narrator,
    ) -> Option<CanyonResult> {
        let next_row = plan.x_spans[row2];
        let x1 = self.x_for_col(next_row.0);
        let x2 = self.x_for_col(next_row.1 + 1);

        let (x0, y0) = start_xy;

        narrator.maybe_log(|| {
            format!(
                "must be horizontal? (,{start_xy:?}, , {row2}) ; {x0}, {next_row:?} ->({x1}, {x2})",
            )
        });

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

    /// # Panics
    ///
    /// if scalar value conversions malfunction.
    /// Or if our algorithms malfunction.
    #[allow(clippy::cast_possible_truncation)]
    #[allow(clippy::cast_sign_loss)]
    #[allow(clippy::cast_precision_loss)]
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
        narrator.maybe_log(|| format!("one_pass_increasing(,{start_xy:?},",));

        let (x0, y0) = start_xy;
        //println!("calculate_run(,{:?},", start_xy);
        let y_for_subrow = |row: i32| -(plan.min_row + row) as f32 * self.scale_y;

        {
            let end_y = y_for_subrow(i32::try_from(plan.row_count).expect("wrap"));
            assert!(
                y0 >= end_y,
                // because y coordinates flip when going from row space to embroidery space
                "y0={} < end_y={}",
                y0,
                end_y
            );
        }

        let final_row = i32::try_from(plan.row_count).expect("wrap") - 1;
        narrator.maybe_log(|| {
            format!(
                "goal is row {}; y {}",
                plan.row_count - 1,
                y_for_subrow(final_row)
            )
        });

        let y1 = y_for_subrow(0);
        let mut row0 = max(0, 1 + ((y1 - y0) / self.scale_y + 0.00001).floor() as i32) as usize;
        narrator.maybe_log(|| {
            format!(
                "row for {}-{} = ({}-1) *{}  ;\t <{}",
                y1, y0, row0, self.scale_y, plan.row_count
            )
        });
        let goal_y = y_for_subrow(final_row);
        narrator.maybe_log(|| format!("row0={}; plan.row_count={}", row0, plan.row_count));
        narrator.maybe_log(|| format!("goal_y-y0 = {}-{} = {}", goal_y, y0, (goal_y - y0)));
        if row0 < plan.row_count && 0. != goal_y - y0 {
            if let Some(answer) = self.must_be_horizontal(start_xy, plan, row0, narrator) {
                narrator.maybe_log(|| format!("must be horizontal {:?}", &answer));
                return answer;
            }

            narrator.maybe_log(|| "pants".into());

            let (mut min_dxdy, mut max_dxdy) = match calc_dxdys(
                x0,
                y0,
                plan,
                row0,
                self.scale_x,
                self.scale_y,
                diag,
                narrator,
            ) {
                Ok(minmax) => minmax,
                Err(msg) => {
                    row0 += 1;
                    if row0 < plan.row_count {
                        calc_dxdys(
                            x0,
                            y0,
                            plan,
                            row0,
                            self.scale_x,
                            self.scale_y,
                            diag,
                            narrator,
                        )
                        .unwrap()
                    } else {
                        let (x9, y9) =
                            plan.first_stitch_point(|row| self.y_for_row(row), self.scale_x);
                        if true {
                            return CanyonResult::HomeRun(x9, y9);
                        }
                        panic!("{}", msg);
                    }
                }
            };

            if row0 < plan.row_count {
                for i in (row0)..plan.row_count {
                    let (min, max) =
                        calc_dxdys(x0, y0, plan, i, self.scale_x, self.scale_y, diag, narrator)
                            .unwrap();
                    narrator.maybe_log(|| format!("dx/dy in [{min} .. {max}]",));

                    if max < min_dxdy {
                        let y2 = y_for_subrow(i32::try_from(i).expect("wrap") - 1);
                        narrator.maybe_log(|| {
                            format!(
                                "hit corner max={max}<{min_dxdy} ; y2={y2}; row={}+{i}",
                                plan.min_row,
                            )
                        });
                        return CanyonResult::HitCorner(min_dxdy, y2);
                    } else if min > max_dxdy {
                        let y2 = y_for_subrow(i32::try_from(i).expect("wrap") - 1);
                        narrator
                            .maybe_log(|| format!("hit corner min={min}>{max_dxdy} ; row={i}",));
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

            narrator.maybe_log(|| format!("handle_tail({start_xy:?}, , {min_dxdy}, {max_dxdy})",));
            self.handle_tail(start_xy, plan, min_dxdy, max_dxdy, narrator)
        } else {
            let (x9, y9) = plan.first_stitch_point(|row| self.y_for_row(row), self.scale_x);
            CanyonResult::HomeRun(x9, y9)
        }
    }

    /// Find a route from `start_x` to the top of the region
    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[allow(clippy::cast_possible_truncation)]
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
        narrator.maybe_log(|| format!("one_pass_decreasing(,{start_xy:?},",));
        let y_for_world = |row: i32| self.y_for_row(row);
        let y_for_subrow = |row| y_for_world(plan.min_row + row);

        let y1 = y_for_subrow(0);
        let row0 = ((y1 - y0) / self.scale_y - 0.00001).ceil() as i32 - 1;
        let row0 = min(i32::try_from(plan.row_count).expect("wrap") - 1, row0);

        narrator.maybe_log(|| format!("goal is row {}; y {}", 0, y1));

        let y1b = y_for_subrow(row0);

        narrator.maybe_log(|| format!("row for {} = {} *{} +{}", y0, row0, self.scale_y, y1));
        if row0 >= 0 && 0. != y1b - y0 {
            let row0 = usize::try_from(row0).expect("wrap");

            if let Some(answer) = self.must_be_horizontal(start_xy, plan, row0, narrator) {
                //println!("must be horizontal {:?}", &answer);
                return answer;
            }

            let (mut min_dxdy, mut max_dxdy) = calc_dxdys(
                x0,
                y0,
                plan,
                row0,
                self.scale_x,
                self.scale_y,
                diag,
                narrator,
            )
            .unwrap();

            for i in (1..row0).rev() {
                let (min, max) =
                    calc_dxdys(x0, y0, plan, i, self.scale_x, self.scale_y, diag, narrator)
                        .unwrap();

                if max < min_dxdy {
                    let y2 = y_for_subrow(i32::try_from(i).expect("wrap"));
                    narrator.maybe_log(|| format!("hit corner max={max}<{min_dxdy} ; row={i}"));
                    return CanyonResult::HitCorner(min_dxdy, y2);
                } else if min > max_dxdy {
                    let y2 = y_for_subrow(i32::try_from(i).expect("wrap"));
                    narrator.maybe_log(|| format!("hit corner min={min}>{max_dxdy} ; row={i}"));
                    return CanyonResult::HitCorner(max_dxdy, y2);
                }

                if min > min_dxdy {
                    min_dxdy = min;
                }
                if max < max_dxdy {
                    max_dxdy = max;
                }
            }

            self.handle_tail(start_xy, plan, min_dxdy, max_dxdy, narrator)
        } else {
            let (x9, y9) = plan.first_stitch_point(y_for_world, self.scale_x);
            CanyonResult::HomeRun(x9, y9)
        }
    }

    fn handle_tail(
        &self,
        start_xy: (f32, f32),
        plan: &CanyonGeometry,
        min_dxdy: f32,
        max_dxdy: f32,
        narrator: &mut Narrator,
    ) -> CanyonResult {
        // narrator.maybe_log(||format!("handle_tail({:?},,{},{}", start_xy, min_dxdy, max_dxdy));

        let (x9, y9) = plan.first_stitch_point(|row| self.y_for_row(row), self.scale_x);
        narrator.maybe_log(|| format!("region first_stitch_point = {x9},{y9} / canyon end",));

        let dxdy = (x9 - start_xy.0) / (y9 - start_xy.1);
        narrator.maybe_log(|| format!("dxdy   {min_dxdy} <=? {dxdy} <=? {max_dxdy}",));

        if dxdy < min_dxdy {
            CanyonResult::HitCorner(min_dxdy, y9)
        } else if dxdy > max_dxdy {
            CanyonResult::HitCorner(max_dxdy, y9)
        } else {
            CanyonResult::HomeRun(x9, y9)
        }
    }

    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[allow(clippy::cast_possible_truncation)]
    #[must_use]
    pub fn point_in_region(
        &self,
        region: &FloodStitchRegion,
        (start_x, start_y): (f32, f32),
    ) -> bool {
        let row: i32 = (-start_y / self.scale_y).round() as i32 - region.min_row;
        if 0 <= row && row < i32::try_from(region.row_count).expect("wrap") {
            let x_span = region.x_spans[usize::try_from(row).expect("wrap")];
            if self.x_for_col(x_span.0) <= start_x && start_x <= self.x_for_col(x_span.1) {
                //the start_x,start_y happens inside the region
                return true;
            }
        }

        false
    }

    #[must_use]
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

        for successor in &orig.successors {
            if let Some(rval) = self.regions_from_point_to_idea_start((start_x, start_y), successor)
            {
                let mut r2 = hollow_copy(orig);
                r2.successors.push(rval);
                return Some(r2);
            }
        }

        None
    }

    #[must_use]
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

        for successor in &orig.successors {
            if let Some(rval) = self.regions_from_point_to_idea_start((start_x, start_y), successor)
            {
                let mut r2 = hollow_copy(orig);
                r2.successors.push(rval);
                return Some(r2);
            }
        }

        None
    }

    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn y_for_row(&self, row: i32) -> f32 {
        -row as f32 * self.scale_y
    }

    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn x_for_col(&self, col: i32) -> f32 {
        col as f32 * self.scale_x
    }

    #[must_use]
    pub fn xy_for(&self, col: i32, row: i32) -> (f32, f32) {
        (self.x_for_col(col), self.y_for_row(row))
    }
}

#[allow(clippy::cast_precision_loss)]
#[allow(clippy::cast_possible_truncation)]
pub fn stitch_home_run_2(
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
