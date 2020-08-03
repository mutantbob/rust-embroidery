use flood_stitch_plan::FloodStitchPlan;

pub type Crack = (f32,CrackDirection);

#[derive(Debug)]
pub struct CrackedRowBuilder
{
    pub cracks: Vec<(f32, CrackDirection)>,
    pub subregions: Vec<Option<FloodStitchPlan>>,
}

impl CrackedRowBuilder
{
    pub fn finish(mut self, stitch_points: &[(f32,f32)], increasing:bool) -> CrackedRow
    {
        let (cracks, subregions) = sorted_by_cracks(&self.cracks, &mut self.subregions, increasing);

        let runs = crack_stitch_points(stitch_points, &cracks);

        //audit_directions(stitch_points, &cracks);

        CrackedRow {
            cracks,
            subregions,
            runs,
        }
    }
}

//

pub fn reordered<T:Clone>(orig: &[T], indices: &[usize]) -> Vec<T>
{
    let mut rval = Vec::new();
    for index in indices {
        rval.push(orig[*index].clone())
    }
    rval
}

pub fn take_reordered<T>(orig: &mut [Option<T>], indices: &[usize]) -> Vec<T>
{
    let mut rval:Vec<T> = Vec::new();
    for index in indices {
        rval.push(orig[*index].take().unwrap())
    }
    rval
}

//

#[derive(Debug)]
pub struct CrackedRow
{
    pub cracks: Vec<Crack>,
    pub subregions: Vec<FloodStitchPlan>,
    pub runs: Vec<Vec<(f32,f32)>>,
}

fn sorted_by_cracks(cracks: &[Crack], subregions: &mut [Option<FloodStitchPlan>], increasing_x: bool) -> (Vec<(f32, CrackDirection)>, Vec<FloodStitchPlan>) {
    let mut indices: Vec<usize> = (0..cracks.len()).collect();

    indices.sort_by(|&a, &b| {
        let x1 = cracks[a].0;
        let x2 = cracks[b].0;
        let rval = x1.partial_cmp(&x2).unwrap();
        if increasing_x {
            rval
        } else {
            rval.reverse()
        }
    });

    let cracks = reordered(&cracks, &indices);
    let subregions = take_reordered(subregions, &indices);
    (cracks, subregions)
}

impl CrackedRow
{
    pub fn builder(cracks: Vec<Crack>, subregions: Vec<Option<FloodStitchPlan>>) -> CrackedRowBuilder
    {
        CrackedRowBuilder {
            cracks,
            subregions,
        }
    }

}


#[derive(Copy, Clone, Debug, PartialEq)]
pub enum CrackDirection
{
    OrLesser,
    OrGreater
}

pub fn index_to_crack(stitch_points: &[(f32,f32)], crack: Crack ) -> i32
{
    let increasing_x = stitch_points[0].0 < stitch_points[1].0;
    if increasing_x {
        for (i, &(x,_y)) in stitch_points.iter().enumerate() {
            match crack.1 {
                CrackDirection::OrGreater => {
                    if crack.0 <=x { return i as i32; }
                }
                CrackDirection::OrLesser => {
                    if crack.0 < x {
                        return i as i32-1;
                    }
                }
            }
        }
    } else {
        // ex: 100, 90 , 80, 65
        for (i, &(x,_y)) in stitch_points.iter().enumerate() {
            //println!("checking {} to {} at {}",crack.0, x, i);
            match crack.1 {
                CrackDirection::OrGreater => {
                    if crack.0 == x { return i as i32; }
                    if crack.0 > x { return i as i32 -1; }
                }
                CrackDirection::OrLesser => {
                    if crack.0 >= x { return i as i32; }
                }
            }
        }
    }
    stitch_points.len() as i32 - 1
}

pub fn crack_stitch_points(stitch_points: &[(f32,f32)], cracks:&[Crack]) -> Vec<Vec<(f32,f32)>>
{
    println!("crack_stitch_points([{}], [{}])", stitch_points.len(), cracks.len());
    if true { // make sure that stitch_points and cracks have x coordinates going in the same direction
        audit_directions(stitch_points, cracks)
    }

    let mut rval = Vec::new();

    let mut mark:usize=0;
    let mut i=0;
    while i<cracks.len() {

        let cursor = index_to_crack(stitch_points, cracks[i]);
        println!(" crack[{}] stitch_points at {} for ({},{:?})", i, cursor, cracks[i].0, cracks[i].1);

        if mark > (cursor+1) as usize {
            println!("brace for impact {}>{}+1 \ncracks = {:?}\nstitch_points={:?}", mark, cursor, cracks, stitch_points);
            println!("cracks[{}] = {:?}", i, cracks[i]);
        }

        let piece: Vec<(f32, f32)> = stitch_points[mark..(cursor+1)as usize].to_vec();
        rval.push(piece);
        mark = if cursor>=0 {cursor as usize} else {0};
        i+=1;
    }

    let piece:Vec<(f32,f32)> = stitch_points[mark..].to_vec();
    rval.push(piece);

    rval
}

//

pub fn audit_directions(stitch_points: &[(f32, f32)], cracks: &[Crack]) {
    println!("stitch/crack direction audit");
    if stitch_points.len() >= 2 {
        let increasing = stitch_points[0].0 < stitch_points[1].0;
        println!("increasing? {}", increasing);
        if increasing {
            let x = (1..stitch_points.len())
                .any(|i| stitch_points[i - 1].0 > stitch_points[i].0);

            if x {
                panic!("stitch points are not all increasing");
            }

            if (1..cracks.len())
                .any(|i| cracks[i - 1].0 > cracks[i].0) {
                println!("cracks = {:?}", cracks);
                println!("stitches = {:?}", stitch_points);
                panic!("cracks are not all increasing");
            } else {
                println!("{:?}", cracks);
            }
        } else {
            let x = (1..stitch_points.len())
                .any(|i| stitch_points[i - 1].0 < stitch_points[i].0);

            if x {
                panic!("stitch points are not all decreasing");
            }

            if (1..cracks.len())
                .any(|i| cracks[i - 1].0 < cracks[i].0) {
                println!("cracks = {:?}", cracks);
                println!("stitches = {:?}", stitch_points);
                panic!("cracks are not all decreasing");
            } else {
                println!("{:?}", cracks);
            }
        }
    }
}
