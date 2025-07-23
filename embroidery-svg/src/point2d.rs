#![allow(non_camel_case_types)]
use crate::jni::objects::{JValue, JValueOwned};
use jni::errors::Error;
use jni::JNIEnv;
use jni_boilerplate::{jni_constructor, jni_instance_method};
use jni_boilerplate_helper::{
    jni, jni_wrapper_cliche_impl, ConvertJValueToRust, ConvertRustToJValue, JValueNonScalar,
    JavaSignatureFor,
};

jni_wrapper_cliche_impl! {
    Point2D_java,
    "java/awt/geom/Point2D"
}

impl Point2D_java<'_> {
    jni_instance_method!( getX()->f64);
    jni_instance_method!( getY()->f64);
}

//

jni_wrapper_cliche_impl! {
    Point2Df32_java,
    "java/awt/geom/Point2D$Float"
}

impl<'a> Point2Df32_java<'a> {
    jni_constructor!('a, java.awt.geom.Point2D$Float(f32, f32));

    pub fn downcast(self) -> Point2D_java<'a> {
        let jni_env = self.jni_env;
        let java_this = self.java_this;
        Point2D_java { java_this, jni_env }
    }
}

//

jni_wrapper_cliche_impl! {
    Point2Df64_java,
    "java/awt/geom/Point2D$Double"
}

impl<'a> Point2Df64_java<'a> {
    jni_constructor!('a, java.awt.geom.Point2D$Double(f64, f64));

    pub fn downcast(self) -> Point2D_java<'a> {
        let jni_env = self.jni_env;
        let java_this = self.java_this;
        Point2D_java { java_this, jni_env }
    }
}

//

#[derive(Debug)]
pub struct Point2D {
    pub x: f32,
    pub y: f32,
}

impl Point2D {
    #[must_use]
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl From<&Point2D> for (f32, f32) {
    fn from(arg: &Point2D) -> Self {
        (arg.x, arg.y)
    }
}

impl From<Point2D> for (f32, f32) {
    fn from(arg: Point2D) -> Self {
        (arg.x, arg.y)
    }
}

impl JValueNonScalar for Point2D {}
/*
impl JavaSignatureFor for Point2D {
    fn signature_for() -> String {
        String::from("Ljava/awt/geom/Point2D$Double;")
    }
}

impl JavaSignatureFor for &Point2D {
    fn signature_for() -> String {
        String::from("Ljava/awt/geom/Point2D$Double;")
    }
}*/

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

impl<'a> ConvertRustToJValue<'a> for &Point2D {
    type T = Point2D_java<'a>;

    fn into_temporary(&self, je: &mut JNIEnv<'a>) -> Result<Self::T, Error> {
        Ok(Point2Df64_java::new(je, self.x.into(), self.y.into())?.downcast())
    }

    fn temporary_into_jvalue<'s>(tmp: &'s Self::T) -> JValue<'a, 's> {
        JValue::from(core::ops::Deref::deref(&tmp.java_this))
    }
}

impl Point2D {
    pub fn to_java<'a>(&self, je: &mut JNIEnv<'a>) -> Result<Point2D_java<'a>, Error> {
        Ok(Point2Df32_java::new(je, self.x, self.y)?.downcast())
    }
}

//

pub fn pointaa_to_pointaa<'a>(
    tmp: impl IntoIterator<Item = &'a Vec<Point2D>>,
) -> Vec<Vec<(f32, f32)>> {
    tmp.into_iter().map(pointa_to_pointa).collect()
}

pub fn pointa_to_pointa<'a>(vec: impl IntoIterator<Item = &'a Point2D>) -> Vec<(f32, f32)> {
    vec.into_iter().map(std::convert::Into::into).collect()
}
