extern crate jni;
#[macro_use]
extern crate jni_boilerplate;
#[macro_use]
extern crate jni_boilerplate_helper;
// use jni::sys::jobject;
use jni::objects::{AutoLocal, JObject, JValue};
use jni::JNIEnv;
use jni_boilerplate_helper::{
    ConvertJValueToRust, ConvertRustToJValue, JValueNonScalar, JavaConstructible, JavaSignatureFor,
};
use std::fmt::{Debug, Formatter};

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

//
//
//

#[derive(Debug)]
pub struct Point2D {
    x: f32,
    y: f32,
}

impl Into<(f32, f32)> for &Point2D {
    fn into(self) -> (f32, f32) {
        (self.x, self.y)
    }
}

impl JValueNonScalar for Point2D {}

impl JavaSignatureFor for Point2D {
    fn signature_for() -> String {
        String::from("Ljava/awt/geom/Point2D$Double;")
    }
}

impl<'a, 'b> ConvertJValueToRust<'a, 'b> for Point2D {
    fn to_rust(je: &'b JNIEnv<'a>, val: &JValue<'a>) -> Result<Self, jni::errors::Error> {
        let object = val.l()?;
        let x = je.get_field(object, "x", f64::signature_for())?.d()? as f32;
        let y = je.get_field(object, "y", f64::signature_for())?.d()? as f32;

        je.delete_local_ref(object)?;

        Ok(Point2D { x, y })
    }
}

pub fn pointaa_to_pointaa(tmp: Vec<Vec<Point2D>>) -> Vec<Vec<(f32, f32)>> {
    tmp.iter().map(|run| pointa_to_pointa(run)).collect()
}

pub fn pointa_to_pointa(vec: &[Point2D]) -> Vec<(f32, f32)> {
    vec.iter().map(|xy| xy.into()).collect()
}

pub fn rotated(xy: (f32, f32), cx: f32, cy: f32, theta_cw: f32) -> (f32, f32) {
    let x1 = xy.0 - cx;
    let y1 = xy.1 - cy;

    let ct = theta_cw.cos();
    let st = theta_cw.sin();
    let x2 = x1 * ct - y1 * st;
    let y2 = x1 * st + y1 * ct;

    // println!("rotate {},{}  by {}   about {},{}  = {},{}", x1,y1, theta_cw, cx, cy, x2+cx, y2+cy);

    (x2 + cx, y2 + cy)
}

//
#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        assert_eq!(2 + 2, 4);
    }
}
