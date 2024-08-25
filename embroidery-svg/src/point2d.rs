use crate::jni::objects::JValueOwned;
use jni::JNIEnv;
use jni_boilerplate_helper::{jni, ConvertJValueToRust, JValueNonScalar, JavaSignatureFor};

#[derive(Debug)]
pub struct Point2D {
    pub x: f32,
    pub y: f32,
}

impl From<&Point2D> for (f32, f32) {
    fn from(arg: &Point2D) -> Self {
        (arg.x, arg.y)
    }
}

/*
impl Into<(f32, f32)> for &Point2D {
    fn into(self) -> (f32, f32) {
        (self.x, self.y)
    }
}
*/

impl JValueNonScalar for Point2D {}

impl JavaSignatureFor for Point2D {
    fn signature_for() -> String {
        String::from("Ljava/awt/geom/Point2D$Double;")
    }
}

impl<'a> ConvertJValueToRust<'a> for Point2D {
    #[allow(clippy::cast_possible_truncation)]
    fn to_rust(je: &mut JNIEnv<'a>, val: JValueOwned<'a>) -> Result<Self, jni::errors::Error> {
        let object = val.l()?;
        let x = je.get_field(&object, "x", f64::signature_for())?.d()? as f32;
        let y = je.get_field(&object, "y", f64::signature_for())?.d()? as f32;

        je.delete_local_ref(object)?;

        Ok(Point2D { x, y })
    }
}

pub fn pointaa_to_pointaa<'a>(
    tmp: impl IntoIterator<Item = &'a Vec<Point2D>>,
) -> Vec<Vec<(f32, f32)>> {
    tmp.into_iter().map(pointa_to_pointa).collect()
}

pub fn pointa_to_pointa<'a>(vec: impl IntoIterator<Item = &'a Point2D>) -> Vec<(f32, f32)> {
    vec.into_iter().map(std::convert::Into::into).collect()
}
