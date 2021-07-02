use crate::rotated;
use jni::objects::JObject;
use jni_boilerplate_helper::jni_wrapper_cliche_impl;
use jni_boilerplate_helper::JavaSignatureFor;
use std::fmt::{Debug, Formatter};

use crate::AffineTransform;

jni_wrapper_cliche_impl! { RenderTargetRect, "com/purplefrog/batikExperiment/RenderTargetRect" }

impl<'a, 'b> RenderTargetRect<'a, 'b> {
    jni_constructor! {'a, 'b, com.purplefrog.batikExperiment.RenderTargetRect(i32, i32, f32, f32, f32)}

    pub fn get_width(&self) -> Result<i32, jni::errors::Error> {
        self.jni_env
            .get_field(self.java_this.as_obj(), "width", i32::signature_for())?
            .i()
    }

    pub fn get_height(&self) -> Result<i32, jni::errors::Error> {
        self.jni_env
            .get_field(self.java_this.as_obj(), "height", i32::signature_for())?
            .i()
    }

    pub fn get_theta(&self) -> Result<f32, jni::errors::Error> {
        self.jni_env
            .get_field(self.java_this.as_obj(), "theta_cw", f32::signature_for())?
            .f()
    }

    pub fn get_cx(&self) -> Result<f32, jni::errors::Error> {
        self.jni_env
            .get_field(self.java_this.as_obj(), "cx", f32::signature_for())?
            .f()
    }

    pub fn get_cy(&self) -> Result<f32, jni::errors::Error> {
        self.jni_env
            .get_field(self.java_this.as_obj(), "cy", f32::signature_for())?
            .f()
    }

    pub fn unrotator(
        &self,
        x_scale: f32,
        y_scale: f32,
    ) -> Result<Box<dyn Fn(&(f32, f32)) -> (f32, f32)>, jni::errors::Error> {
        let cx = self.get_width()? as f32 * x_scale * 0.5;
        let cy = -self.get_height()? as f32 * y_scale * 0.5; // negative, because shenanigans
        let theta_cw = self.get_theta()?;
        let rval = move |xy: &(f32, f32)| -> (f32, f32) { rotated(*xy, cx, cy, theta_cw) };
        Ok(Box::new(rval))
    }

    jni_instance_method! { 'a, 'b, affineFor(f64,f64)->AffineTransform<'a,'b> }
}

impl<'a, 'b> From<&RenderTargetRect<'a, 'b>> for JObject<'a> {
    fn from(rtr: &RenderTargetRect<'a, 'b>) -> Self {
        rtr.java_this.as_obj()
    }
}

impl Debug for RenderTargetRect<'_, '_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        f.debug_struct("RenderTargetRect")
            .field("java_this", &self.java_this.as_obj())
            .finish()
    }
}
