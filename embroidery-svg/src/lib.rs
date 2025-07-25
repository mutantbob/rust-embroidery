//! It may be easier to ensure you are using a compatible JNI crate if you
//! ```
//! use embroidery_svg::jni;
//! ```
//! in your `main.rs` than depend on `jni` in your `Cargo.toml`

pub use filler;
pub use image_and_transform::{transmute_i8_to_u8, ImageAndTransform, ImageAndTransform_IX};
use jni::errors::Error;
use jni::objects::{AutoLocal, JClass, JObject, JValue};
use jni::JNIEnv;
use jni_boilerplate::{jni_constructor, jni_field, jni_instance_method, jni_static_method};
pub use jni_boilerplate_helper::jni;
use jni_boilerplate_helper::{
    convert_iterable_to_rust_vec, jni_wrapper_cliche_impl, jni_wrapper_cliche_impl_T,
    ConvertJValueToRust, ConvertRustToJValue, JavaSignatureFor,
};
pub use list_wrapper::{JavaList, ListWrapper};
pub use point2d::*;
pub use render_target_rect::RenderTargetRect;
use std::marker::PhantomData;
pub use stitchable_document::{
    SVGStitchableDocument, SequenceTagSupplier, StitchOptimizationContext, TagSupplier,
    TransformFactory,
};
pub use svg_document::{
    DocumentWrapper, ParsedSVGThingy, StitchContext, UseData, ViewBox, ViewBoxPlus,
};
pub use transforms::{rotated, AffineTransform, JRawTransform, RawTransform, ThingAndTransform};

mod byte_jars_class_loader;
mod image_and_transform;
mod list_wrapper;
mod point2d;
mod render_target_rect;
mod stitchable_document;
mod svg_document;
mod transforms;

//
//
//

//
jni_wrapper_cliche_impl! { SpineAndSatin, "com/purplefrog/batikExperiment/SpineAndSatin" }

impl<'a> SpineAndSatin<'a> {
    jni_instance_method! {'a, 'b, combine(f64) -> ThingAndTransform<'a, JavaList<'a, Point2D>> }
    jni_instance_method! {'a, 'b, reversedCombine(f64) -> ThingAndTransform<'a, JavaList<'a, Point2D>> }

    jni_field! { spine: JavaList<'a, Point2D> = java.util.LinkedList }
    jni_field! { satin: JavaList<'a, Point2D> }

    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn apply_transform_v<I>(
        v: I,
        spine_jump: f64,
        reverse: bool,
    ) -> Result<Vec<Vec<(f32, f32)>>, jni::errors::Error>
    where
        I: IntoIterator<Item = SpineAndSatin<'a>>,
    {
        v.into_iter()
            .map(|sas| {
                if reverse {
                    sas.reversedCombine(spine_jump)
                } else {
                    sas.combine(spine_jump)
                }
                .and_then(|tat| tat.apply_transform())
            })
            .collect()
    }
}

//

//
jni_wrapper_cliche_impl! { PathIterator, "java/awt/geom/PathIterator" }
//
jni_wrapper_cliche_impl! { ShapeWrapper, "java/awt/Shape" }
impl<'a> ShapeWrapper<'a> {
    jni_instance_method! {'a, 'b, getPathIterator(&AffineTransform<'a>)->PathIterator<'a> }
}
//

//converter_for_nullable_temporary!{&'a AffineTransform<'a>}

//

jni_wrapper_cliche_impl! { PathConverter, "com/purplefrog/batikExperiment/PathConverter"}

impl<'a, 'b> PathConverter<'a> {
    jni_static_method! { 'a, 'b,  shapeFromPathElement(&DocumentWrapper<'a>, &str)->ShapeWrapper<'a>}
    jni_static_method! { 'a, 'b, executePath(&PathIterator<'a>, f64) -> ThingAndTransform<'a, JavaList<'a, JavaList<'a, Point2D>>> }

    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn execute_path(
        je: &mut JNIEnv<'a>,
        path: &PathIterator<'a>,
        pitch: f64,
    ) -> Result<Vec<Vec<(f32, f32)>>, jni::errors::Error> {
        Self::executePath(je, path, pitch)?.apply_transform()
    }
}

//

jni_wrapper_cliche_impl! { LinecapFunction, "com/purplefrog/batikExperiment/PowerStroke$LinecapFunction" }

impl<'a: 'b, 'b> LinecapFunction<'a> {
    jni_constructor! { 'a, 'b, default=com.purplefrog.batikExperiment.PowerStroke$DefaultLinecap() }
    jni_constructor! { 'a, 'b, round=com.purplefrog.batikExperiment.PowerStroke$RoundLinecap() }
    jni_constructor! { 'a, 'b, point=com.purplefrog.batikExperiment.PowerStroke$PointLinecap() }
}

//

//
#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        assert_eq!(2 + 2, 4);
    }
}
