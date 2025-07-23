use crate::canyon_navigator::CanyonGeometry;
use crate::flood_fill::{FloodStitchRegion, ScaleInfo};
use crate::flood_stitch_plan::FloodStitchIdea;
use crate::pixel_run::PixelRun;
use std::convert::TryFrom;
use std::fmt::Write as W2;
use std::fs::File;
use std::io::{Error, Write};

pub struct SVGRegionDebug {
    f: File,
    finished: bool,
    fname: String,
}

impl SVGRegionDebug {
    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn new(fname: &str) -> Result<SVGRegionDebug, std::io::Error> {
        let mut f = File::create(fname)?;

        f.write_all(embroidery_stitcher::svg_header(400, 400).as_bytes())?;

        Ok(SVGRegionDebug {
            f,
            finished: false,
            fname: String::from(fname),
        })
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn dump_strips(strips: &[PixelRun], fname: &str) -> Result<(), std::io::Error> {
        let mut svg = SVGRegionDebug::new(fname)?;

        for strip in strips {
            svg.dump_strip(strip)?;
        }

        Ok(())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn dump_strip(&mut self, strip: &PixelRun) -> Result<(), std::io::Error> {
        let d = format!("M {},{} H {}", strip.min_x, strip.row, strip.max_x + 1);
        let svg =
            format!(r#"<path d="{d}" style="fill:none; stroke:#000; stroke-width: 0.2px"/>\n"#,);

        self.f.write_all(svg.as_bytes())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn dump_regions(
        regions: &[FloodStitchRegion],
        fname: &str,
        scale_info: &Option<ScaleInfo>,
    ) -> Result<(), std::io::Error> {
        let mut svg = SVGRegionDebug::new(fname)?;

        for (i, region) in regions.iter().enumerate() {
            svg.dump_region(region, Some(&format!("{i}",)), scale_info)?;
        }

        Ok(())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    /// # Panics
    ///
    /// if scalar value conversions malfunction
    #[allow(clippy::cast_precision_loss)]
    pub fn dump_region(
        &mut self,
        region: &FloodStitchRegion,
        label: Option<&str>,
        scale_info: &Option<ScaleInfo>,
    ) -> Result<(), std::io::Error> {
        let mut d: String = String::from("M");

        let x_func: Box<dyn Fn(f32) -> f32> = match scale_info {
            None => Box::new(|x| x),
            Some(si) => {
                let xs = si.x;
                Box::new(move |x| x * xs)
            }
        };

        for i in 0..region.x_spans.len() {
            write!(
                &mut d,
                " {},{}",
                x_func(region.x_spans[i].0 as f32),
                region.min_row + i32::try_from(i).expect("wrap")
            )
            .unwrap();
        }
        for i in (0..region.x_spans.len()).rev() {
            write!(
                &mut d,
                " {},{}",
                x_func(region.x_spans[i].1 as f32),
                region.min_row + i32::try_from(i).expect("wrap")
            )
            .unwrap();
        }
        d.push_str(" Z");

        let mut svg = format!(
            r#"<path d="{d}" style="fill:none; stroke:#000; stroke-width: 0.8px; stroke-linejoin: round"/>\n"#,
        );

        if let Some(label) = label {
            let (x, y) = region.debug_diagram_middle();
            let svg2 = format!(
                r#"<text x="{}" y="{y}" style="fill:#0c0; stroke:none; font-family: serif; font-size: 8px">{label}</text>"#,
                x_func(x),
            );
            svg.push_str(&svg2);
        }

        self.f.write_all(svg.as_bytes())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn dump_flood_plan(
        &mut self,
        plan: &FloodStitchIdea,
        scale_info: &Option<ScaleInfo>,
    ) -> Result<(), std::io::Error> {
        let d = format!("M{}", Self::flood_plan_recurse(plan, scale_info).0);

        let path =
            format!(r#"<path style="fill:none; stroke:#00f; stroke-width:2px" d="{d}"/>\n"#,);

        self.f.write_all(path.as_bytes())
    }

    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn flood_plan_recurse(
        plan: &FloodStitchIdea,
        scale_info: &Option<ScaleInfo>,
    ) -> (String, String) {
        let x_func = ScaleInfo::x_func_for(scale_info);
        let (x, y) = plan.region.debug_diagram_middle();
        let mut d = format!(" {},{}", x_func(x), y);
        let mut retro = String::new();
        for (i, subplan) in plan.predecessors.iter().enumerate() {
            d.push_str(&retro);
            let (outgoing, retro2) = Self::flood_plan_recurse(subplan, scale_info);
            retro = format!("{} {},{}", retro2, x_func(x), y + 5. * i as f32);
            d.push_str(&outgoing);
        }
        for i in 0..plan.successors.len() {
            let subplan = &plan.successors[i];
            d.push_str(&retro);
            let (outgoing, retro_) = Self::flood_plan_recurse(subplan, scale_info);
            retro = format!("{} {},{}", retro_, x_func(x), y + 5. * i as f32);
            d.push_str(&outgoing);
        }
        (d, retro)
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn finish(&mut self) -> Result<(), std::io::Error> {
        //self.f.write(b"<rect x=\"0\" y=\"0\" width=\"100\" height=\"100\"/>\n")?;
        self.f.write_all(b"</svg>\n")?;
        self.finished = true;

        println!("wrote {}", self.fname);

        Ok(())
    }
}

impl Drop for SVGRegionDebug {
    fn drop(&mut self) {
        let _ = self.finish(); // ignore Result
    }
}

//

pub trait CanyonDiagnostic {
    fn log_ray(&mut self, alpha: (f32, f32), dos: (f32, f32));
    fn set_start_point<F>(&mut self, geom: &CanyonGeometry, xy: (f32, f32), map: F)
    where
        F: Fn((f32, f32)) -> (f32, f32);
    fn log_one_stitch(&mut self, start: (f32, f32), end: (f32, f32));
    #[allow(clippy::too_many_arguments)]
    fn flag_doom(
        &mut self,
        message: &str,
        geom: &CanyonGeometry,
        subrow: usize,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        x2: f32,
    );
}

#[must_use]
pub struct SVGCanyonDiagram {
    file: Option<File>,
    fname: String,
}

impl SVGCanyonDiagram {
    pub fn none() -> SVGCanyonDiagram {
        SVGCanyonDiagram {
            file: None,
            fname: String::from("no file at all"),
        }
    }

    /// # Panics
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn new(fname: &str) -> SVGCanyonDiagram {
        let mut file = File::create(fname).ok();
        if let Some(fh) = file.as_mut() {
            fh.write_all(embroidery_stitcher::svg_header(1000, 1000).as_bytes())
                .unwrap_or_else(|_| panic!("failed to write to {}", fname));
        }
        SVGCanyonDiagram {
            file,
            fname: String::from(fname),
        }
    }

    /// # Panics
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn draw_canyon<F>(&mut self, geom: &CanyonGeometry, xy: (f32, f32), map: F)
    where
        F: Fn((f32, f32)) -> (f32, f32),
    {
        if let Some(fh) = self.file.as_mut() {
            SVGCanyonDiagram::draw_canyon_(fh, geom, xy, map)
                .unwrap_or_else(|_| panic!("failed to write to {}", self.fname));
        }
    }

    pub fn points_to_path<I>(xy_iter: I) -> String
    where
        I: IntoIterator<Item = (f32, f32)>,
    {
        use std::fmt::Write;
        let mut rval = String::new();
        for xy in xy_iter {
            write!(&mut rval, " {},{}", xy.0, xy.1).unwrap();
        }
        rval
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    ///
    /// # Panics
    ///
    /// if scalar value conversions malfunction
    pub fn draw_canyon_<F>(
        fh: &mut File,
        geom: &CanyonGeometry,
        xy: (f32, f32),
        map: F,
    ) -> Result<(), Error>
    where
        F: Fn((f32, f32)) -> (f32, f32),
    {
        fh.write_all(b"<g>\n")?;

        let row_x_mapper = |(row, x): (usize, i32)| {
            let y = i32::try_from(row).expect("wrap") + geom.min_row;
            #[allow(clippy::cast_precision_loss)]
            map((x as f32, y as f32))
        };

        let mut d = String::from("M");
        d.push_str(&SVGCanyonDiagram::points_to_path(
            geom.x_spans
                .iter()
                .enumerate()
                .map(|(row, x_span)| (row, x_span.0))
                .map(row_x_mapper),
        ));
        d.push_str(&SVGCanyonDiagram::points_to_path(
            geom.x_spans
                .iter()
                .enumerate()
                .rev()
                .map(|(row, x_span)| (row, x_span.1))
                .map(row_x_mapper),
        ));
        d.push_str(" Z");

        let style = "fill:none; stroke:#000; stroke-width:0.5px";
        fh.write_all(format!("<path style=\"{style}\" d=\"{d}\"/>\n",).as_bytes())?;

        {
            let (x, y) = (xy.0, -xy.1);
            let style = "fill:none; stroke:#f00; stroke-width:0.3px";
            let (r, _) = map((3.0, 3.0));
            fh.write_all(
                format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" style=\"{style}\" />\n",)
                    .as_bytes(),
            )?;
        }

        fh.write_all(b"</g>\n")?;

        Ok(())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn another_circle_raw(&mut self, xy: (f32, f32), stroke_color: &str) -> Result<(), Error> {
        if let Some(fh) = self.file.as_mut() {
            SVGCanyonDiagram::another_circle_raw_(fh, xy, stroke_color)?;
        }
        Ok(())
    }

    /// the y coordinate is inverted, because SVG.
    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn another_circle_raw_(
        fh: &mut File,
        xy: (f32, f32),
        stroke_color: &str,
    ) -> Result<(), Error> {
        let style = format!("fill:none; stroke:{stroke_color}; stroke-width:0.03px",);
        let r = 0.3;
        fh.write_all(
            format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" style=\"{}\" />\n",
                xy.0, -xy.1, r, style
            )
            .as_bytes(),
        )?;
        Ok(())
    }

    /// # Panics
    /// if the I/O fails
    pub fn finish(&mut self) {
        if let Some(fh) = self.file.as_mut() {
            println!("writing {}", self.fname);
            fh.write_all(b"</svg>\n").expect("failed to write");
        }
    }
}

impl CanyonDiagnostic for SVGCanyonDiagram {
    fn log_ray(&mut self, alpha: (f32, f32), dos: (f32, f32)) {
        let _ = self.another_circle_raw(alpha, "#0f0");
        let _ = self.another_circle_raw(dos, "#c0f");
    }

    fn set_start_point<F>(&mut self, geom: &CanyonGeometry, xy: (f32, f32), map: F)
    where
        F: Fn((f32, f32)) -> (f32, f32),
    {
        self.draw_canyon(geom, xy, map);
    }

    fn log_one_stitch(&mut self, _start: (f32, f32), _end: (f32, f32)) {
        // XXX todo
    }

    fn flag_doom(
        &mut self,
        _message: &str,
        _geom: &CanyonGeometry,
        _subrow: usize,
        _x0: f32,
        _y0: f32,
        _x1: f32,
        _y1: f32,
        _x2: f32,
    ) {
        // XXX do I care?
    }
}

impl Drop for SVGCanyonDiagram {
    fn drop(&mut self) {
        self.finish();
    }
}

//

#[must_use]
pub struct NoCanyonDiagram {}

impl NoCanyonDiagram {
    pub fn new() -> NoCanyonDiagram {
        NoCanyonDiagram {}
    }
}

impl CanyonDiagnostic for NoCanyonDiagram {
    fn log_ray(&mut self, _alpha: (f32, f32), _dos: (f32, f32)) {}

    fn set_start_point<F>(&mut self, _geom: &CanyonGeometry, _xy: (f32, f32), _map: F)
    where
        F: Fn((f32, f32)) -> (f32, f32),
    {
    }

    fn log_one_stitch(&mut self, _start: (f32, f32), _end: (f32, f32)) {}

    fn flag_doom(
        &mut self,
        _message: &str,
        _geom: &CanyonGeometry,
        _subrow: usize,
        _x0: f32,
        _y0: f32,
        _x1: f32,
        _y1: f32,
        _x2: f32,
    ) {
    }
}

impl Default for NoCanyonDiagram {
    fn default() -> Self {
        Self::new()
    }
}
