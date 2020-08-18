use super::*;
use flood_fill::lerp;
use rand::Rng;
use std::cmp::min;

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
        let mut map = Vec::new();
        for _i in 0..ncols * nrows {
            map.push(None);
        }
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

    pub fn scout_adjacent_cells(
        &mut self,
        u: usize,
        v: usize,
        img: &RGBImage,
        color: (u8, u8, u8),
    ) {
        self.for_adjacent_cells_mut(u, v, |u2, v2, mf| mf.push_if_unscouted(u2, v2, img, color));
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

    pub fn push_if_unscouted(&mut self, u: usize, v: usize, img: &RGBImage, color: (u8, u8, u8)) {
        let x = u * self.x_res;
        let y = v * self.y_res;
        if solid_cell(img, color, x, y, self.x_res, self.y_res) {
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
                rval.push((u2 as i32 - u as i32, v2 as i32 - v as i32));
            }
        });

        rval
    }

    pub fn map_at(&self, u: usize, v: usize) -> &Option<Cell> {
        &self.map[u + v * self.ncols]
    }

    pub fn map_at_mut(&mut self, u: usize, v: usize) -> &mut Option<Cell> {
        &mut self.map[u + v * self.ncols]
    }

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

pub fn solid_cell(
    img: &RGBImage,
    color: (u8, u8, u8),
    x0: usize,
    y0: usize,
    width: usize,
    height: usize,
) -> bool {
    for y in y0..min(y0 + height, img.height as usize) {
        for x in x0..min(x0 + width, img.width as usize) {
            if !img.match_at(x as i32, y as i32, color) {
                return false;
            }
        }
    }

    true
}

pub fn find_first_solid_cell(
    img: &RGBImage,
    color: (u8, u8, u8),
    x_res: usize,
    y_res: usize,
) -> Option<(usize, usize)> {
    let mut y: usize = 0;
    while y < img.height as usize {
        let mut x: usize = 0;
        while x < img.width as usize {
            if solid_cell(img, color, x, y, x_res, y_res) {
                return Some((x, y));
            }
            //println!("not at {},{}", x,y);
            x += x_res;
        }
        y += y_res;
    }

    None
}

pub fn baste_maze(
    img: &RGBImage,
    color: (u8, u8, u8),
    x_res: usize,
    y_res: usize,
) -> Vec<(f32, f32)> {
    //println!("baste_maze()");

    let mut rng = rand::thread_rng();

    let mut point_list: Vec<(f32, f32)> = Vec::new();
    let ncols = (img.width as f32 / x_res as f32).ceil() as usize;
    let nrows = (img.height as f32 / y_res as f32).ceil() as usize;
    let mut maze = MazeFiller::new(ncols, nrows, x_res, y_res);

    if let Some((x0, y0)) = find_first_solid_cell(img, color, x_res, y_res) {
        //println!("first solid cell at {},{}", x0,y0);
        let u = x0 / x_res;
        let v = y0 / y_res;
        let blockiness = (u, v);

        maze.set_first_cell(u, v);
        maze.scout_adjacent_cells(u, v, img, color);

        while !maze.perimeter.is_empty() {
            let choice = rng.gen_range(0, maze.perimeter.len());
            let (u, v) = maze.perimeter.remove(choice);

            //println!("chose {},{}", u,v);

            *maze.map_at_mut(u, v) = Some(Cell::new(u * x_res, v * y_res));

            let options: Vec<(i32, i32)> = maze.connectivity_options(u, v);
            if !options.is_empty() {
                let choice = rng.gen_range(0, options.len());
                let (du, dv) = options[choice];
                let src_ref = maze.map_at_mut((u as i32 + du) as usize, (v as i32 + dv) as usize);
                if let Some(ref mut src_ref_2) = src_ref {
                    src_ref_2.register_neighbor(-du, -dv);
                }
            } else {
                panic!("how did {},{} get on the boundary?", u, v);
            }

            maze.scout_adjacent_cells(u, v, img, color);
        }

        // build stitch list

        maze.stitch_from(&mut point_list, blockiness.0, blockiness.1, 0);
    }

    point_list
}
