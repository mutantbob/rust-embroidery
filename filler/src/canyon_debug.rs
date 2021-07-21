use canyon_navigator::CanyonGeometry;
use sha2::Digest;
use std::fmt::Write as W2;
use std::fs::File;
use std::io::Write as W1;
use std::path::Path;
use svg_diag::CanyonDiagnostic;

pub struct SVGCanyonDebug {
    //serial: usize,
    svg: String,
    message: Option<String>,
    canyon: String,
    doomed: bool,
}

impl SVGCanyonDebug {
    pub fn new() -> SVGCanyonDebug {
        SVGCanyonDebug {
            svg: String::from(""),
            canyon: String::from("M"),
            doomed: false,
            message: None,
        }
    }

    pub fn finish(&mut self) {
        if self.doomed & &(!self.svg.is_empty() || !self.canyon.is_empty()) {
            let mut hasher = sha2::Sha256::new();

            let mut payload = String::new();

            self.write_diagram(&mut payload).unwrap();

            Digest::update(&mut hasher, payload.as_bytes());
            let digest = hasher.finalize();

            //let serial = DEBUG_SERIAL.fetch_add(1, Ordering::SeqCst);

            let slice = &digest[..8];
            let fname = format!("/tmp/canyon-debug{}.svg", hex::encode(slice));
            //println!("attempting to create {}", &fname);
            let mut file = File::create(Path::new(&fname)).ok();

            if let Some(fh) = file.as_mut() {
                write!(fh, "{}", payload)
                    .unwrap_or_else(|_| panic!("failed to write to {}", &fname));
            }
        }
    }

    fn write_diagram(&mut self, fh: &mut dyn std::fmt::Write) -> Result<(), std::fmt::Error> {
        write!(
            fh,
            "{}\n{}\n{}\n",
            embroidery_stitcher::svg_header(100, 100),
            self.svg,
            self.message.as_ref().unwrap()
        )?;

        let style = "stroke:#f00; stroke-width:0.2; fill:none; stroke-linecap:round";
        writeln!(fh, "<path style=\"{}\" d=\"{}\"/>", style, &self.canyon)?;

        writeln!(fh, "</svg>")
    }

    fn x_spans_as_svg<F>(&self, geom: &CanyonGeometry, map: F) -> String
    where
        F: Fn((f32, f32)) -> (f32, f32),
    {
        let style = "stroke:#000; stroke-width:.1; fill:none; stroke-linecap: round";

        let mut path = String::new();
        let row0 = geom.min_row;
        for (i, span) in geom.x_spans.iter().enumerate() {
            let (x1, y1) = map((span.0 as f32, (row0 + i as i32) as f32));
            let (x2, y2) = map((span.1 as f32, (row0 + i as i32) as f32));
            write!(path, "M {},{} {},{} ", x1, y1, x2, y2).unwrap();
        }

        format!("<path style=\"{}\" d=\"{}\"/>", style, path)
    }
}

impl CanyonDiagnostic for SVGCanyonDebug {
    fn log_ray(&mut self, _alpha: (f32, f32), _dos: (f32, f32)) {
        // XXX todo
    }

    fn set_start_point<F>(&mut self, geom: &CanyonGeometry, xy: (f32, f32), map: F)
    where
        F: Fn((f32, f32)) -> (f32, f32),
    {
        self.svg.push_str(&self.x_spans_as_svg(geom, map));

        let (x1, y1) = (xy.0, -xy.1); //map(xy);
        write!(self.canyon, " {},{}", x1, y1).unwrap();
    }

    fn log_one_stitch(&mut self, _start: (f32, f32), (x1, y1_emb): (f32, f32)) {
        let y1_svg = -y1_emb;
        write!(self.canyon, " {},{}", x1, y1_svg).unwrap();
    }

    fn flag_doom(
        &mut self,
        message: &str,
        _geom: &CanyonGeometry,
        _subrow: usize,
        x0: f32,
        y0: f32,
        _x1: f32,
        _y1: f32,
        _x2: f32,
    ) {
        self.doomed = true;

        let mut message_svg = String::new();
        let y0b = -y0 + 5.;
        write!(
            message_svg,
            r#"<path style="{}" d="M {},{} {},{}"/>\n"#,
            "stroke:#00f; stroke-width:0.1; fill:none", x0, -y0, x0, y0b
        )
        .unwrap();
        write!(
            message_svg,
            r#"<text x="{}" y="{}" style="{}">{}</text>\n"#,
            x0, y0b, "stroke:none; fill:#40f; font-size: 1px", message
        )
        .unwrap();
        self.message = Some(message_svg);
    }
}

impl Drop for SVGCanyonDebug {
    fn drop(&mut self) {
        self.finish()
    }
}

impl Default for SVGCanyonDebug {
    fn default() -> Self {
        Self::new()
    }
}
