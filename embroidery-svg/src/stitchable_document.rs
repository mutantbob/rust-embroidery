use crate::*;
use filler::{BoolImage, RGBImage, StitchFillPlan};
use jni::JNIEnv;
use maybe_owned::MaybeOwned;
use std::cell::RefCell;

/// This exists to wrap up stitching parameters that are usually common across a project.
/// It then provides methods with a smaller argument count for converting individual shapes into stitches.
pub struct SVGStitchableDocument<'a, 'b, 'c> {
    pub svg: MaybeOwned<'b, ParsedSVGThingy<'a>>,
    /// line pitch, a.k.a. y_scale
    pub pitch: f32,
    pub x_scale: f32,
    pub erode: i32,
    pub transform_factory: TransformFactory,
    pub stitch_fill_plan: StitchFillPlan,
    pub ppm_tag: RefCell<Box<dyn TagSupplier + 'c>>,
}

pub trait TagSupplier {
    fn next_tag(&mut self) -> Option<String>;
}

/*impl<'a, S: 'a> SimpleTagSupplier for S
where
    &'a S: Into<String>,
{
    fn next_tag(&self) -> Option<String> {
        let x: String = self.into();
        Some(x)
    }
}*/

impl TagSupplier for String {
    fn next_tag(&mut self) -> Option<String> {
        let x = self.clone();
        Some(x)
    }
}

impl TagSupplier for &String {
    fn next_tag(&mut self) -> Option<String> {
        let x = self.clone();
        Some(x)
    }
}

impl TagSupplier for &str {
    fn next_tag(&mut self) -> Option<String> {
        let x = self.to_string();
        Some(x)
    }
}

impl<'a, 'b, 'c> SVGStitchableDocument<'a, 'b, 'c> {
    pub fn new<F: TagSupplier + 'c>(
        svg: impl Into<MaybeOwned<'b, ParsedSVGThingy<'a>>>,
        x_scale: f32,
        erode: i32,
        transform_factory: TransformFactory,
        stitch_fill_plan: StitchFillPlan,
        ppm_tag: F,
    ) -> Self {
        Self {
            svg: svg.into(),
            pitch: stitch_fill_plan.pitch,
            x_scale,
            erode,
            transform_factory,
            stitch_fill_plan,
            ppm_tag: RefCell::new(Box::new(ppm_tag)),
        }
    }

    pub fn stitch(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: &str,
        prev_xy: Option<(f32, f32)>,
        restrict_l2r: Option<bool>,
        do_baste_maze: bool,
    ) -> Result<Vec<(f32, f32)>, jni::errors::Error> {
        self.stitch_postprocessed(
            env,
            theta_cw,
            svg_element_name,
            prev_xy,
            restrict_l2r,
            do_baste_maze,
            |x| x,
        )
    }

    pub fn stitch_postprocessed(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: &str,
        prev_xy: Option<(f32, f32)>,
        restrict_l2r: Option<bool>,
        do_baste_maze: bool,
        postprocess_image: impl Fn(RGBImage) -> RGBImage,
    ) -> Result<Vec<(f32, f32)>, jni::errors::Error> {
        let (rtr, img) = self.image_for(env, theta_cw, svg_element_name)?;

        let img = postprocess_image(img);
        let img = BoolImage::equals(&img, (0, 0, 255));

        let cfg = filler::ImageStitchParams {
            plan: self.stitch_fill_plan.clone(),
            x_scale: self.x_scale,
            restrict_l2r,
            do_baste_maze,
        };

        let stitches = filler::image_to_stitches(&cfg, &img, prev_xy);

        let stitch_points: Vec<_> = stitches
            .map(rtr.unrotator2(self.x_scale, self.pitch)?)
            .collect();
        Ok(stitch_points)
    }

    pub fn image_for(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: &str,
    ) -> Result<(RenderTargetRect<'a>, RGBImage), jni::errors::Error> {
        let (rtr, xform) = self.transform_factory.transform_for_me(env, theta_cw)?;
        let rgbs = self
            .svg
            .pixelsWhatever(&rtr, svg_element_name, self.erode, &xform)?;
        let rgbs = transmute_i8_to_u8(&rgbs);

        if let Some(ppm_tag) = self.ppm_tag.borrow_mut().next_tag() {
            let ppm_name = format!("/tmp/embroidery/{}.ppm", ppm_tag);
            println!("saving {ppm_name}",);
            let _ = filler::save_as_PPM(
                self.transform_factory.ncols,
                self.transform_factory.nrows,
                &rgbs,
                &ppm_name,
            );
        }

        let img = RGBImage::new(
            self.transform_factory.ncols,
            self.transform_factory.nrows,
            rgbs,
        );
        Ok((rtr, img))
    }

    pub fn render_target_rect(
        &self,
        jni_env: &mut JNIEnv<'a>,
        theta_cw: f32,
    ) -> Result<RenderTargetRect<'a>, jni::errors::Error> {
        Ok(self
            .transform_factory
            .transform_for_me(jni_env, theta_cw)?
            .0)
    }

    pub fn affine_transform(
        &self,
        jni_env: &mut JNIEnv<'a>,
        theta_cw: f32,
    ) -> Result<AffineTransform<'a>, jni::errors::Error> {
        Ok(self
            .transform_factory
            .transform_for_me(jni_env, theta_cw)?
            .1)
    }
}

//

/// This stores the parameters necessary to construct a [`RenderTargetRect`] and [`AffineTransform`] for use by the various methods that convert SVG objects to stitches.
/// # See
/// * [#transform_for_me()]
pub struct TransformFactory {
    pub ncols: i32,
    pub nrows: i32,
    pub svg_width: f32,
    pub svg_height: f32,
    pub hoop_width: f32,
    pub hoop_height: f32,
    pub cx: f32,
    pub cy: f32,
}

impl TransformFactory {
    pub fn from_rtr(
        width: i32,
        height: i32,
        _theta_cw: f32,
        cx: f32,
        cy: f32,
        (hoop_width, hoop_height): (f32, f32),
    ) -> Self {
        Self {
            ncols: width,
            nrows: height,
            hoop_width,
            hoop_height,
            svg_width: hoop_width,
            svg_height: hoop_height,
            cx: cx,
            cy: cy,
        }
    }
}

impl TransformFactory {
    pub fn simple(x_scale: f32, y_scale: f32, x_mm: f32, y_mm: f32) -> Self {
        Self::with_center(x_scale, y_scale, x_mm, y_mm, x_mm / 2.0, y_mm / 2.0)
    }

    pub fn with_center(x_scale: f32, y_scale: f32, x_mm: f32, y_mm: f32, cx: f32, cy: f32) -> Self {
        let nrows = (y_mm / y_scale).ceil() as i32;
        let ncols = (x_mm / x_scale).ceil() as i32;
        TransformFactory {
            ncols,
            nrows,
            hoop_width: x_mm,
            hoop_height: y_mm,
            svg_width: x_mm,
            svg_height: y_mm,
            cx,
            cy,
        }
    }

    pub fn scaled_with_center(
        x_scale: f32,
        y_scale: f32,
        svg_width: f32,
        svg_height: f32,
        hoop_width: f32,
        hoop_height: f32,
        cx: f32,
        cy: f32,
    ) -> Self {
        let nrows = (hoop_height / y_scale).ceil() as i32;
        let ncols = (hoop_width / x_scale).ceil() as i32;
        TransformFactory {
            ncols,
            nrows,
            hoop_width,
            hoop_height,
            svg_width,
            svg_height,
            cx,
            cy,
        }
    }

    pub fn scaled(
        x_scale: f32,
        y_scale: f32,
        svg_width: f32,
        svg_height: f32,
        hoop_width: f32,
        hoop_height: f32,
    ) -> Self {
        /*  let ncols = (hoop_width / x_scale).floor() as i32; // XXX
        let nrows = (hoop_height / y_scale).floor() as i32; // XXX

        TransformFactory {
            ncols,
            nrows,
            hoop_width,
            hoop_height,
            cx: svg_width / 2.0,
            cy: svg_height / 2.0,
        };*/
        Self::scaled_with_center(
            x_scale,
            y_scale,
            svg_width,
            svg_height,
            hoop_width,
            hoop_height,
            svg_width * 0.5,
            svg_height * 0.5,
        )
    }

    pub fn transform_for_me<'a>(
        &self,
        jni_env: &mut JNIEnv<'a>,
        theta: f32,
    ) -> Result<(RenderTargetRect<'a>, AffineTransform<'a>), jni::errors::Error> {
        let rtr = RenderTargetRect::new(jni_env, self.ncols, self.nrows, theta, self.cx, self.cy)?;
        let xform = rtr.affineFor(f64::from(self.svg_width), f64::from(self.svg_height))?;

        Ok((rtr, xform))
    }
}

//

pub struct SequenceTagSupplier {
    prefix: String,
    cursor: u32,
}

impl SequenceTagSupplier {
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
            cursor: 1,
        }
    }
}

impl TagSupplier for SequenceTagSupplier {
    fn next_tag(&mut self) -> Option<String> {
        let rval = format!("{}{}", self.prefix, self.cursor);
        self.cursor += 1;
        Some(rval)
    }
}
