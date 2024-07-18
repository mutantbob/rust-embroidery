use std::convert::TryFrom;
use std::fmt::{Debug, Formatter};

pub type Crack = (f32, CrackDirection);

#[derive(Debug)]
#[allow(clippy::module_name_repetitions)]
#[must_use]
pub struct CrackedRowBuilder<T> {
    pub cracks: Vec<(Crack, T)>,
}

impl<T> CrackedRowBuilder<T> {
    pub fn finish(self, stitch_points: &[(f32, f32)], increasing_x: bool) -> CrackedRow<T> {
        let cracks = sorted_by_cracks(self.cracks, increasing_x);

        let (cracks, subregions): (Vec<_>, Vec<T>) = cracks.into_iter().unzip();

        let runs = crack_stitch_points(stitch_points, &cracks);
        /*
                if can_be_final {
                    if let Some(last_child) = subregions.last_mut() {
                        if let Some(points) = runs.last() {
                            if points.len() <= 1 {
                                println!(
                                    "flipping region ??'s last child {} because no stitches after crack",
                                    last_child.tag
                                );
                                last_child.row_increasing = !last_child.row_increasing;
                            }
                        }
                    }
                }
        */
        CrackedRow {
            cracks,
            subregions,
            runs,
        }
    }
}

//

#[must_use]
pub struct CrackedRow<T> {
    pub cracks: Vec<Crack>,
    pub subregions: Vec<T>,
    pub runs: Vec<Vec<(f32, f32)>>,
}

fn sorted_by_cracks<T>(mut cracks: Vec<(Crack, T)>, increasing_x: bool) -> Vec<(Crack, T)> {
    cracks.sort_by(|a, b| {
        let x1 = (a.0).0;
        let x2 = (b.0).0;
        let rval = x1.partial_cmp(&x2).unwrap();
        if increasing_x {
            rval
        } else {
            rval.reverse()
        }
    });

    cracks
}

impl<T> CrackedRow<T> {
    pub fn builder(cracks: Vec<(Crack, T)>) -> CrackedRowBuilder<T> {
        CrackedRowBuilder { cracks }
    }
}

impl<T> Debug for CrackedRow<T>
where
    T: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        f.debug_struct("CrackedRow")
            .field("cracks", &self.cracks)
            .field("subregions", &self.subregions)
            .field("runs", &format!("{:?}", self.runs))
            .finish()
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
#[must_use]
pub enum CrackDirection {
    OrLesser,
    OrGreater,
}

impl CrackDirection {
    pub fn flip(&self) -> CrackDirection {
        match self {
            CrackDirection::OrLesser => CrackDirection::OrGreater,
            CrackDirection::OrGreater => CrackDirection::OrLesser,
        }
    }
}

/// # Panics
///
/// if scalar value conversions malfunction
#[allow(clippy::float_cmp)]
#[must_use]
pub fn index_to_crack(stitch_points: &[(f32, f32)], crack: Crack) -> i32 {
    let increasing_x = stitch_points[0].0 < stitch_points[1].0;
    if increasing_x {
        for (i, &(x, y)) in stitch_points.iter().enumerate() {
            match crack.1 {
                CrackDirection::OrGreater => {
                    if crack.0 <= x {
                        return i32::try_from(i).expect("wrap");
                    }
                }
                CrackDirection::OrLesser => {
                    if crack.0 < x {
                        if i < 1 {
                            println!("crack {crack:?} -vs- [{i}] ({x},{y}) ",);
                        }
                        return (i32::try_from(i).expect("wrap") - 1).max(0);
                    }
                }
            }
        }
    } else {
        // ex: 100, 90 , 80, 65
        for (i, &(x, y)) in stitch_points.iter().enumerate() {
            //println!("checking {} to {} at {}",crack.0, x, i);
            match crack.1 {
                CrackDirection::OrGreater => {
                    if crack.0 == x {
                        return i32::try_from(i).expect("wrap");
                    }
                    if crack.0 > x {
                        if i < 1 {
                            println!("stitch points {stitch_points:?}",);
                            println!("crack {crack:?} -vs- [{i}] ({x},{y}) ",);
                        }
                        return (i32::try_from(i).expect("wrap") - 1).max(0);
                    }
                }
                CrackDirection::OrLesser => {
                    if crack.0 >= x {
                        return i32::try_from(i).expect("wrap");
                    }
                }
            }
        }
    }
    i32::try_from(stitch_points.len()).expect("wrap") - 1
}

/// # Panics
///
/// if scalar value conversions malfunction
#[must_use]
pub fn crack_stitch_points(stitch_points: &[(f32, f32)], cracks: &[Crack]) -> Vec<Vec<(f32, f32)>> {
    log::debug!(
        "crack_stitch_points([{}], [{}])",
        stitch_points.len(),
        cracks.len()
    );
    if true {
        // make sure that stitch_points and cracks have x coordinates going in the same direction
        audit_directions(stitch_points, cracks);
    }

    let mut rval = Vec::new();

    let mut mark: usize = 0;
    let mut i = 0;
    while i < cracks.len() {
        let cursor = index_to_crack(stitch_points, cracks[i]);
        //println!(" crack[{}] stitch_points at {} for ({},{:?})", i, cursor, cracks[i].0, cracks[i].1);

        if mark > usize::try_from(cursor + 1).expect("wrap") {
            println!(
                "brace for impact {mark}>{cursor}+1 \ncracks = {cracks:?}\nstitch_points={stitch_points:?}",

            );
            println!("cracks[{}] = {:?}", i, cracks[i]);
        }

        let piece: Vec<(f32, f32)> =
            stitch_points[mark..usize::try_from(cursor + 1).expect("wrap")].to_vec();
        rval.push(piece);
        mark = if cursor >= 0 {
            usize::try_from(cursor).expect("wrap")
        } else {
            0
        };
        i += 1;
    }

    let piece: Vec<(f32, f32)> = stitch_points[mark..].to_vec();
    rval.push(piece);

    rval
}

//

/// # Panics
///
/// if any of the cracks and stitch points have inconsistent balues
pub fn audit_directions(stitch_points: &[(f32, f32)], cracks: &[Crack]) {
    //println!("stitch/crack direction audit");
    if stitch_points.len() >= 2 {
        let increasing = stitch_points[0].0 < stitch_points[1].0;
        //println!("increasing? {}", increasing);
        if increasing {
            let x = (1..stitch_points.len()).any(|i| stitch_points[i - 1].0 > stitch_points[i].0);

            assert!(!x, "stitch points are not all increasing");

            if (1..cracks.len()).any(|i| cracks[i - 1].0 > cracks[i].0) {
                println!("cracks = {cracks:?}",);
                println!("stitches = {stitch_points:?}",);
                panic!("cracks are not all increasing");
            } else {
                //println!("{:?}", cracks);
            }
        } else {
            let x = (1..stitch_points.len()).any(|i| stitch_points[i - 1].0 < stitch_points[i].0);

            assert!(!x, "stitch points are not all decreasing");

            if (1..cracks.len()).any(|i| cracks[i - 1].0 < cracks[i].0) {
                println!("cracks = {cracks:?}",);
                println!("stitches = {stitch_points:?}",);
                panic!("cracks are not all decreasing");
            } else {
                //println!("{:?}", cracks);
            }
        }
    }
}
