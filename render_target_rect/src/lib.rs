extern crate jni;
#[macro_use]
extern crate jni_boilerplate;
extern crate jni_boilerplate_helper;
use jni::sys::jobject;
use jni::{AttachGuard, JNIEnv};
use jni::objects::{AutoLocal, JObject, JValue};
use jni_boilerplate_helper::{JavaConstructible, ConvertRustToJValue, JavaSignatureFor, JValueNonScalar, ConvertJValueToRust};
use std::fmt::{Debug, Formatter};

pub struct RenderTargetRect<'a>
{
    jni_env: &'a AttachGuard<'a>,
    java_this: AutoLocal<'a,'a>,
}

impl<'a> RenderTargetRect<'a>
{
    jni_constructor! { com.purplefrog.batikExperiment.RenderTargetRect(i32, i32, f32, f32, f32)}

    pub fn get_width(&self)->Result<i32, jni::errors::Error>
    {
        self.jni_env.get_field(self.java_this.as_obj(), "width", i32::signature_for())?
            .i()
    }

    pub fn get_height(&self)->Result<i32, jni::errors::Error>
    {
        self.jni_env.get_field(self.java_this.as_obj(), "height", i32::signature_for())?
            .i()
    }

    pub fn get_theta(&self)->Result<f32, jni::errors::Error>
    {
        self.jni_env.get_field(self.java_this.as_obj(), "theta_cw", f32::signature_for())?
            .f()
    }

    pub fn unrotator(&self, x_scale: f32, y_scale: f32)
        ->Result<Box<dyn Fn( &(f32,f32) )->(f32,f32)>, jni::errors::Error>
    {
        let cx = self.get_width()? as f32 * x_scale * 0.5;
        let cy = - self.get_height()? as f32 * y_scale * 0.5; // negative, because shenanigans
        let theta_cw = self.get_theta()?;
        let rval = move | xy:&(f32,f32)| ->(f32,f32) {
            rotated( *xy, cx, cy, theta_cw)
        };
        Ok( Box::new(rval) )
    }
}

impl<'a> JavaConstructible<'a> for RenderTargetRect<'a>
{
    fn wrap_jobject(jni_env: &'a AttachGuard<'a>, java_this: AutoLocal<'a, 'a>) -> Self {
        RenderTargetRect {
            jni_env,
            java_this,
        }
    }
}

impl<'a> From<&RenderTargetRect<'a>> for JObject<'a>
{
    fn from(rtr: &RenderTargetRect<'a>) -> Self {
        JObject::from(rtr.java_this.as_obj())
    }
}

impl<'a, 'b, 'c> ConvertRustToJValue<'a, 'b, jobject> for &'c RenderTargetRect<'a>
{
    fn into_temporary(self, _je: &'b JNIEnv<'a>) -> Result<jobject, jni::errors::Error> {
        Ok(*self.java_this.as_obj())
    }

    fn temporary_into_jvalue(tmp: &jobject) -> JValue<'a> {
        JValue::from(*tmp)
    }
}

impl JavaSignatureFor for &RenderTargetRect<'_>
{
    fn signature_for() -> String {
        String::from("Lcom/purplefrog/batikExperiment/RenderTargetRect;")
    }
}

impl<'a> Debug for RenderTargetRect<'a>
{
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        f.debug_struct("RenderTargetRect")
            .field("java_this", &self.java_this.as_obj())
            .finish()
    }
}

//
//
//

pub struct Point2D
{
    x: f32,
    y: f32,
}

impl Into<(f32,f32)> for &Point2D
{
    fn into(self) -> (f32, f32) {
        (self.x, self.y)
    }
}

impl JValueNonScalar for Point2D {}

impl JavaSignatureFor for Point2D
{
    fn signature_for() -> String {
        String::from("Ljava/awt/geom/Point2D$Double;")
    }
}

impl ConvertJValueToRust for Point2D
{
    fn to_rust<'a>(je: &JNIEnv<'a>, val: &JValue<'a>) -> Result<Self, jni::errors::Error> {
        let object = val.l()?;
        let x = je.get_field(object, "x", f64::signature_for())?
            .d()? as f32;
        let y = je.get_field(object, "y", f64::signature_for())?
            .d()? as f32;

        je.delete_local_ref(object)?;

        Ok(Point2D{ x ,y })
    }
}

pub fn pointaa_to_pointaa(tmp: Vec<Vec<Point2D>>) -> Vec<Vec<(f32,f32)>>
{
    tmp.iter()
        .map(|vec| vec.iter()
            .map(|xy| xy.into())
            .collect())
        .collect()
}

pub fn rotated(xy:(f32,f32), cx:f32, cy:f32, theta_cw:f32) ->(f32,f32)
{
    let x1 = xy.0-cx;
    let y1 = xy.1-cy;

    let ct = theta_cw.cos();
    let st = theta_cw.sin();
    let x2 = x1*ct - y1*st;
    let y2 = x1*st + y1*ct;

    // println!("rotate {},{}  by {}   about {},{}  = {},{}", x1,y1, theta_cw, cx, cy, x2+cx, y2+cy);

    (x2+cx, y2+cy)
}

//
#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        assert_eq!(2 + 2, 4);
    }
}
