#![allow(clippy::enum_glob_use)]
use std::convert::TryFrom;
use std::fmt::Write as W2;
use std::fs::File;
use std::io::ErrorKind::*;
use std::io::Write;
use std::io::{Error, ErrorKind};
use std::os::unix::ffi::OsStrExt;
use svg_parser::SVGParser;

pub mod svg_parser;

#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn svg_header(w: i32, h: i32) -> String {
    let header = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
    <svg
   xmlns:dc="http://purl.org/dc/elements/1.1/"
   xmlns:cc="http://creativecommons.org/ns#"
   xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
   xmlns:svg="http://www.w3.org/2000/svg"
   xmlns="http://www.w3.org/2000/svg"
   xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd"
   xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
   width="{w}mm"
   height="{h}mm"
   viewBox="0 0 {w} {h}"
   version="1.1">
"#,
    );

    let win_w = 1600;
    let win_h = 800;
    let ui_pixels = (625, 220); // this compensates for the pixels consumed by the inkscape UI
    let dots_per_mm = 96. / 25.4;
    let zoom: f32 = ((win_w - ui_pixels.0) as f32 / w as f32)
        .min((win_h - ui_pixels.1) as f32 / h as f32)
        / dots_per_mm;
    let cx = w as f32 / 2.0 * dots_per_mm;
    let cy = h as f32 / 2.0 * dots_per_mm;
    let named_view = format!(
        r##"<sodipodi:namedview
     id="base"
     pagecolor="#ffffff"
     bordercolor="#666666"
     borderopacity="1.0"
     inkscape:pageopacity="0.0"
     inkscape:pageshadow="2"
     inkscape:zoom="{zoom}"
     inkscape:cx="{cx}"
     inkscape:cy="{cy}"
     inkscape:document-units="mm"
     inkscape:current-layer="layer1"
     showgrid="false"
     inkscape:window-width="{win_w}"
     inkscape:window-height="{win_h}"
     inkscape:window-x-z="0"
     inkscape:window-y-z="0"
     inkscape:window-maximized="0" >
     <inkscape:grid type="xygrid"/>
     </sodipodi:namedview>
"##,
    );

    [header, named_view].concat()
}

#[derive(Clone)]
#[must_use]
pub struct ThreadColor {
    #[allow(dead_code)]
    idx: i32,
    r: u8,
    g: u8,
    b: u8,
    label: String,
}

impl ThreadColor {
    pub fn new(idx: i32, r: u8, g: u8, b: u8, label: &str) -> ThreadColor {
        ThreadColor {
            idx,
            r,
            g,
            b,
            label: String::from(label),
        }
    }

    #[must_use]
    pub fn csv_vec(&self, i: i32) -> Vec<String> {
        vec![
            String::from("$"),
            (1 + i).to_string(),
            self.r.to_string(),
            self.g.to_string(),
            self.b.to_string(),
            self.label.clone(),
            String::new(),
        ]
    }

    #[must_use]
    pub fn as_hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

//
//

pub trait StitchSink {
    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    fn stitch(&mut self, xy: (f32, f32)) -> Result<(), Error>;

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    fn stitch_multi_iter<I>(&mut self, stitches: I, trim_first: bool) -> Result<(), Error>
    where
        I: IntoIterator<Item = (f32, f32)>,
    {
        let mut iter = stitches.into_iter();
        if trim_first {
            if let Some(xy) = iter.next() {
                self.trim(xy)?;
                self.stitch(xy)?;
            }
        }
        for xy in iter {
            self.stitch(xy)?;
        }

        Ok(())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    fn jump(&mut self, xy: (f32, f32)) -> Result<(), Error>;

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    fn trim(&mut self, xy: (f32, f32)) -> Result<(), Error>;

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    fn next_color(&mut self) -> Result<(), Error>;

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    fn finish(&mut self) -> Result<(), Error>;
}

//
//

pub struct EmbroideryStitcher {
    colors: Vec<ThreadColor>,

    csv_fname: String,
    pub csv_stream: File,
    color_index: usize,

    svg_fname: Option<String>,
    svg_stream: std::io::Result<File>,
    svg_path: String,
    pub stroke_width: f32,

    last_xy: (f32, f32),
    finished: bool,
}

impl EmbroideryStitcher {
    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    /// # Panics
    ///
    /// if scalar value conversions malfunction
    pub fn new(
        colors: Vec<ThreadColor>,
        csv_fname: &str,
    ) -> Result<EmbroideryStitcher, std::io::Error> {
        maybe_make_parent(csv_fname)?;
        let mut f = File::create(csv_fname)?;

        f.write_all(EmbroideryStitcher::csv_header().as_bytes())?;
        f.write_all("\"#\",\"[THREAD_NUMBER]\",\"[RED]\",\"[GREEN]\",\"[BLUE]\",\"[DESCRIPTION]\",\"[CATALOG_NUMBER]\"\n"
            .as_bytes())?;

        let kind = std::io::ErrorKind::NotConnected;
        let svg_error = std::io::Error::new(kind, "svg file not specified");
        let mut rval = EmbroideryStitcher {
            colors,
            csv_fname: String::from(csv_fname),
            csv_stream: f,
            finished: false,
            svg_fname: None,
            svg_stream: Err(svg_error),
            svg_path: String::new(),
            stroke_width: 0.3,
            last_xy: (0., 0.),
            color_index: 0,
        };

        for i in 0..rval.colors.len() {
            let vec = rval.colors[i].csv_vec(i32::try_from(i).expect("wrap"));
            rval.output_csv_(vec)?;
        }
        rval.output_csv_(vec![
            String::from("#"),
            String::from("[COMMAND]"),
            String::from("[X]"),
            String::from("[Y]"),
        ])?;
        Ok(rval)
    }

    #[must_use]
    pub fn csv_header() -> &'static str {
        r##""#","Embroidermodder 2 CSV Embroidery File"
"#","http://embroidermodder.github.io"

"#","General Notes:"
"#","This file can be read by Excel or LibreOffice as CSV (Comma Separated Value) or with a text editor."
"#","Lines beginning with # are comments."
"#","Lines beginning with > are variables: [VAR_NAME], [VAR_VALUE]"
"#","Lines beginning with $ are threads: [THREAD_NUMBER], [RED], [GREEN], [BLUE], [DESCRIPTION], [CATALOG_NUMBER]"
"#","Lines beginning with * are stitch entries: [STITCH_TYPE], [X], [Y]"

"#","Stitch Entry Notes:"
"#","STITCH instructs the machine to move to the position [X][Y] and then make a stitch."
"#","JUMP instructs the machine to move to the position [X][Y] without making a stitch."
"#","TRIM instructs the machine to cut the thread before moving to the position [X][Y] without making a stitch."
"#","COLOR instructs the machine to stop temporarily so that the user can change to a different color thread before resuming."
"#","END instructs the machine that the design is completed and there are no further instructions."
"#","UNKNOWN encompasses instructions that may not be supported currently."
"#","[X] and [Y] are absolute coordinates in millimeters (mm)."
"##
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn set_svg_auto(&mut self) -> Result<(), Error> {
        if self.csv_fname.to_ascii_lowercase().ends_with(".csv") {
            let len = self.csv_fname.len();
            let basename = &self.csv_fname[..len - 4];
            let svg_fname = format!("{basename}.svg",);
            self.set_svg(&svg_fname)
        } else {
            Err(Error::new(
                ErrorKind::InvalidInput,
                format!("unable to guess SVG filename from {}", self.csv_fname),
            ))
        }
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn set_svg(&mut self, fname: &str) -> Result<(), Error> {
        self.svg_fname = Some(String::from(fname));
        let mut fh = File::create(fname)?;

        fh.write_all(svg_header(100, 100).as_bytes())?;
        fh.write_all(b"<g transform=\"translate(0,0)\">\n")?;

        self.svg_stream = Ok(fh);

        Ok(())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn maybe_close_svg(&mut self) -> Result<(), Error> {
        self.maybe_emit_svg_path()?;

        let mut wipe = false;
        if let Ok(ref mut fh) = self.svg_stream {
            fh.write_all(b"</g>\n</svg>\n")?;
            println!(
                "wrote {}",
                match self.svg_fname.as_ref() {
                    Some(x) => x,
                    None => "?*?",
                }
            );
            wipe = true;
        }
        if wipe {
            self.svg_stream = Err(std::io::Error::new(NotConnected, "was closed"));
        }

        Ok(())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    /// # Panics
    /// if we run out of colors
    pub fn maybe_emit_svg_path(&mut self) -> Result<(), Error> {
        if let Ok(ref mut fh) = self.svg_stream {
            assert!(
                self.color_index < self.colors.len(),
                "not enough colors in EmbroideryStitch ( {} >= {} )",
                self.color_index,
                self.colors.len()
            );
            let color = &self.colors[self.color_index];
            let cspec = color.as_hex();
            let svg = format!("<path d=\"{}\" style=\"stroke:{}; stroke-width: {}px; fill:none; stroke-linejoin:round\"/>\n",
                              self.svg_path, cspec, self.stroke_width);
            fh.write_all(svg.as_bytes())?;
            self.svg_path = String::new();
        }

        Ok(())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn output_csv(
        &mut self,
        cmd: &str,
        stitch_type: &str,
        x: f32,
        y: f32,
    ) -> Result<(), Error> {
        let line = format!("\"{cmd}\", \"{stitch_type}\", \"{x}\", \"{y}\"",);

        self.csv_stream.write_all(line.as_bytes())?;
        self.csv_stream.write_all(b"\n")?;

        Ok(())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn output_csv_(&mut self, elements: Vec<String>) -> Result<(), Error> {
        let mut quoted = Vec::new();
        for s in elements {
            quoted.push(format!("\"{s}\"",));
        }
        let line = quoted.join(",");
        self.csv_stream.write_all(line.as_bytes())?;
        self.csv_stream.write_all(b"\n")?;

        Ok(())
    }

    /// # Errors
    ///
    /// if the file I/O calls malfunction, they get propagated.
    pub fn stitch_svg_path(
        &mut self,
        map: &dyn Fn((f32, f32)) -> (f32, f32),
        path: String,
    ) -> Result<(), Error> {
        use svg_parser::SVGPathOp::*;
        let sp = SVGParser::new(path);

        for op in sp {
            match op {
                Move(x, y) => {
                    self.jump(map((x, -y)))?;
                }
                LineTo(x, y) => {
                    self.stitch(map((x, -y)))?;
                }
                ClosePath(x, y) => {
                    self.stitch(map((x, -y)))?;
                }
            }
        }
        Ok(())
    }
}

impl StitchSink for EmbroideryStitcher {
    fn stitch(&mut self, (x, y): (f32, f32)) -> Result<(), Error> {
        self.last_xy = (x, y);
        self.output_csv("*", "STITCH", x, y)?;

        if self.svg_stream.is_ok() {
            if self.svg_path.is_empty() {
                self.svg_path = String::from("M");
            }
            write!(&mut self.svg_path, " {},{}", x, -y).unwrap();
        }

        Ok(())
    }

    fn jump(&mut self, (x, y): (f32, f32)) -> Result<(), Error> {
        self.last_xy = (x, y);
        self.output_csv("*", "JUMP", x, y)?;

        if self.svg_stream.is_ok() {
            write!(&mut self.svg_path, " M {}, {}", x, -y).unwrap();
        }

        Ok(())
    }

    fn trim(&mut self, (x, y): (f32, f32)) -> Result<(), Error> {
        self.last_xy = (x, y);
        self.output_csv("*", "TRIM", x, y)?;

        if self.svg_stream.is_ok() {
            write!(&mut self.svg_path, " M {}, {}", x, -y).unwrap();
        }

        Ok(())
    }

    fn next_color(&mut self) -> Result<(), Error> {
        let (x, y) = self.last_xy;
        self.output_csv("*", "COLOR", x, y)?;

        self.maybe_emit_svg_path()?;
        self.color_index += 1;

        assert!(
            self.color_index < self.colors.len(),
            "not enough thread colors {} >= {}",
            self.color_index,
            self.colors.len()
        );

        println!("color {} < {}", self.color_index, self.colors.len());

        Ok(())
    }

    fn finish(&mut self) -> Result<(), Error> {
        self.output_csv("*", "END", 0.0, 0.0)?;
        println!("wrote {}", self.csv_fname);

        self.maybe_close_svg()?;

        self.finished = true;

        Ok(())
    }
}

impl Drop for EmbroideryStitcher {
    fn drop(&mut self) {
        if !self.finished {
            if let Err(_e) = self.finish() {
                // XXX too lazy to figure out how to print a warning message
            }
        }
    }
}

//

#[allow(non_snake_case)]
#[must_use]
pub fn L2(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    (dx * dx + dy * dy).sqrt()
}

type Transform2D = dyn Fn((f32, f32)) -> (f32, f32);

#[must_use]
pub struct RotatedStitcher {
    pub base: EmbroideryStitcher,
    pub xform: Box<Transform2D>,

    pub alpha: Option<(f32, f32)>,
    pub beta: Option<(f32, f32)>,
}

impl RotatedStitcher {
    pub fn new(base: EmbroideryStitcher, xform: Box<Transform2D>) -> RotatedStitcher {
        RotatedStitcher {
            base,
            xform,
            alpha: None,
            beta: None,
        }
    }

    /// # Panics
    /// if `self.alpha.is_none()` or `self.beta.is_none()`
    pub fn debug_report(&self) {
        println!(
            "span = {} ; from {:?} to {:?}",
            L2(self.alpha.unwrap(), self.beta.unwrap()),
            self.alpha,
            self.beta,
        );
    }

    #[allow(clippy::collapsible_else_if)]
    fn update_span(&mut self, xy: (f32, f32)) {
        match self.alpha {
            None => self.alpha = Some(xy),
            Some(alpha) => match self.beta {
                None => self.beta = Some(xy),
                Some(beta) => {
                    let a = L2(xy, alpha);
                    let b = L2(xy, beta);
                    let c = L2(alpha, beta);

                    if a > c {
                        if b > a {
                            self.alpha = Some(xy);
                        } else {
                            self.beta = Some(xy);
                        }
                    } else {
                        if b > c {
                            self.alpha = Some(xy);
                        }
                    }
                }
            },
        }
    }
}

impl StitchSink for RotatedStitcher {
    fn stitch(&mut self, xy: (f32, f32)) -> Result<(), std::io::Error> {
        self.update_span(xy);

        self.base.stitch((*self.xform)(xy))
    }

    fn jump(&mut self, xy: (f32, f32)) -> Result<(), std::io::Error> {
        self.base.jump((*self.xform)(xy))
    }

    fn trim(&mut self, xy: (f32, f32)) -> Result<(), std::io::Error> {
        self.base.trim((*self.xform)(xy))
    }

    fn next_color(&mut self) -> Result<(), std::io::Error> {
        self.base.next_color()
    }

    fn finish(&mut self) -> Result<(), std::io::Error> {
        self.base.finish()
    }
}

//

/// # Errors
///
/// if the file I/O calls malfunction, they get propagated.
pub fn maybe_make_parent(csv_fname: &str) -> Result<(), std::io::Error> {
    if let Some(dir) = std::path::Path::new(csv_fname).parent() {
        if !dir.exists() {
            print!("creating ");
            std::io::stdout().write_all(dir.as_os_str().as_bytes())?;
            println!();
            std::fs::create_dir_all(dir)?;
        }
    }
    Ok(())
}

#[cfg(test)]
pub mod tests {

    use svg_parser::{SVGParser, SVGPathOp::*};
    //use std::io::stdout;
    //use std::io::Write;

    #[test]
    pub fn check_parse1() {
        //println!("check_parse1");
        //stdout().flush();
        let mut sp = SVGParser::new(String::from("m 2.5,-1.75 3,2.5 L 4,2 2.5,0.75 5.5,-1.75 4,-3 Z M 1,-2.5 1.5,-3 v 5 m -2,-0.5 V 2 H 0 V 1.5 Z m -3,-4.5 -1,1 v 3 l 1,1 h 1 l 1,-1 v -3 l -1,-1.000003 z"));

        assert_eq!(sp.next().unwrap(), Move(2.5, -1.75));
        assert_eq!(sp.next().unwrap(), LineTo(2.5 + 3.0, -1.75 + 2.5));
        assert_eq!(sp.next().unwrap(), LineTo(4.0, 2.0));
        assert_eq!(sp.next().unwrap(), LineTo(2.5, 0.75));
        assert_eq!(sp.next().unwrap(), LineTo(5.5, -1.75));
        assert_eq!(sp.next().unwrap(), LineTo(4.0, -3.0));
        assert_eq!(sp.next().unwrap(), ClosePath(2.5, -1.75));
        assert_eq!(sp.next().unwrap(), Move(1.0, -2.5));
        assert_eq!(sp.next().unwrap(), LineTo(1.5, -3.0));
        assert_eq!(sp.next().unwrap(), LineTo(1.5, -3.0 + 5.0));
        assert_eq!(sp.next().unwrap(), Move(1.5 - 2.0, -3.0 + 5.0 - 0.5));
        assert_eq!(sp.next().unwrap(), LineTo(-0.5, 2.0));
        assert_eq!(sp.next().unwrap(), LineTo(0.0, 2.0));
        assert_eq!(sp.next().unwrap(), LineTo(0.0, 1.5));
        assert_eq!(sp.next().unwrap(), ClosePath(-0.5, 1.5));
    }

    pub fn check_parse2() {
        print!("bacon");
        assert_eq!(2, 2);
    }
}
