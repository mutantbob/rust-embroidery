use super::flood_fill::*;

use flood_fill::FloodStitchPlan;
use std::cmp::max;

/*
this module contains logic to stitch down the "middle" of flood filled regions in preparation for
"flood stitching" backwards.
The goal is that this run stitch will be buried by the subsequent flood stitching.
*/

struct CanyonParams
{
    scale_x:f32,
    scale_y:f32,
    run_quantum: f32,
}

impl CanyonParams
{
    pub fn recurse_calculate_run_stage1(&self, point_list:&mut Vec<(f32,f32)>,start_xy:(f32,f32), plan: &FloodStitchPlan)
    {
        let (x0,y0) = start_xy;
        println!("calculate_run(,{:?},", start_xy);
        let y_for_subrow = |row:i32| -(plan.region.min_row + row)as f32 * self.scale_y;

        let y1 = y_for_subrow(0);
        let row0 = max(0, 1+ ((y1-y0) / self.scale_y).floor() as i32) as usize;
        println!("row for {} = {} *{} +{} ", y0, row0, self.scale_y, y1);
        if row0 >= plan.region.row_count {
            return
        }

        let (mut min_dxdy, mut max_dxdy) = calc_dxdys(x0, y0, &plan.region, row0, self.scale_x, self.scale_y);

        self.recurse_calculate_run(point_list, start_xy, plan, min_dxdy, max_dxdy);
    }

    pub fn recurse_calculate_run(&self, point_list:&mut Vec<(f32,f32)>,start_xy:(f32,f32), plan: &FloodStitchPlan, mut min_dxdy:f32, mut max_dxdy:f32)
    {
        let y_for_subrow = |row:i32| -(plan.region.min_row + row)as f32 * self.scale_y;

        let (x0,y0) = start_xy;
        let y1 = y_for_subrow(0);
        let row0 = max(0, 1+((y1-y0) / self.scale_y).floor() as i32) as usize;
        println!("row for {} = {} *{} +{} ", y0, row0, self.scale_y, y1);

        if row0 < plan.region.row_count {
            for i in (row0)..plan.region.row_count {
                let (min, max) = calc_dxdys(x0, y0, &plan.region, i, self.scale_x, self.scale_y);

                if max < min_dxdy {
                    println!("fence : new max {} < old min {}", max, min_dxdy);
                    let y2 = y_for_subrow(i as i32);
                    let max_dy = y2 - y0;
                    let (dx, dy) = calc_clamped_dx_dy_for_length(self.run_quantum, min_dxdy, max_dy);
                    let next_xy = (x0 + dx, y0 + dy);
                    println!("stitch point {:?}", next_xy);
                    point_list.push(next_xy);
                    return self.recurse_calculate_run_stage1(point_list, next_xy, plan);
                } else if min > max_dxdy {
                    println!("fence : new min {} > old max {}", min, max_dxdy);

                    let y2 = y_for_subrow(i as i32);
                    let max_dy = y2 - y0;
                    let (dx, dy) = calc_clamped_dx_dy_for_length(self.run_quantum, max_dxdy, max_dy);
                    let next_xy = (x0 + dx, y0 + dy);
                    println!("stitch point {:?}", next_xy);
                    point_list.push(next_xy);
                    return self.recurse_calculate_run_stage1(point_list, next_xy, plan);
                }

                if min>min_dxdy {
                    min_dxdy = min;
                }
                if max < max_dxdy {
                    max_dxdy = max;
                }
            }
        }

        match plan.successors.first() {
            None => {
                stitch_home_run(point_list, &plan, self.run_quantum, x0, y0, y_for_subrow, min_dxdy, max_dxdy)
            },
            Some(succ) => {
                self.recurse_calculate_run(point_list, start_xy, succ, min_dxdy, max_dxdy);
            },
        }
    }
}

pub fn calculate_run(point_list:&mut Vec<(f32,f32)>,start_xy:(f32,f32), scale_x:f32, scale_y:f32, plan: &FloodStitchPlan, run_quantum:f32)
{
    let params = CanyonParams {
        scale_x:scale_x,
        scale_y:scale_y,
        run_quantum:run_quantum,
    };
    params.recurse_calculate_run_stage1(point_list, start_xy, plan);

    //panic!("debug");
}

fn stitch_home_run<F>(point_list: &mut Vec<(f32,f32)>, plan: &&FloodStitchPlan, run_quantum: f32, x0: f32, y0: f32, y_for_subrow: F, mut min_dxdy: f32, mut max_dxdy: f32) -> ()
    where F:Fn(i32)->f32
{
    let y2 = y_for_subrow(plan.region.row_count as i32);
    let (dx, dy) = calc_dx_dy_for_length(run_quantum, 0.5 * (min_dxdy + max_dxdy));
    let mut i = 1.;
    loop {
        let y1 = y0 + i * dy;
        println!("if {} < {} {{ break }}", y1, y2);
        if y1 < y2 {
            break
        }
        let x1 = x0 + i * dx;

        println!("{},{} for {}", x1, y1, i);

        point_list.push((x1, y1));

        i += 1.;
    }
    if let Some(xy) = point_list.last() {
        println!("end of run {:?}", xy);
        //let y = y_for_subrow(plan.region.row_count as i32-1);
        let x_span = &plan.region.x_spans[plan.region.x_spans.len() - 1];
        println!(" x span {:?}", x_span);
    }
}

fn calc_dxdys(x0:f32, y0:f32, region:&FloodStitchRegion, row:usize, scale_x:f32, scale_y:f32) ->(f32,f32)
{
    let y1 = -(region.min_row+row as i32) as f32 * scale_y;
    let x1 = region.x_spans[row].0 as f32 * scale_x;
    let x2 = (region.x_spans[row].1+1) as f32 * scale_x;
    let dy = y1 - y0;
    let a_dxdy = (x1 - x0) / dy;
    println!("{} = ({}-{})/({}-{})", a_dxdy, x1, x0, y1, y0);
    let b_dxdy = (x2-x0)/ dy;

    println!("from {},{} ;\trow={};\tdx/dy in [{},{}]", x0,y0, row, a_dxdy, b_dxdy);

    if a_dxdy< b_dxdy {
        return (a_dxdy, b_dxdy);
    } else {
        return (b_dxdy, a_dxdy);
    }
}

fn calc_clamped_dx_dy_for_length(length: f32, dxdy: f32, max_dy: f32) -> (f32, f32)
{
    let (dx, dy) = calc_dx_dy_for_length(length, dxdy);
    if dy < max_dy {
        let dy2 = max_dy;
        let dx = dx * dy2 / dy;
        return (dx,dy2);
    } else {
        return (dx, dy);
    }
}

fn calc_dx_dy_for_length(length: f32, dxdy: f32) -> (f32, f32) {
    let hypot = (1. + dxdy * dxdy).sqrt();
    let dx = -length * dxdy / hypot;
    let dy = -length / hypot;
    (dx, dy)
}


#[cfg(test)]
mod test
{
    use flood_fill::{FloodStitchPlan, FloodStitchRegion};
    use canyon_navigator::calculate_run;

    #[test]
    fn test1()
    {
        println!("test1()");
        let r1:FloodStitchRegion = FloodStitchRegion {
            min_row: 10,
            row_count: 5,
            x_spans: vec![
                (40, 50),
                (40, 50),
                (40, 50),
                (40, 50),
                (40, 50),
            ],
        };
        let plan:FloodStitchPlan = FloodStitchPlan::new(r1, false, true);

        let mut point_list = Vec::new();
        let pitch = 1.;
        let xy1 = (42. * pitch, -10. * pitch);
        calculate_run(&mut point_list, xy1, pitch, pitch, &plan, 4.);

        panic!("debug {:?}", point_list);

        assert_eq!(point_list.len(), 1);
        assert!(point_list[0].0 > 40.*pitch);
        assert!(point_list[0].0 < 50.*pitch);
    }
}