use filler::{quantize_up, StitchFillPlan};

#[allow(clippy::too_many_arguments)]
pub fn tatami_rect(
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
    run: f32,
    pitch: f32,
    square_sides: bool,
) -> Vec<(f32, f32)> {
    let mut stitch_points = Vec::new();
    let mut y = y1;

    while y < y2 {
        stitch_horiz_run(
            &mut stitch_points,
            x1,
            x2,
            x1,
            y,
            run,
            square_sides,
            square_sides,
        );

        y += pitch;

        stitch_horiz_run(
            &mut stitch_points,
            x2,
            x1,
            x1 + 0.5 * run,
            y,
            -run,
            square_sides,
            square_sides,
        );

        y += pitch;
    }

    stitch_points
}

#[allow(clippy::too_many_arguments)]
pub fn tatami_split_rect(
    x1: f32,
    x2: f32,
    x3: f32,
    y1: f32,
    y2: f32,
    run: f32,
    pitch: f32,
    square_sides: bool,
) -> Vec<(f32, f32)> {
    let mut stitch_points = Vec::new();
    let mut y = y1;

    let x2a = last_tatami_before(x1, run, x2 + 0.5 * run, 0.50);
    // going down
    while y < y2 {
        stitch_horiz_run(&mut stitch_points, x1, x2a, x1, y, run, true, square_sides);

        y += pitch;

        stitch_horiz_run(
            &mut stitch_points,
            x2a,
            x1,
            x1 + 0.5 * run,
            y,
            -run,
            square_sides,
            square_sides,
        );

        y += pitch;
    }

    // bottom string
    {
        stitch_horiz_run(
            &mut stitch_points,
            x1,
            x3,
            x1,
            y,
            run,
            square_sides,
            square_sides,
        );
        y -= pitch;
    }

    // going up
    let fudge = 0.01;
    let mut x2b = x2a - fudge;
    if !square_sides {
        x2b -= 0.5 * run;
    }

    let gap_fn: Box<dyn Fn(f32) -> f32> = if square_sides {
        Box::new(|y: f32| -> f32 {
            let t = (y - y1) / (y2 - y1);

            pitch * (t * 4. - 3.)
        })
    } else {
        Box::new(|y: f32| -> f32 { pitch * (y - y1) / (y2 - y1) })
    };

    while y > y1 {
        let gap = gap_fn(y);
        stitch_horiz_run(
            &mut stitch_points,
            x3,
            x2a - fudge + gap,
            x1 + 0.5 * run + gap,
            y,
            -run,
            true,
            square_sides,
        );

        y -= pitch;

        let gap = gap_fn(y);
        //let mut x = last_tatami_before(x1, run, x2, 0.);
        stitch_horiz_run(
            &mut stitch_points,
            x2b + gap,
            x3,
            x1 + gap,
            y,
            run,
            square_sides,
            square_sides,
        );

        y -= pitch;
    }

    stitch_points
}

pub fn tatami_rect_fancy(
    stitch_points: &mut Vec<(f32, f32)>,
    x1: f32,
    x2: f32,
    start_row: i32,
    end_row: i32,
    plan: &StitchFillPlan,
    square_sides: bool,
) {
    let mut row = start_row;
    let increasing_rows = start_row < end_row;

    while if increasing_rows {
        row <= end_row
    } else {
        row >= end_row
    } {
        if (row % 2 == 0) == increasing_rows {
            stitch_horiz_run2(
                stitch_points,
                x1,
                x2,
                row,
                &plan,
                square_sides,
                square_sides,
            );
        } else {
            stitch_horiz_run2(
                stitch_points,
                x2,
                x1,
                row,
                &plan,
                square_sides,
                square_sides,
            );
        }

        if increasing_rows {
            row += 1;
        } else {
            row -= 1;
        }
    }
}

fn last_tatami_before(left_x: f32, stitch_length: f32, right_x: f32, phase: f32) -> f32 {
    (((right_x - left_x) / stitch_length - (phase + 0.1)).floor() + phase) * stitch_length + left_x
}

#[allow(clippy::too_many_arguments)]
fn stitch_horiz_run(
    stitch_points: &mut Vec<(f32, f32)>,
    start_x: f32,
    end_x: f32,
    anchor_x: f32,
    y: f32,
    stride: f32,
    stitch_first: bool,
    stitch_last: bool,
) {
    let cmp: fn(f32, f32) -> bool;
    let mut x1 = quantize_up(start_x, anchor_x, stride, 0.0, 0.1);
    if stride < 0. {
        cmp = |x, before| x < before;
    } else {
        cmp = |x, before| x > before;
    }
    if cmp(x1, start_x) && stitch_first {
        stitch_points.push((start_x, y));
    }
    while cmp(end_x, x1) {
        stitch_points.push((x1, y));
        x1 += stride;
    }
    if stitch_last {
        stitch_points.push((end_x, y));
    }
}

#[allow(clippy::float_cmp)]
fn stitch_horiz_run2(
    stitch_points: &mut Vec<(f32, f32)>,
    start_x: f32,
    end_x: f32,
    row: i32,
    plan: &StitchFillPlan,
    stitch_first: bool,
    stitch_last: bool,
) {
    let y = plan.y_for_row(row);
    if end_x > start_x {
        let mut col = plan.next_col_after_x(row, start_x);
        let mut x = plan.x_for_pos(row, col);
        if stitch_first && start_x < x {
            stitch_points.push((start_x, y))
        }
        while x < end_x {
            stitch_points.push((x, y));

            col += 1;
            x = plan.x_for_pos(row, col);
        }
        if x == end_x || stitch_last && x > end_x {
            stitch_points.push((end_x, y));
        }
    } else {
        let mut col = plan.prev_col_before_x(row, start_x);
        let mut x = plan.x_for_pos(row, col);
        if stitch_first && start_x > x {
            stitch_points.push((start_x, y))
        }
        while x > end_x {
            stitch_points.push((x, y));

            col -= 1;
            x = plan.x_for_pos(row, col);
        }
        if x == end_x || stitch_last && end_x > x {
            stitch_points.push((end_x, y));
        }
    }
}

#[allow(clippy::float_cmp)]
pub fn tatami_jiggy_rect(
    x1: f32,
    x3: f32,
    y1: f32,
    y2: f32,
    run: f32,
    pitch: f32,
) -> Vec<(f32, f32)> {
    let mut stitch_points = vec![];
    let mut y = y1;

    let jiggy = |row| row % 12 < 6;

    let mut row = 0;

    let x2a = last_tatami_before(x1, run, x1 * 0.4 + x3 * 0.6, 0.5);
    let x2b = last_tatami_before(x1, run, x1 * 0.6 + x3 * 0.4, 0.5);
    // going down
    while y < y2 {
        let mut x = x1;

        let x2 = if jiggy(row) { x2a } else { x2b };

        while x < x2 {
            stitch_points.push((x, y));
            x += run;
        }

        y += pitch;
        row += 1;

        let mut x = x2;
        while x > x1 {
            stitch_points.push((x, y));
            x -= run;
        }

        y += pitch;
        row += 1;
    }

    // bottom string
    {
        let mut x = x1;
        while x < x3 {
            stitch_points.push((x, y));
            x += run;
        }
        y -= pitch;
        row -= 1;
    }

    // going up
    while row >= 0 {
        let x2 = if jiggy(row) { x2a } else { x2b };

        let mut x = x3;
        while x > x2 - 0.01 {
            stitch_points.push((x, y));
            if x == x3 {
                x = last_tatami_before(x1, run, x3, 0.5);
            } else {
                x -= run;
            }
        }

        y -= pitch;
        row -= 1;

        let mut x = last_tatami_before(x1, run, x2, 0.);
        while x < x3 {
            stitch_points.push((x, y));
            x += run;
        }

        y -= pitch;
        row -= 1;
    }

    stitch_points
}
