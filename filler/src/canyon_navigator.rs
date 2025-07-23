use crate::canyon_params::CanyonParams;
use crate::flood_fill::{FloodStitchRegion, RawDebugString};
use crate::flood_stitch_plan::{FloodStitchIdea, FloodStitchPlan, StitchTreeNode};
use crate::optimize::left_to_right_for_row;
use crate::svg_diag::CanyonDiagnostic;
use crate::Narrator;
use std::convert::TryFrom;
use std::fmt::{Debug, Formatter};

/*
this module contains logic to stitch down the "middle" of flood filled regions in preparation for
"flood stitching" backwards.
The goal is that this run stitch will be buried by the subsequent flood stitching.
*/

#[must_use]
pub struct CanyonGeometry {
    pub min_row: i32,
    pub row_count: usize,
    pub x_spans: Vec<(i32, i32)>,
    /// will the `x_spans` be stitched from row `0..row_count` instead of backwards ?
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
            Self::append_x_spans_recurse(succ, x_spans);
        }
    }

    /// return a `CanyonGeometry` with the spans from `self` at the beginning, and spans from `region` at the end
    /// # Panics
    ///
    /// if the `next_region` does not have the right geometry to be concatenated.
    /// if scalar value conversions malfunction
    pub fn concatenated(
        &self,
        next_region: &FloodStitchRegion,
        row_increasing: bool,
        row0_left_to_right: bool,
    ) -> CanyonGeometry {
        if next_region.min_row != self.min_row + i32::try_from(self.row_count).expect("wrap") {
            println!("self = {self:#?}",);
            println!("next = {:#?}", &next_region);
            panic!(
                "concatenation incorrect; {} != {}+{}",
                next_region.min_row, self.min_row, self.row_count
            )
        }
        if row_increasing {
            println!("self = {:#?}; row_increasing {}", self, self.row_increasing);
            println!("next = {:#?}", &next_region);
            panic!("is the world backwards?");
        }
        /*if self.row_increasing != row_increasing {
            panic!("am I crazy?");
        }*/
        let row_count = self.row_count + next_region.row_count;
        let mut x_spans = self.x_spans.clone();
        x_spans.extend_from_slice(&next_region.x_spans);

        let flip = (self.row_count % 2) != 0;
        CanyonGeometry {
            min_row: self.min_row,
            row_count,
            x_spans,
            row_increasing,
            row0_left_to_right: flip != row0_left_to_right,
        }
    }

    /// return a `CanyonGeometry` with the spans from `region` in the beginnning, and the spans from `self` at the end
    /// # Panics
    /// if the two regions aren't adjacent.
    /// if the two regions are oriented incorrectly.
    #[allow(clippy::collapsible_if)]
    pub fn preconcatenated(
        &self,
        region: &FloodStitchRegion,
        region_row_increasing: bool,
        row0_left_to_right: bool,
    ) -> CanyonGeometry {
        if region.min_row + i32::try_from(region.row_count).expect("wrap") != self.min_row {
            println!("self {self:#?}\nregion{region:#?}",);
            panic!(
                "preconcatenation incorrect; {}+{} != {}",
                region.min_row, region.row_count, self.min_row
            )
        }
        assert!(region_row_increasing ,
            "is the world backwards? self.increasing={}; prev.row_increasing={}; self.min_row={}, self.row_count={}, prev.min_row={}", self.row_increasing, region_row_increasing, self.min_row, self.row_count, region.min_row);

        assert!(self.row_increasing == region_row_increasing, "am I crazy?");

        let row_count = self.row_count + region.row_count;
        let mut x_spans = region.x_spans.clone();
        x_spans.extend_from_slice(&self.x_spans);

        CanyonGeometry {
            min_row: region.min_row,
            row_count,
            x_spans,
            row_increasing: region_row_increasing,
            row0_left_to_right,
        }
    }

    #[must_use]
    pub fn row_left_to_right(&self, row: usize) -> bool {
        left_to_right_for_row(row, self.row_increasing, self.row0_left_to_right)
    }

    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn first_stitch_point<F>(&self, y_mapping: F, x_scale: f32) -> (f32, f32)
    where
        F: Fn(i32) -> f32,
    {
        let row = if self.row_increasing {
            0
        } else {
            self.row_count - 1
        };
        let left_to_right = self.row_left_to_right(row);
        let x = if left_to_right {
            self.x_spans[row].0
        } else {
            self.x_spans[row].1 + 1
        };
        let x = x as f32 * x_scale;

        let y = y_mapping(i32::try_from(row).expect("wrap") + self.min_row);

        //println!("first_stitch_point = {},{}; row={}", x, y, row);

        (x, y)
    }
}

impl Debug for CanyonGeometry {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        f.debug_struct("CanyonGeometry")
            .field("min_row", &self.min_row)
            .field("row_count", &self.row_count)
            .field(
                "x_spans",
                &RawDebugString::new(format!("vec!{:?}", self.x_spans)),
            )
            .field("row_increasing", &self.row_increasing)
            .field("row0_left_to_right", &self.row0_left_to_right)
            .finish()
    }
}

//

#[derive(Debug)]
pub enum CanyonResult {
    HitCorner(f32, f32), // dxdy, y2
    HomeRun(f32, f32),   //end_x, end_y
    Jump(f32, f32),      // next_x, next_y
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

#[must_use]
pub struct DxDyCalculator<'a> {
    pub x0: f32,
    pub y0: f32,
    pub region: &'a CanyonGeometry,
    pub scale_x: f32,
    pub scale_y: f32,
}

impl DxDyCalculator<'_> {
    /// examine `region.x_spans[row]` and return the Δx/Δy for the beginning and ending of that span
    /// relative to `x0`, `y0` .  If Δy is 0, returns an Err
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn calc(
        &self,
        row: usize,
        diag: &mut impl CanyonDiagnostic,
        narrator: &mut Narrator,
    ) -> Result<(f32, f32), String> {
        let region = self.region;
        let x0 = self.x0;
        let y0 = self.y0;
        let scale_x = self.scale_x;
        let scale_y = self.scale_y;

        let y1 = -(region.min_row + i32::try_from(row).expect("wrap")) as f32 * scale_y;
        let x1 = region.x_spans[row].0 as f32 * scale_x;
        let x2 = (region.x_spans[row].1 + 1) as f32 * scale_x;
        let dy = y1 - y0;

        diag.log_ray((x1, y1), (x2, y0));
        narrator.maybe_log(|| {
            format!(
                "y0={};\ty1 = {} = -({}+{})*{}",
                y0, y1, region.min_row, row, scale_y
            )
        });
        if dy == 0. {
            narrator.maybe_log(|| "doom".into());
            if false {
                panic!(
                    "doomed canyon run {:?} vs {:?}*{:?} \n{:?}",
                    (x0, y0),
                    (
                        region.x_spans[row].0,
                        region.min_row + i32::try_from(row).expect("wrap")
                    ),
                    (scale_x, scale_y),
                    region
                );
            } else {
                let message = format!(
                    "calc_dxdys y{} == y{} ; -({}+{})*{}",
                    y1, y0, region.min_row, row, scale_y
                );
                //panic!("{}", message);
                diag.flag_doom(&message, region, row, x0, y0, x1, y1, x2);
                return Err(message);
            }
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
}

/// Returns a dx,dy tuple which will have length=`length`, unless `dy.abs()>max_dy.abs()`, in which case `dy` will be `max_dy` and `dx` will be scaled to match.
/// We use this to advance in a direction without exceeding a limit
/// # Arguments
/// * `max_dy` - this is actually allowed to be negative, and its "maximumness" is about its absolute value.  If it is negative, then the dy returned will be negative
#[allow(clippy::collapsible_else_if)]
pub(crate) fn calc_clamped_dx_dy_for_length(
    length: f32,
    dxdy: f32,
    max_dy: f32,
    narrator: &mut Narrator,
) -> (f32, f32) {
    let (dx, dy) = calc_dx_dy_for_length(length, dxdy);

    if max_dy < 0.0 {
        narrator.maybe_log(|| format!("raw dx={dx}, dy={dy}, max_dy={max_dy}"));
        if dy.abs() > max_dy.abs() {
            let dy2 = max_dy;
            let dx = dx * dy2 / dy;
            (dx, dy2)
        } else {
            (-dx, -dy)
        }
    } else {
        if dy.abs() > max_dy.abs() {
            let dy2 = max_dy;
            let dx = dx * dy2 / dy;
            (dx, dy2)
        } else {
            (dx, dy)
        }
    }
}

pub(crate) fn calc_dx_dy_for_length(length: f32, dxdy: f32) -> (f32, f32) {
    let hypot = (1. + dxdy * dxdy).sqrt();
    let dx = length * dxdy / hypot;
    let dy = length / hypot;
    (dx, dy)
}

//

//

#[derive(Debug)]
#[must_use]
pub enum CanyonGeometryPlus {
    /// no canyon geometry
    None,
    /// a start point (the last point stitched before entering the canyon)
    Start((f32, f32)),
    /// a start point, plus some geometry from chained previous regions
    Complex((f32, f32), CanyonGeometry),
}

impl CanyonGeometryPlus {
    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[must_use]
    pub fn simple_summary(&self) -> String {
        match &self {
            CanyonGeometryPlus::Complex(start_xy, geom) => format!(
                "canyon_pre : {start_xy:?} ; rows {}+{} = {}",
                geom.min_row,
                geom.row_count,
                geom.min_row + i32::try_from(geom.row_count).expect("wrap")
            ),
            CanyonGeometryPlus::Start(start_xy) => format!("canyon_pre : {start_xy:?} ",),
            CanyonGeometryPlus::None => "no canyon_pre".to_string(),
        }
    }

    #[must_use]
    pub fn is_some(&self) -> bool {
        match &self {
            CanyonGeometryPlus::Complex(_, _) | CanyonGeometryPlus::Start(_) => true,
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
    /// return a `CanyonGeometryPlus` with `region` at the start (lesser row/y) and geometry from `self` at the end (greater row/y)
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
                        "canyon_pre := ({xy:?}, from_single_region({region:#?}, {row_increasing}, {row0_left_to_right})",

                    )
                });
                CanyonGeometryPlus::Complex(
                    xy,
                    CanyonGeometry::from_single_region(region, row_increasing, row0_left_to_right),
                )
            }
            CanyonGeometryPlus::Complex(start_xy, canyon_pre) => {
                narrator.maybe_log(|| format!("canyon_pre is {canyon_pre:#?}",));
                narrator.maybe_log(|| {
                    format!(
                        "canyon_pre := ({start_xy:?}, canyon_pre.preconcatenated({region:#?}, {row_increasing}) )",

                    )
                });

                //println!("start_xy {:?} ", start_xy);

                CanyonGeometryPlus::Complex(
                    start_xy,
                    canyon_pre.preconcatenated(region, row_increasing, row0_left_to_right),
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
                        "canyon_pre := ({xy:?}, from_single_region({region:#?}, {row_increasing}, {row0_left_to_right})",

                    )
                });
                CanyonGeometryPlus::Complex(
                    xy,
                    CanyonGeometry::from_single_region(region, row_increasing, row0_left_to_right),
                )
            }
            CanyonGeometryPlus::Complex(start_xy, canyon_pre) => {
                narrator.maybe_log(|| format!("canyon_pre is {canyon_pre:#?}",));
                narrator.maybe_log(|| {
                    format!(
                        "canyon_pre := ({start_xy:?}, canyon_pre.concatenated({region:#?}, {row_increasing}, {row0_left_to_right}) )",

                    )
                });

                CanyonGeometryPlus::Complex(
                    start_xy,
                    canyon_pre.concatenated(region, row_increasing, row0_left_to_right),
                )
            }
        }
    }
}

// a structure representing a canyon run leading to a stitch region
#[must_use]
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

    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[must_use]
    pub fn incompatible(&self, plan: &FloodStitchPlan) -> bool {
        if let CanyonGeometryPlus::Complex(_, geom) = &self.canyon_pre {
            if geom.row_increasing != plan.row_increasing {
                return true;
            }
            // println!("geom.row_increasing = {}; geom.rows {}+{}; plan.rows {}+{}", geom.row_increasing, geom.min_row, geom.row_count, plan.region.min_row, plan.region.row_count);
            if geom.row_increasing {
                let y1 = geom.min_row + i32::try_from(geom.row_count).expect("wrap");
                // println!("{} == {}", plan.region.min_row, y1);
                plan.region.min_row != y1
            } else {
                let y1 = plan.region.min_row + i32::try_from(plan.region.row_count).expect("wrap");
                geom.min_row != y1
            }
        } else {
            false
        }
    }
}

//

#[cfg(test)]
mod test;
