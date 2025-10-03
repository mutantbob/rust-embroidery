use crate::*;
use filler::{BoolImage, RGBImage, RegionOptimizationFlavor, StitchFillPlan};
use jni::JNIEnv;
use maybe_owned::MaybeOwned;
use std::cell::RefCell;
use std::rc::Rc;

/// This exists to wrap up stitching parameters that are usually common across a project.
/// It then provides methods with a smaller argument count for converting individual shapes into stitches.
pub struct SVGStitchableDocument<'a, 'b, F: TagSupplier> {
    pub svg: MaybeOwned<'b, ParsedSVGThingy<'a>>,
    pub transform_factory: TransformFactory,
    pub ppm_tag: Rc<RefCell<F>>,
    pub stitch_optimization_context: StitchOptimizationContext,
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
        let x = (*self).to_string();
        Some(x)
    }
}

impl<'a, 'b, F: TagSupplier> SVGStitchableDocument<'a, 'b, F> {
    pub fn new(
        svg: impl Into<MaybeOwned<'b, ParsedSVGThingy<'a>>>,
        transform_factory: TransformFactory,
        stitch_fill_plan: StitchFillPlan,
        ppm_tag: F,
    ) -> Self {
        Self {
            svg: svg.into(),
            transform_factory,
            ppm_tag: Rc::new(RefCell::new(ppm_tag)),
            stitch_optimization_context: StitchOptimizationContext::new(
                transform_factory.x_scale(),
                stitch_fill_plan,
            ),
        }
    }

    pub fn new2(
        svg: impl Into<MaybeOwned<'b, ParsedSVGThingy<'a>>>,
        transform_factory: TransformFactory,
        stitch_fill_plan: StitchFillPlan,
        ppm_tag: Rc<RefCell<F>>,
    ) -> Self {
        Self {
            svg: svg.into(),
            transform_factory,
            ppm_tag,
            stitch_optimization_context: StitchOptimizationContext::new(
                transform_factory.x_scale(),
                stitch_fill_plan,
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stitch(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: &str,
        prev_xy: Option<(f32, f32)>,
        restrict_l2r: impl Into<RegionOptimizationFlavor>,
        do_baste_maze: bool,
        erode: i32,
    ) -> Result<Vec<(f32, f32)>, jni::errors::Error> {
        self.stitch_postprocessed(
            env,
            theta_cw,
            svg_element_name,
            prev_xy,
            restrict_l2r,
            do_baste_maze,
            |x| x,
            erode,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stitch_postprocessed(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: &str,
        prev_xy: Option<(f32, f32)>,
        restrict_l2r: impl Into<RegionOptimizationFlavor>,
        do_baste_maze: bool,
        postprocess_image: impl Fn(RGBImage) -> RGBImage,
        erode: i32,
    ) -> Result<Vec<(f32, f32)>, jni::errors::Error> {
        let (rtr, img) = self.image_bool_postprocessed_for(
            env,
            theta_cw,
            svg_element_name,
            postprocess_image,
            erode,
        )?;

        self.pixels_to_stitches(
            &img,
            prev_xy,
            restrict_l2r.into(),
            do_baste_maze,
            rtr.unrotator2(self.x_scale, self.pitch)?,
        )
    }

    pub fn stitch_along_path(
        &self,
        env: &mut JNIEnv<'a>,
        stitch_jump: f64,
        svg_id: &str,
    ) -> Result<Vec<Vec<(f32, f32)>>, jni::errors::Error> {
        let xform = self.transform_factory.transform_for_stroke(env)?;
        let svg = &self.svg;

        let stitch_context = StitchContext::new(env, &xform, 999.0, stitch_jump)?;
        svg.stitchAlongPath(svg_id, &stitch_context)?
            .apply_transform()
    }

    pub fn stitch_satin_power_stroke(
        &self,
        env: &mut JNIEnv<'a>,
        satin_pitch: f64,
        spine_jump: f64,
        svg_id: &str,
    ) -> Result<Vec<Vec<(f32, f32)>>, jni::errors::Error> {
        let xform =  self.transform_factory.transform_for_stroke(env)?;
        let svg = &self.svg;
        let satins = svg.satinPowerStrokeElement(svg_id, &xform, satin_pitch, spine_jump)?;

        satins.apply_transform(spine_jump, false)
    }

    pub fn image_bool_postprocessed_for(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: &str,
        postprocess_image: impl Fn(RGBImage) -> RGBImage,
        erode: i32,
    ) -> Result<(RenderTargetRect<'a>, BoolImage), Error> {
        let (rtr, img) = self.image_color_for(env, theta_cw, svg_element_name, erode)?;

        let img = postprocess_image(img);
        let img = Self::image_to_bool(&img);
        Ok((rtr, img))
    }

    pub fn image_bool_for(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: &str,
        erode: i32,
    ) -> Result<(RenderTargetRect<'a>, BoolImage), Error> {
        let (rtr, img) = self.image_color_for(env, theta_cw, svg_element_name, erode)?;
        let img = Self::image_to_bool(&img);
        Ok((rtr, img))
    }

    pub fn image_color_for(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: &str,
        erode: i32,
    ) -> Result<(RenderTargetRect<'a>, RGBImage), jni::errors::Error> {
        let (rtr, xform) = self.transform_factory.transform_for_me(env, theta_cw)?;
        let rgbs = self
            .svg
            .pixelsWhatever(&rtr, svg_element_name, erode, &xform)?;
        let rgbs = transmute_i8_to_u8(&rgbs);

        if let Some(ppm_tag) = self.ppm_tag.borrow_mut().next_tag() {
            let ppm_name = format!("/tmp/embroidery/{ppm_tag}.ppm");
            println!("saving {ppm_name}");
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

    pub fn image_for_multi<'d>(
        &self,
        env: &mut JNIEnv<'a>,
        theta_cw: f32,
        svg_element_name: impl IntoIterator<Item = &'d str>,
        erode: i32,
    ) -> Result<(RenderTargetRect<'a>, BoolImage), jni::errors::Error> {
        let (rtr, xform) = self.transform_factory.transform_for_me(env, theta_cw)?;

        let mut rval = None;
        for element_name in svg_element_name {
            let rgbs = self.svg.pixelsWhatever(&rtr, element_name, erode, &xform)?;
            let rgbs = transmute_i8_to_u8(&rgbs);

            if let Some(ppm_tag) = self.ppm_tag.borrow_mut().next_tag() {
                let ppm_name = format!("/tmp/embroidery/{ppm_tag}.ppm");
                println!("saving {ppm_name}");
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
            let img = Self::image_to_bool(&img);
            match rval {
                None => {
                    rval = Some(img);
                }
                Some(old) => {
                    rval = Some(old.union(&img).unwrap());
                }
            }
        }
        Ok((rtr, rval.unwrap()))
    }

    #[must_use]
    pub fn image_to_bool(rgb: &RGBImage) -> BoolImage {
        BoolImage::equals(rgb, (0, 0, 255))
    }

    pub fn render_target_rect(
        &self,
        jni_env: &mut JNIEnv<'a>,
        theta_cw: f32,
    ) -> Result<RenderTargetRect<'a>, jni::errors::Error> {
        self.transform_factory.render_target_rect(jni_env, theta_cw)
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

    pub fn unrotator2(
        &self,
        rtr: &RenderTargetRect,
    ) -> Result<impl Fn((f32, f32)) -> (f32, f32) + Send + Sync, jni::errors::Error> {
        rtr.unrotator2(self.x_scale, self.pitch)
    }
}

impl<F: TagSupplier> std::ops::Deref for SVGStitchableDocument<'_, '_, F> {
    type Target = StitchOptimizationContext;

    fn deref(&self) -> &Self::Target {
        &self.stitch_optimization_context
    }
}

//

/// This stores the parameters necessary to construct a [`RenderTargetRect`] and [`AffineTransform`] for use by the various methods that convert SVG objects to stitches.
/// # See
/// * [#`Self::transform_for_me()`]
#[derive(Clone, Copy, Debug)]
pub struct TransformFactory {
    /// number of pixel columns in the rasterization image destination
    pub ncols: i32,
    /// number of pixel rows in the rasterization image destination
    pub nrows: i32,
    pub svg_width: f32,
    pub svg_height: f32,
    pub hoop_width: f32,
    pub hoop_height: f32,
    pub cx: f32,
    pub cy: f32,
}

impl TransformFactory {
    #[must_use]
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
            cx,
            cy,
        }
    }

    #[must_use]
    pub fn simple(x_scale: f32, y_scale: f32, x_mm: f32, y_mm: f32) -> Self {
        Self::with_center(x_scale, y_scale, x_mm, y_mm, x_mm / 2.0, y_mm / 2.0)
    }

    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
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

    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    #[allow(clippy::cast_possible_truncation)]
    #[allow(clippy::too_many_arguments)]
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
            svg_width,
            svg_height,
            hoop_width,
            hoop_height,
            cx,
            cy,
        }
    }

    #[must_use]
    pub fn scaled(
        x_scale: f32,
        y_scale: f32,
        svg_width: f32,
        svg_height: f32,
        hoop_width: f32,
        hoop_height: f32,
    ) -> Self {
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

    //

    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn x_scale(&self) -> f32 {
        self.hoop_width / self.ncols as f32
    }

    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn y_scale(&self) -> f32 {
        self.hoop_height / self.nrows as f32
    }

    pub fn render_target_rect<'a>(
        &self,
        jni_env: &mut JNIEnv<'a>,
        theta: f32,
    ) -> Result<RenderTargetRect<'a>, Error> {
        RenderTargetRect::new(jni_env, self.ncols, self.nrows, theta, self.cx, self.cy)
    }

    /// Returns a [`RenderTargetRect`] and an [`AffineTransform`] based on our parameters.
    /// The `AffineTransform` can be applied to an SVG element to transform it into
    /// rasterization space ( [`TransformFactory::ncols`] x [`TransformFactory::nrows`] ) to create a pixel image usable by the flood fill process.
    pub fn transform_for_me<'a>(
        &self,
        jni_env: &mut JNIEnv<'a>,
        theta: f32,
    ) -> Result<(RenderTargetRect<'a>, AffineTransform<'a>), jni::errors::Error> {
        let rtr = self.render_target_rect(jni_env, theta)?;
        let xform = rtr.affineFor(f64::from(self.svg_width), f64::from(self.svg_height))?;

        Ok((rtr, xform))
    }

    #[must_use]
    /// returns a [`RawTransform`] which can transform SVG-space coordinates (from a stroke) into hoop space.
    pub fn non_image_transform(&self) -> RawTransform {
        let s_x = self.hoop_width / self.svg_width;
        let s_y = self.hoop_height / self.svg_height;
        RawTransform {
            m00: s_x,
            m10: 0.0,
            m01: 0.0,
            m11: s_y,
            m02: 0.0,
            m12: 0.0,
        }
    }

    pub fn transform_for_stroke<'a>(
        &self,
        jni_env: &mut JNIEnv<'a>,
    ) -> Result<AffineTransform<'a>, jni::errors::Error> {
        let factory = self;
        let x_scale = factory.hoop_width / factory.svg_width;
        let y_scale = factory.hoop_height / factory.svg_height;
        let dx = -factory.cx * x_scale + factory.hoop_width / 2.;
        let dy = -factory.cy * y_scale + factory.hoop_height / 2.;
        AffineTransform::from_scalars(jni_env, x_scale, 0.0, 0.0, y_scale, dx, dy)
    }

    pub fn non_image_affine_transform<'a>(
        &self,
        jni_env: &mut JNIEnv<'a>,
        ncols: i32,
        nrows: i32,
    ) -> Result<AffineTransform<'a>, Error> {
        let rtr = RenderTargetRect::new(jni_env, ncols, nrows, 0.0, self.cx, self.cy)?;
        // println!("niat {rtr:?}");
        rtr.affineFor(f64::from(self.svg_width), f64::from(self.svg_height))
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

#[derive(Clone)]
pub struct StitchOptimizationContext {
    /// line pitch, a.k.a. `y_scale`
    pub pitch: f32,
    pub x_scale: f32,
    pub stitch_fill_plan: StitchFillPlan,
}

impl StitchOptimizationContext {
    #[must_use]
    pub fn new(x_scale: f32, stitch_fill_plan: StitchFillPlan) -> Self {
        Self {
            pitch: stitch_fill_plan.pitch,
            x_scale,
            stitch_fill_plan,
        }
    }
    pub fn pixels_to_stitches(
        &self,
        img: &BoolImage,
        prev_xy: Option<(f32, f32)>,
        restrict_l2r: RegionOptimizationFlavor,
        do_baste_maze: bool,
        unrotator: impl Fn((f32, f32)) -> (f32, f32) + Send + Sync,
    ) -> Result<Vec<(f32, f32)>, jni::errors::Error> {
        let cfg = filler::ImageStitchParams {
            plan: self.stitch_fill_plan.clone(),
            x_scale: self.x_scale,
            restrict_l2r,
            do_baste_maze,
        };

        let stitches = filler::image_to_stitches(&cfg, img, prev_xy);

        let stitch_points: Vec<_> = stitches.map(unrotator).collect();
        Ok(stitch_points)
    }
}

#[cfg(test)]
pub mod test {
    use super::*;
    #[test]
    pub fn test1() {
        let f =
            TransformFactory::scaled_with_center(0.27, 0.27, 40.0, 50.0, 80.0, 100.0, 10.0, 10.0);
        let xform = f.non_image_transform();

        let (x, y) = xform.apply2(0.0, 0.0);
        assert_eq!(0.0, x);
        assert_eq!(0.0, y);
        let (x, y) = xform.apply2(40.0, 50.0);
        assert_eq!(80.0, x);
        assert_eq!(100.0, y);
    }
}
