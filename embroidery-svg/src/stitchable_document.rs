use crate::*;
use filler::{BoolImage, RGBImage, StitchFillPlan};
use jni::JNIEnv;
use maybe_owned::MaybeOwned;

/// This exists to wrap up stitching parameters that are usually common across a project.
/// It then provides methods with a smaller argument count for converting individual shapes into stitches.
pub struct SVGStitchableDocument<'a, 'b> {
    pub svg: MaybeOwned<'b, ParsedSVGThingy<'a>>,
    pub pitch: f32,
    pub x_scale: f32,
    pub erode: i32,
    pub transform_factory: TransformFactory,
    pub stitch_fill_plan: StitchFillPlan,
    pub ppm_tag: String,
}

impl<'a, 'b> SVGStitchableDocument<'a, 'b> {
    pub fn new(
        svg: impl Into<MaybeOwned<'b, ParsedSVGThingy<'a>>>,
        x_scale: f32,
        erode: i32,
        transform_factory: TransformFactory,
        stitch_fill_plan: StitchFillPlan,
        ppm_tag: impl Into<String>,
    ) -> Self {
        Self {
            svg: svg.into(),
            pitch: stitch_fill_plan.pitch,
            x_scale,
            erode,
            transform_factory,
            stitch_fill_plan,
            ppm_tag: ppm_tag.into(),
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

        let ppm_name = format!("/tmp/embroidery/{}.ppm", self.ppm_tag);
        println!("saving {ppm_name}",);
        let _ = filler::save_as_PPM(
            self.transform_factory.ncols,
            self.transform_factory.nrows,
            &rgbs,
            &ppm_name,
        );

        let img = RGBImage::new(
            self.transform_factory.ncols,
            self.transform_factory.nrows,
            rgbs,
        );
        Ok((rtr, img))
    }
}

//

pub struct TransformFactory {
    pub ncols: i32,
    pub nrows: i32,
    pub svg_width: f32,
    pub svg_height: f32,
    pub cx: f32,
    pub cy: f32,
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
            svg_width: x_mm,
            svg_height: y_mm,
            cx,
            cy,
        }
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
