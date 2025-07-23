use super::{flood_fill, save_as_PBM, BoolImage, TryFrom, L2};
use crate::optimize::Cost;
use flood_fill::lerp;
use pathfinding::prelude::astar;
use rand::Rng;
use std::cmp::min;
use std::time::Instant;

#[allow(clippy::struct_excessive_bools)]
#[must_use]
pub struct Cell {
    //x0: usize,
    //y0: usize,
    north: bool,
    south: bool,
    east: bool,
    west: bool,
}

impl Cell {
    pub fn new(_x0: usize, _y0: usize) -> Cell {
        Cell {
            //x0:x0, y0:y0,
            north: false,
            south: false,
            east: false,
            west: false,
        }
    }

    /// # Panics
    ///
    /// if `du` or `dv` are not in the range `-1..=1`
    pub fn register_neighbor(&mut self, du: i32, dv: i32) {
        if du == 0 {
            if dv == 1 {
                self.south = true;
                return;
            } else if dv == -1 {
                self.north = true;
                return;
            }
        } else if dv == 0 {
            if du == 1 {
                self.east = true;
                return;
            } else if du == -1 {
                self.west = true;
                return;
            }
        }
        panic!("bad delta for register_neighbor {},{}", du, dv);
    }
}

struct MazeFiller {
    ncols: usize,
    nrows: usize,
    x_res: usize,
    y_res: usize,
    scouted: Vec<bool>,
    map: Vec<Option<Cell>>,
    perimeter: Vec<(usize, usize)>,
}

impl MazeFiller {
    pub fn new(ncols: usize, nrows: usize, x_res: usize, y_res: usize) -> MazeFiller {
        let map = std::iter::repeat_with(|| None)
            .take(ncols * nrows)
            .collect();
        MazeFiller {
            ncols,
            nrows,
            x_res,
            y_res,
            scouted: vec![false; ncols * nrows],
            map,
            perimeter: Vec::new(),
        }
    }

    pub fn set_first_cell(&mut self, u: usize, v: usize) {
        let s_idx = u + v * self.ncols;
        self.scouted[s_idx] = true;
        self.map[s_idx] = Some(Cell::new(u, v));
    }

    pub fn scout_adjacent_cells(&mut self, u: usize, v: usize, img: &BoolImage) {
        self.for_adjacent_cells_mut(u, v, |u2, v2, mf| mf.push_if_unscouted(u2, v2, img));
    }

    pub fn for_adjacent_cells_mut<F>(&mut self, u: usize, v: usize, mut callback: F)
    where
        F: FnMut(usize, usize, &mut MazeFiller),
    {
        if u > 0 {
            callback(u - 1, v, self);
        }
        if u + 1 < self.ncols {
            callback(u + 1, v, self);
        }
        if v > 0 {
            callback(u, v - 1, self);
        }
        if v + 1 < self.nrows {
            callback(u, v + 1, self);
        }
    }

    pub fn push_if_unscouted(&mut self, u: usize, v: usize, img: &BoolImage) {
        let x = u * self.x_res;
        let y = v * self.y_res;
        if solid_cell(img, x, y, self.x_res, self.y_res) {
            let s_idx = u + v * self.ncols;
            if !self.scouted[s_idx] {
                self.perimeter.push((u, v));
                self.scouted[s_idx] = true;
            }
        }
    }

    pub fn connectivity_options(&mut self, u: usize, v: usize) -> Vec<(i32, i32)> {
        let mut rval: Vec<(i32, i32)> = Vec::new();

        self.for_adjacent_cells_mut(u, v, |u2, v2, mf| {
            if let Some(ref _cell) = mf.map[u2 + v2 * mf.ncols] {
                rval.push((
                    i32::try_from(u2).expect("wrap") - i32::try_from(u).expect("wrap"),
                    i32::try_from(v2).expect("wrap") - i32::try_from(v).expect("wrap"),
                ));
            }
        });

        rval
    }

    pub fn map_at(&self, u: usize, v: usize) -> Option<&Cell> {
        self.map[u + v * self.ncols].as_ref()
    }

    pub fn map_at_mut(&mut self, u: usize, v: usize) -> &mut Option<Cell> {
        &mut self.map[u + v * self.ncols]
    }

    /// The `point_list` will be filled with points whose coordinates are in image space.
    /// They must still be converted to stitch space by the caller.
    #[allow(clippy::cast_precision_loss)]
    pub fn stitch_from(&self, point_list: &mut Vec<(f32, f32)>, u: usize, v: usize, phase: usize) {
        if let Some(cell) = self.map_at(u, v) {
            let x1 = (u * self.x_res) as f32;
            let y1 = (v * self.y_res) as f32;

            let x3 = lerp(x1, 0.25, x1 + self.x_res as f32);
            let x7 = lerp(x1, 0.75, x1 + self.x_res as f32);
            let y3 = lerp(y1, 0.25, y1 + self.y_res as f32);
            let y7 = lerp(y1, 0.75, y1 + self.y_res as f32);

            for i in 0..4 {
                let p2 = (phase + i) % 4;
                match p2 {
                    0 => {
                        point_list.push((x3, y3));
                        if cell.north {
                            self.stitch_from(point_list, u, v - 1, 3);
                        }
                    }
                    1 => {
                        point_list.push((x7, y3));
                        if cell.east {
                            self.stitch_from(point_list, u + 1, v, 0);
                        }
                    }
                    2 => {
                        point_list.push((x7, y7));
                        if cell.south {
                            self.stitch_from(point_list, u, v + 1, 1);
                        }
                    }
                    _ => {
                        point_list.push((x3, y7));
                        if cell.west {
                            self.stitch_from(point_list, u - 1, v, 2);
                        }
                    }
                }
            }
        }
    }
}

/// # Panics
///
/// if scalar value conversions malfunction
#[must_use]
pub fn solid_cell(img: &BoolImage, x0: usize, y0: usize, width: usize, height: usize) -> bool {
    let img_width = usize::try_from(img.width).expect("wrap");
    for y in y0..min(y0 + height, usize::try_from(img.height).expect("wrap")) {
        for x in x0..min(x0 + width, img_width) {
            if !img[(x, y)] {
                return false;
            }
        }
    }

    true
}

/// # Panics
///
/// if scalar value conversions malfunction
#[must_use]
pub fn find_first_solid_cell(
    img: &BoolImage,
    x_res: usize,
    y_res: usize,
) -> Option<(usize, usize)> {
    let mut y: usize = 0;
    while y < usize::try_from(img.height).expect("wrap") {
        let mut x: usize = 0;
        while x < usize::try_from(img.width).expect("wrap") {
            if solid_cell(img, x, y, x_res, y_res) {
                return Some((x, y));
            }
            //println!("not at {},{}", x,y);
            x += x_res;
        }
        y += y_res;
    }

    None
}

/// # TODO
/// add a coordinate transform to the returned values.
///
/// # Panics
///
/// if scalar value conversions malfunction
#[allow(clippy::cast_precision_loss)]
#[allow(clippy::cast_sign_loss)]
#[allow(clippy::cast_possible_truncation)]
#[must_use]
pub fn baste_maze(
    img: &BoolImage,
    x_res: usize,
    y_res: usize,
    (x_scale, y_scale): (f32, f32),
    exit: Option<(f32, f32)>,
) -> Vec<(f32, f32)> {
    //println!("baste_maze()");

    let mut rng = rand::thread_rng();

    let mut point_list: Vec<(f32, f32)> = Vec::new();
    let ncols = (img.width as f32 / x_res as f32).ceil() as usize;
    let nrows = (img.height as f32 / y_res as f32).ceil() as usize;
    let mut maze = MazeFiller::new(ncols, nrows, x_res, y_res);

    if let Some((x0, y0)) = find_first_solid_cell(img, x_res, y_res) {
        //println!("first solid cell at {},{}", x0,y0);
        let u = x0 / x_res;
        let v = y0 / y_res;
        let blockiness = (u, v);

        maze.set_first_cell(u, v);
        maze.scout_adjacent_cells(u, v, img);

        while !maze.perimeter.is_empty() {
            let choice = rng.gen_range(0, maze.perimeter.len());
            let (u, v) = maze.perimeter.remove(choice);

            //println!("chose {},{}", u,v);

            *maze.map_at_mut(u, v) = Some(Cell::new(u * x_res, v * y_res));

            let options: Vec<(i32, i32)> = maze.connectivity_options(u, v);
            if options.is_empty() {
                panic!("how did {},{} get on the boundary?", u, v);
            } else {
                let choice = rng.gen_range(0, options.len());
                let (du, dv) = options[choice];
                let u2 = i32::try_from(u).expect("wrap") + du;
                let v2 = i32::try_from(v).expect("wrap") + dv;
                let src_ref = maze.map_at_mut(
                    usize::try_from(u2).expect("wrap"),
                    usize::try_from(v2).expect("wrap"),
                );
                if let Some(ref mut src_ref_2) = src_ref {
                    src_ref_2.register_neighbor(-du, -dv);
                }
            }

            maze.scout_adjacent_cells(u, v, img);
        }

        // build stitch list

        maze.stitch_from(&mut point_list, blockiness.0, blockiness.1, 0);
    }

    // maze is stitched, now to get the canyon run

    match exit {
        None => point_list,
        Some(exit) => {
            BasteCanyonOptimizer::bridge_baste_to_flood(&point_list, img, (x_scale, y_scale), exit)
        }
    }
}

#[derive(Clone, Debug)]
#[must_use]
pub enum NearestMazeStitch {
    Nope,
    Some(usize, f32),
}

#[must_use]
pub struct BasteCanyonOptimizer<'a> {
    maze: &'a [(f32, f32)],
    img: &'a BoolImage,
    scale: (f32, f32),
    nearest_maze_stitch: Vec<NearestMazeStitch>,
    edgeness: Vec<bool>,
}

impl<'a> BasteCanyonOptimizer<'a> {
    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[allow(clippy::cast_precision_loss)]
    #[allow(clippy::cast_sign_loss)]
    pub fn new(
        maze: &'a [(f32, f32)],
        img: &'a BoolImage,
        scale: (f32, f32),
    ) -> BasteCanyonOptimizer<'a> {
        let mut nearest_maze_stitch =
            vec![NearestMazeStitch::Nope; (img.width * img.height) as usize];

        let mut edgeness = vec![false; (img.width * img.height) as usize];

        for (idx, coord) in maze.iter().enumerate() {
            for row in 0..img.height {
                let dy = (coord.1 - row as f32) * scale.1;
                for col in 0..img.width {
                    if img[(col, row)] {
                        let dx = (coord.0 - col as f32) * scale.0;
                        let distance = L2(dx, dy);

                        let index = usize::try_from(row * img.width + col).expect("wrap");
                        let cell = &mut nearest_maze_stitch[index];
                        match cell {
                            NearestMazeStitch::Nope => {
                                *cell = NearestMazeStitch::Some(idx, distance);
                            }
                            NearestMazeStitch::Some(_, old_distance) => {
                                if distance < *old_distance {
                                    *cell = NearestMazeStitch::Some(idx, distance);
                                }
                            }
                        }
                        //

                        edgeness[index] = Self::edgeness_of(img, col, row);
                    }
                }
            }
        }

        if false {
            save_as_PBM(img, "/tmp/orig.pbm").unwrap();

            save_as_PBM(
                &BoolImage {
                    width: img.width,
                    height: img.height,
                    pixels: edgeness.clone(),
                },
                "/tmp/edgeness.pbm",
            )
            .unwrap();
        }

        BasteCanyonOptimizer {
            maze,
            img,
            scale,
            nearest_maze_stitch,
            edgeness,
        }
    }

    #[must_use]
    pub fn edgeness_of(img: &BoolImage, col: i32, row: i32) -> bool {
        [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ]
        .iter()
        .any(|(dx, dy)| {
            let x = col + dx;
            let y = row + dy;
            x>=0 && x < img.width && y>=0 && y<img.height && // in bounds
                    !img[(x,y)] // the cell is blank
        })
    }

    /// # Panics
    ///
    /// if scalar value conversions malfunction
    pub fn at(&self, col: i32, row: i32) -> NearestMazeStitch {
        if col >= 0 && col < self.img.width && row >= 0 && row < self.img.height {
            self.nearest_maze_stitch[usize::try_from(row * self.img.width + col).expect("wrap")]
                .clone()
        } else {
            NearestMazeStitch::Nope
        }
    }

    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[must_use]
    pub fn edgeness_at(&self, col: i32, row: i32) -> bool {
        if col >= 0 && col < self.img.width && row >= 0 && row < self.img.height {
            self.edgeness[usize::try_from(row * self.img.width + col).expect("wrap")]
        } else {
            false
        }
    }

    /// `maze` coordinates are in image space and must be converted to stitch space using `scale`.
    /// `exit` is in stitch space, not image space
    /// # Panics
    /// If the astar search finds a result with no path elements.  Is that even possible?
    #[allow(clippy::cast_precision_loss)]
    #[allow(clippy::cast_possible_truncation)]
    #[must_use]
    pub fn bridge_baste_to_flood(
        maze: &[(f32, f32)],
        img: &BoolImage,
        scale: (f32, f32),
        exit: (f32, f32),
    ) -> Vec<(f32, f32)> {
        let start = Instant::now();
        let optimizer = BasteCanyonOptimizer::new(maze, img, scale);
        let cell_x = (exit.0 / scale.0).round() as i32;
        let cell_y = (-exit.1 / scale.1).round() as i32;

        let result = astar(
            &(cell_x, cell_y),
            |node| optimizer.neighbors(*node),
            |n| optimizer.heuristic(*n),
            |n| optimizer.success(*n),
        );

        let duration = start.elapsed();
        println!("baste optimization {duration:?}",);

        // XXX finish me

        let multi: Vec<Box<dyn Iterator<Item = (f32, f32)>>> = if let Some((path, _)) = &result {
            let bridge_end = path.last().unwrap();
            let tmp = optimizer.at(bridge_end.0, bridge_end.1);
            let cut_point = match tmp {
                NearestMazeStitch::Nope => 0,
                NearestMazeStitch::Some(cut_point, _) => cut_point,
            };
            let (p1, p2) = maze.split_at(cut_point);

            let bridge = path.iter().rev().map(|(x, y)| ((*x) as f32, (*y) as f32));
            vec![
                Box::new(p2.iter().copied()),
                Box::new(p1.iter().copied()),
                Box::new(bridge),
            ]
        } else {
            vec![Box::new(maze.iter().copied())]
        };
        multi
            .into_iter()
            .flatten()
            .map(|(x, y)| (x * scale.0, -y * scale.1))
            .collect()
    }

    #[allow(clippy::cast_precision_loss)]
    #[allow(clippy::cast_possible_truncation)]
    #[must_use]
    pub fn neighbors(&self, node: (i32, i32)) -> Vec<((i32, i32), Cost)> {
        //println!("neighbors of {:?}", node);
        let jump = 4.;
        let x_quant = 1.max((jump / self.scale.0).floor() as i32);
        let y_quant = 1.max((jump / self.scale.1).floor() as i32);
        //println!("quant {}, {} ", x_quant, y_quant);
        let edge_penalty = self.scale.0.max(self.scale.1);
        let stitch_penalty = 0.1 * self.scale.0.min(self.scale.1);

        ((-y_quant)..=y_quant)
            .flat_map(|dy| ((-x_quant)..=x_quant).map(move |dx| (dx, dy)))
            .filter_map(|(dx, dy)| {
                let x = node.0 + dx;
                let y = node.1 + dy;

                if let Some(penalty) = self.valid_line(node, (dx, dy), edge_penalty) {
                    let cost = stitch_penalty
                        + L2(dx as f32 * self.scale.0, dy as f32 * self.scale.1)
                        + penalty;
                    Some(((x, y), cost.into()))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    }

    #[allow(clippy::missing_panics_doc)]
    pub fn heuristic(&self, node: (i32, i32)) -> Cost {
        if let NearestMazeStitch::Some(_, cost) = self.at(node.0, node.1) {
            cost.into()
        } else {
            panic!("how did I end up in this cell? {:?}", node)
        }
    }

    #[allow(clippy::cast_precision_loss)]
    #[allow(clippy::missing_panics_doc)]
    #[must_use]
    pub fn success(&self, node: (i32, i32)) -> bool {
        if let NearestMazeStitch::Some(idx, _) = self.at(node.0, node.1) {
            let stitch = self.maze[idx];
            (stitch.0 - node.0 as f32).abs() <= 1. && (stitch.1 - node.1 as f32).abs() <= 1.
        } else {
            if false {
                for y in (node.1 - 2)..(node.1 + 3) {
                    for x in (node.0 - 2)..(node.0 + 3) {
                        println!("at {},{} is {:?}", x, y, self.at(x, y));
                    }
                }
                panic!("how did I end up in this cell? {:?} ", node)
            }

            false
        }
    }

    /// Returns None if the line segment from `anchor` to `anchor+delta` touches a hole.
    /// Returns Some(penalty) if the line segment does not go through a hole.
    /// The penalty in the `Option` is zero unless the line segment touches an edge pixel.
    #[allow(clippy::similar_names)]
    fn valid_line(&self, anchor: (i32, i32), delta: (i32, i32), edge_penalty: f32) -> Option<f32> {
        let (dx, dy) = delta;
        let (x, y) = anchor;

        if let NearestMazeStitch::Nope = self.at(x + dx, y + dy) {
            return None;
        }

        let mut edgeness = self.edgeness_at(x + dx, y + dy);

        #[allow(clippy::collapsible_else_if)]
        #[allow(clippy::cast_possible_truncation)]
        #[allow(clippy::cast_precision_loss)]
        let points: Box<dyn Iterator<Item = (i32, i32)>> = if dx.abs() > dy.abs() {
            if dx < 0 {
                Box::new((1..(-dx)).flat_map(|i| {
                    let x2 = x - i;
                    let y2 = y as f32 - i as f32 * dy as f32 / dx as f32;

                    let y2a = y2.floor() as i32;
                    let y2b = y2.ceil() as i32;

                    vec![(x2, y2a), (x2, y2b)]
                }))
            } else {
                Box::new((1..(dx)).flat_map(|i| {
                    let x2 = x + i;
                    let y2 = y as f32 + i as f32 * dy as f32 / dx as f32;

                    let y2a = y2.floor() as i32;
                    let y2b = y2.ceil() as i32;

                    vec![(x2, y2a), (x2, y2b)]
                }))
            }
        } else {
            if dy < 0 {
                Box::new((1..(-dy)).flat_map(|i| {
                    let y2 = y - i;
                    let x2 = x as f32 - i as f32 * dx as f32 / dy as f32;

                    vec![(x2.floor() as i32, y2), (x2.ceil() as i32, y2)]
                }))
            } else {
                Box::new((1..dy).flat_map(|i| {
                    let y2 = y + i;
                    let x2 = x as f32 + i as f32 * dx as f32 / dy as f32;

                    vec![(x2.floor() as i32, y2), (x2.ceil() as i32, y2)]
                }))
            }
        };

        for (x2, y2) in points {
            if let NearestMazeStitch::Nope = self.at(x2, y2) {
                return None;
            }
            edgeness = edgeness || self.edgeness_at(x2, y2);
        }

        let penalty = if edgeness { edge_penalty } else { 0. };
        Some(penalty)
    }
}
