use crate::*;
use filler::{BoolImage, RGBImage, StitchFillPlan};
use jni::JNIEnv;
use maybe_owned::MaybeOwned;
use std::error::Error;

/// This exists to wrap up stitching parameters that are usually common across a project.
/// It then provides methods with a smaller argument count for converting individual shapes into stitches.
pub struct SVGStitchableDocument<'a, 'b> {
    pub svg: MaybeOwned<'b, ParsedSVGThingy<'a>>,
    pub pitch: f32,
    pub erode: i32,
    pub transform_factory: TransformFactory,
    pub stitch_fill_plan: StitchFillPlan,
    pub ppm_tag: String,
}

impl<'a, 'b> SVGStitchableDocument<'a, 'b> {
    pub fn stitch(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: &str,
        prev_xy: Option<(f32, f32)>,
        restrict_l2r: Option<bool>,
        do_baste_maze: bool,
    ) -> Result<Vec<(f32, f32)>, Box<dyn Error>> {
        let (rtr, img) = self.image_for(env, theta_cw, svg_element_name)?;
        let cfg = filler::ImageStitchParams {
            plan: self.stitch_fill_plan.clone(),
            x_scale: self.pitch,
            restrict_l2r,
            do_baste_maze,
        };

        let stitches = filler::image_to_stitches(&cfg, &img, prev_xy);

        let stitch_points: Vec<_> = stitches
            .map(rtr.unrotator2(self.pitch, self.pitch)?)
            .collect();
        Ok(stitch_points)
    }

    fn image_for(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: &str,
    ) -> Result<(RenderTargetRect<'a>, BoolImage), Box<jni::errors::Error>> {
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

        let img = BoolImage::equals(
            &RGBImage::new(
                self.transform_factory.ncols,
                self.transform_factory.nrows,
                rgbs,
            ),
            (0, 0, 255),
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
}

impl TransformFactory {
    fn transform_for_me<'a>(
        &self,
        jni_env: &mut JNIEnv<'a>,
        theta: f32,
    ) -> Result<(RenderTargetRect<'a>, AffineTransform<'a>), jni::errors::Error> {
        let cx = self.svg_width / 2.0;
        let cy = self.svg_height / 2.0;
        let rtr = RenderTargetRect::new(jni_env, self.ncols, self.nrows, theta, cx, cy)?;
        let xform = rtr.affineFor(f64::from(self.svg_width), f64::from(self.svg_height))?;

        Ok((rtr, xform))
    }
}
