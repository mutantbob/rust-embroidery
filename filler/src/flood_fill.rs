use super::BoolImage;
use crate::optimize::left_to_right_for_row;
use crate::pixel_run::{find_horiz_runs_bw, PixelRun, SearchDirection};
use crate::svg_diag::SVGRegionDebug;
use std::cmp::{max, min};
use std::convert::TryFrom;
use std::fmt::{Debug, Formatter};

//

#[derive(Clone)]
#[must_use]
pub struct FloodStitchRegion {
    pub min_row: i32,
    pub row_count: usize,
    /// these spans are inclusive, so `max_x = x_spans[i].1` is included in the region
    pub x_spans: Vec<(i32, i32)>,
}

impl FloodStitchRegion {
    /// the row coordinates in the runs argument are assumed to be monotonically increasing by 1.
    /// To provide otherwise is garbage.
    /// # Panics
    ///
    /// if scalar value conversions malfunction
    pub fn new(runs: &[PixelRun]) -> FloodStitchRegion {
        let row1 = runs[0].row;
        let row2 = runs[runs.len() - 1].row;
        let mut x_spans: Vec<(i32, i32)> = runs.iter().map(|run| (run.min_x, run.max_x)).collect();

        let (min_row, row_count) = if row1 < row2 {
            (row1, row2 - row1 + 1)
        } else {
            x_spans.reverse();
            (row2, row1 - row2 + 1)
        };

        FloodStitchRegion {
            min_row,
            row_count: usize::try_from(row_count).expect("wrap"),
            x_spans,
        }
    }

    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn debug_diagram_middle(&self) -> (f32, f32) {
        let q = self.x_spans[self.row_count / 2];

        (
            (q.0 + q.1) as f32 / 2.0,
            self.min_row as f32 + self.row_count as f32 / 2.0,
        )
    }

    /// This seems to only be used in a malfunctioning unit test, and this module is old.
    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[must_use]
    #[deprecated]
    pub fn left_to_right_for_other(
        &self,
        my_row0_l2r: bool,
        row_increasing: bool,
        other: &FloodStitchRegion,
    ) -> bool {
        left_to_right_for_row(
            usize::try_from(self.min_row - other.min_row).expect("wrap"),
            row_increasing,
            my_row0_l2r,
        )
    }
}

impl Debug for FloodStitchRegion {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        let x_spans_str = format!("vec!{:?}", self.x_spans);
        f.debug_struct("FloodStitchRegion")
            .field("min_row", &self.min_row)
            .field("row_count", &self.row_count)
            .field("x_spans", &RawDebugString::new(x_spans_str))
            .finish()
    }
}

//

#[must_use]
pub struct RawDebugString {
    pub value: String,
}

impl RawDebugString {
    pub fn new(value: String) -> Self {
        Self { value }
    }
}

impl Debug for RawDebugString {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        f.write_str(&self.value)
    }
}

//

#[must_use]
pub struct RegionAssembler {
    horiz_runs: Vec<PixelRun>,
    //consumed: Vec<bool>,
}

impl RegionAssembler {
    pub fn new(hr: Vec<PixelRun>) -> RegionAssembler {
        //let consumed = vec![false; hr.len()];
        RegionAssembler {
            horiz_runs: hr,
            //consumed: consumed,
        }
    }

    #[must_use]
    pub fn assemble_regions(hr: Vec<PixelRun>) -> Vec<FloodStitchRegion> {
        //println!("assemble_regions({:?})", &hr);
        let rval = RegionAssembler::new(hr).assemble_regions_(&None);
        log::debug!("assemble_regions() = {:?}", &rval);
        rval
    }

    #[must_use]
    pub fn assemble_regions_(mut self, scale_info: &Option<ScaleInfo>) -> Vec<FloodStitchRegion> {
        let idx0 = match self.index_of_first_run() {
            None => return vec![],
            Some(idx) => idx,
        };

        let mut curr = self.horiz_runs.remove(idx0);
        //println!("first run : {:?}", curr);

        let mut accum = Vec::new();
        let mut rval = Vec::new();

        while !self.horiz_runs.is_empty() {
            let connected_above: Vec<usize> =
                self.connected_runs(&curr, SearchDirection::RowDecreasing);
            let connected: Vec<usize> = self.connected_runs(&curr, SearchDirection::RowIncreasing);
            if !(connected_above.is_empty()) {
                // splits above means the curr can't be part of the accumulating region
                rval.push(accum);

                accum = Vec::new();
            }
            accum.push(curr);
            // let's check what will happen after
            if connected.is_empty() {
                // nothing below.  This run is alone and we should push it onto rval and start over
                rval.push(accum);

                accum = Vec::new();
                curr = match self.index_of_first_run() {
                    None => break,
                    Some(idx) => self.horiz_runs.remove(idx),
                }
            } else if connected.len() == 1 {
                curr = self.horiz_runs.remove(connected[0]);
            } else {
                // multiple below.
                rval.push(accum);

                accum = Vec::new();
                curr = match self.index_of_first_run() {
                    None => break,
                    Some(idx) => self.horiz_runs.remove(idx),
                }
            }
        }

        accum.push(curr);
        if !accum.is_empty() {
            rval.push(accum);
        }

        let rval: Vec<FloodStitchRegion> = rval.iter().map(|r| FloodStitchRegion::new(r)).collect();

        if true {
            let _ = SVGRegionDebug::dump_regions(&rval, "/tmp/regions.svg", scale_info);
        }

        rval
    }

    #[must_use]
    pub fn index_of_first_run(&self) -> Option<usize> {
        if self.horiz_runs.is_empty() {
            return None;
        }

        let mut rval = 0;

        for i in 1..self.horiz_runs.len() {
            if self.horiz_runs[i].row < self.horiz_runs[rval].row {
                rval = i;
            }
        }

        Some(rval)
    }

    #[must_use]
    pub fn connected_runs(&self, base: &PixelRun, dir: SearchDirection) -> Vec<usize> {
        let mut rval = Vec::new();
        let y = match dir {
            SearchDirection::RowIncreasing => base.row + 1,
            SearchDirection::RowDecreasing => base.row - 1,
        };
        for i in 0..self.horiz_runs.len() {
            let hr1 = &self.horiz_runs[i];

            if hr1.row == y && max(base.min_x, hr1.min_x) <= min(base.max_x, hr1.max_x) {
                rval.push(i);
            }
        }

        rval
    }
}

//

//
//

#[allow(non_snake_case)]
#[must_use]
pub fn L2(dx: f32, dy: f32) -> f32 {
    (dx * dx + dy * dy).sqrt()
}

#[must_use]
pub fn lerp(x1: f32, t: f32, x2: f32) -> f32 {
    (1. - t) * x1 + t * x2
}

//

/// convert `img` into a bunch of `FloodStitchRegion`s which are characterized by the fact that
/// they have horizontal pixel rows that are unbroken and are touching other rows in the same `FloodStitchRegion`.
///  If a row is broken, then each piece must belong to a different `FloodStitchRegion`.
/// `color` designates what color pixel represents stitchable area.
/// Only the first connected pixel set will be returned.  Other pixel sets will be ignored.
#[must_use]
pub fn regionize_bw(img: &BoolImage) -> Vec<FloodStitchRegion> {
    let runs = find_horiz_runs_bw(img);
    if false {
        //for runs in &multi {
        println!("horiz_runs {{");
        for run in &runs {
            println!("    {run:?}",);
        }
        println!("}}");
        //}
    }

    match SVGRegionDebug::dump_strips(&runs, "/tmp/runs.svg") {
        Ok(()) => {}
        Err(e) => println!("disappointment {e}",),
    }

    RegionAssembler::assemble_regions(runs)
}

//

//

pub struct ScaleInfo {
    pub x: f32,
    pub y: f32,
}

impl ScaleInfo {
    #[must_use]
    pub fn x_func_for(scale_info: &Option<ScaleInfo>) -> Box<dyn Fn(f32) -> f32> {
        match scale_info {
            None => Box::new(|x| x),
            Some(si) => {
                let xs = si.x;
                Box::new(move |x| x * xs)
            }
        }
    }
}

//

#[cfg(test)]
pub mod test {
    use super::*;
    use crate::cracked_row::CrackDirection;
    use crate::flood_stitch_plan::FloodStitchIdea;
    use crate::flood_stitch_plan::StitchTreeNode;
    use crate::pixel_run::PixelRun;
    use crate::StitchFillPlan;
    use embroidery_stitcher::{EmbroideryStitcher, StitchSink};

    pub fn rectangular_pixel_run(x1: i32, x2: i32, y1: i32, y2: i32) -> Vec<PixelRun> {
        (y1..y2)
            .map(|y| PixelRun {
                row: y,
                min_x: x1,
                max_x: x2,
            })
            .collect()
    }

    pub fn dump_stitches(node: StitchTreeNode) -> Result<(), std::io::Error> {
        use embroidery_stitcher::ThreadColor;

        let mut es = EmbroideryStitcher::new(
            vec![ThreadColor::new(1, 0, 0, 255, "blue")],
            "/tmp/fftest.csv",
        )?;
        let _ = es.set_svg_auto();

        es.stitch_multi_iter(node, false)
    }

    fn crack_region_1() -> FloodStitchRegion {
        FloodStitchRegion::new(&[
            PixelRun {
                row: 6,
                min_x: 24,
                max_x: 50,
            },
            PixelRun {
                row: 7,
                min_x: 20,
                max_x: 52,
            },
        ])
    }

    pub fn tatami4(pitch: f32) -> StitchFillPlan {
        StitchFillPlan::tatami(pitch, 4.)
    }

    #[test]
    fn test_crack_direction_1() {
        let r1 = crack_region_1();
        let fsp = FloodStitchIdea::new(r1, vec![], vec![], 0).into_plan(true, false);

        let crack = fsp.crack_top(|x| x as f32);

        assert_eq!(crack.0, 24.);
        assert_eq!(crack.1, CrackDirection::OrGreater);
    }

    #[test]
    fn test_crack_direction_2() {
        let r1 = crack_region_1();
        let fsp = FloodStitchIdea::new(r1, vec![], vec![], 0).into_plan(true, true);

        let crack = fsp.crack(|x| x, fsp.region.row_count - 1);
        assert_eq!(crack.0, 20);
        assert_eq!(crack.1, CrackDirection::OrGreater);
    }

    #[test]
    fn test_crack_direction_3() {
        let r1 = crack_region_1();
        let fsp = FloodStitchIdea::new(r1, vec![], vec![], 0).into_plan(true, false);

        let mut points: Vec<(f32, f32)> = Vec::new();
        fsp.stitch_a_row(0, &tatami4(1.0), 1.0, &mut points);
        println!("{:?}", points);
        assert_eq!(points.last().unwrap().0, 24.0);

        let crack = fsp.crack(|x| x, 0);
        assert_eq!(crack.0, 24);
        assert_eq!(crack.1, CrackDirection::OrGreater);
    }
}
