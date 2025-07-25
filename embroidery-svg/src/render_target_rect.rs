pub use crate::jni;
use crate::rotated;
use jni_boilerplate::{jni_constructor, jni_field, jni_instance_method};
use jni_boilerplate_helper::jni_wrapper_cliche_impl;
use std::fmt::{Debug, Formatter};

use crate::AffineTransform;

/// XXX stop using this directly in applications and use [TransformFactory]
jni_wrapper_cliche_impl! { RenderTargetRect, "com/purplefrog/batikExperiment/RenderTargetRect" }

impl<'a> RenderTargetRect<'a> {
    // width, height, theta, cx, cy
    jni_constructor! {'a, com.purplefrog.batikExperiment.RenderTargetRect(i32, i32, f32, f32, f32)}

    jni_field! { width: i32}
    jni_field! { height: i32}
    jni_field! { theta=theta_cw: f32}
    jni_field! { cx: f32}
    jni_field! { cy: f32}

    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    #[allow(clippy::type_complexity, clippy::cast_precision_loss)]
    pub fn unrotator(
        &self,
        x_scale: f32,
        y_scale: f32,
    ) -> Result<impl Fn(&(f32, f32)) -> (f32, f32) + Send + Sync, jni::errors::Error> {
        //XXX rewrite as impl?
        let ncols = self.get_width()?;
        let nrows = self.get_height()?;
        let cx = ncols as f32 * x_scale * 0.5;
        let cy = -nrows as f32 * y_scale * 0.5; // negative, because shenanigans
        let theta_cw = self.get_theta()?;
        let rval = move |xy: &(f32, f32)| -> (f32, f32) { rotated(*xy, cx, cy, theta_cw) };
        Ok(Box::new(rval))
    }

    #[allow(clippy::type_complexity, clippy::cast_precision_loss)]
    pub fn unrotator2(
        &self,
        x_scale: f32,
        y_scale: f32,
    ) -> Result<impl Fn((f32, f32)) -> (f32, f32) + Send + Sync, jni::errors::Error> {
        //XXX rewrite as impl?
        let ncols = self.get_width()?;
        let nrows = self.get_height()?;
        let cx = ncols as f32 * x_scale * 0.5;
        let cy = -nrows as f32 * y_scale * 0.5; // negative, because shenanigans
        let theta_cw = self.get_theta()?;
        let rval = move |xy: (f32, f32)| -> (f32, f32) { rotated(xy, cx, cy, theta_cw) };
        Ok(Box::new(rval))
    }

    jni_instance_method! { 'a, 'b, affineFor(f64,f64)->AffineTransform<'a> }
}

/*impl<'a, 'b> From<&RenderTargetRect<'a>> for JObject<'a> {
    fn from(rtr: &RenderTargetRect<'a>) -> Self {
        rtr.java_this.as_obj()
    }
}*/

impl Debug for RenderTargetRect<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        f.debug_struct("RenderTargetRect")
            .field("java_this", &self.java_this)
            .field("width", &self.get_width())
            .field("height", &self.get_height())
            .field("theta", &self.get_theta())
            .field("cx", &self.get_cx())
            .field("cy", &self.get_cy())
            .finish()
    }
}
