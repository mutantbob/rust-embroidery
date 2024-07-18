//! It may be easier to ensure you are using a compatible JNI crate if you
//! ```
//! use embroidery_svg::jni;
//! ```
//! in your `main.rs` than depend on `jni` in your `Cargo.toml`

use jni::errors::Error;
use jni::objects::{AutoLocal, JClass, JObject, JValue};
use jni::JNIEnv;
use jni_boilerplate::{jni_constructor, jni_field, jni_instance_method, jni_static_method};
pub use jni_boilerplate_helper::jni;
use jni_boilerplate_helper::{
    convert_iterable_to_rust_vec, jni_wrapper_cliche_impl, jni_wrapper_cliche_impl_T, wrap_jobject,
    ConvertJValueToRust, ConvertRustToJValue, JavaConstructible, JavaSignatureFor,
};
pub use point2d::*;
pub use render_target_rect::RenderTargetRect;
use std::marker::PhantomData;

mod point2d;
mod render_target_rect;

//
//
//

#[must_use]
pub fn transmute_i8_to_u8(src: &[i8]) -> Vec<u8> {
    src.iter()
        .map(|i| {
            #[allow(clippy::cast_sign_loss)]
            {
                *i as u8
            }
        })
        .collect()
}

//

jni_wrapper_cliche_impl! { DocumentWrapper, "org/w3c/dom/Document"}

impl<'a: 'b, 'b> DocumentWrapper<'a, 'b> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn make_layer_visible(&self, element_id: &str) -> Result<(), jni::errors::Error> {
        ParsedSVGThingy::makeLayerVisible(self.jni_env, self, element_id)
    }
}

//

jni_wrapper_cliche_impl! { ParsedSVGThingy, "com/purplefrog/batikExperiment/ParsedSVGThingy"}

impl<'a: 'b, 'b> ParsedSVGThingy<'a, 'b> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    #[must_use]
    pub fn wrap(
        jni_env: &'b JNIEnv<'a>,
        java_this: jni::objects::JObject<'a>,
    ) -> ParsedSVGThingy<'a, 'b> {
        ParsedSVGThingy {
            java_this: AutoLocal::new(jni_env, java_this),
            jni_env,
        }
    }

    jni_constructor! { 'a, 'b, com.purplefrog.batikExperiment.ParsedSVGThingy(&DocumentWrapper<'a, 'b>) }
    jni_static_method! { 'a, 'b,  toSVGDoc(&str)-> DocumentWrapper<'a,'b>}
    jni_instance_method! {'a, 'b, pixelsWhatever100x100(&RenderTargetRect, &str, i32) -> Vec<i8> }
    jni_instance_method! {'a, 'b, pixelsWhatever(&RenderTargetRect, &str, i32, &AffineTransform) -> Vec<i8> }
    //    public List<List<Point2D.Double>> stitchAlongPath(String elementId, StitchContext ctx)
    jni_instance_method! {'a, 'b, stitchAlongPath(&str, &StitchContext) -> ThingAndTransform<'a, 'b, JavaList<'a, 'b, JavaList<'a, 'b, Point2D>>>}
    //    public List<SpineAndSatin> satinPowerStrokeElement(String id, AffineTransform xform, double pitch, double spineJump)
    jni_instance_method! {'a, 'b, satinPowerStrokeElement(&str, &AffineTransform, f64, f64) ->  JavaList<'a, 'b, SpineAndSatin<'a,'b>>}
    //    public List<Point2D.Double> polySatinBridge(String elementId, int breakIdx1, boolean open1, int breakIdx2, boolean open2, boolean reversed, StitchContext ctx)
    jni_instance_method! {'a, 'b, polySatinBridge(&str, i32, bool, i32, bool, bool, &StitchContext) -> ThingAndTransform<'a, 'b, JavaList<'a, 'b, Point2D>> }
    jni_instance_method! {'a, 'b, satinStitchPath(&str, &AffineTransform, f64, f64, &LinecapFunction, &LinecapFunction) -> JavaList<'a, 'b, SpineAndSatin<'a, 'b>> }
    jni_instance_method! {'a, 'b, getUseElement(&str) -> UseData<'a,'b> }
    jni_static_method! { 'a, 'b, transformForRect(f64, f64, f64, f64, i32, i32) -> AffineTransform<'a, 'b> }
    jni_static_method! { 'a, 'b, makeLayerVisible(&DocumentWrapper, &str) }
}

jni_wrapper_cliche_impl! { StitchContext, "com/purplefrog/batikExperiment/ParsedSVGThingy$StitchContext"}

impl<'a: 'b, 'b> StitchContext<'a, 'b> {
    //public StitchContext(AffineTransform xform, double satinPitch, double spineJump)
    jni_constructor! {'a, 'b, com.purplefrog.batikExperiment.ParsedSVGThingy$StitchContext(&AffineTransform, f64,f64)}
}

//

jni_wrapper_cliche_impl! { UseData, "com/purplefrog/batikExperiment/ParsedSVGThingy$UseData"}

impl<'a: 'b, 'b> UseData<'a, 'b> {
    jni_field! { xform:AffineTransform<'a,'b>}
    jni_field! { href:String }
}

//

jni_wrapper_cliche_impl! { AffineTransform, "java/awt/geom/AffineTransform"}

impl<'a, 'b> AffineTransform<'a, 'b> {
    jni_constructor! { 'a, 'b, java.awt.geom.AffineTransform() }
    jni_instance_method! {'a, 'b, getScaleX()->f64 }
    jni_instance_method! {'a, 'b, getShearX()->f64 }
    jni_instance_method! {'a, 'b, getShearY()->f64 }
    jni_instance_method! {'a, 'b, getScaleY()->f64 }
    jni_instance_method! {'a, 'b, getTranslateX()->f64 }
    jni_instance_method! {'a, 'b, getTranslateY()->f64 }

    jni_instance_method! {'a, 'b, createInverse() -> AffineTransform<'a,'b>}
    jni_instance_method! {'a, 'b, concatenate(&AffineTransform) }
    jni_static_method! {'a, 'b, getScaleInstance(f64, f64) -> AffineTransform<'a,'b>}
}

impl<'a, 'b> std::fmt::Display for AffineTransform<'a, 'b> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> Result<(), std::fmt::Error> {
        write!(
            f,
            "[[{},{},{}],[{},{},{}]]",
            self.getScaleX().unwrap(),
            self.getShearX().unwrap(),
            self.getTranslateX().unwrap(),
            self.getShearY().unwrap(),
            self.getScaleY().unwrap(),
            self.getTranslateY().unwrap()
        )
    }
}

//
jni_wrapper_cliche_impl! { SpineAndSatin, "com/purplefrog/batikExperiment/SpineAndSatin" }

impl<'a, 'b> SpineAndSatin<'a, 'b> {
    jni_instance_method! {'a, 'b, combine(f64) -> ThingAndTransform<'a, 'b, JavaList<'a, 'b, Point2D>> }
    jni_instance_method! {'a, 'b, reversedCombine(f64) -> ThingAndTransform<'a,'b, JavaList<'a, 'b, Point2D>> }

    jni_field! { spine: JavaList<'a,'b, Point2D> = java.util.LinkedList }
    jni_field! { satin: JavaList<'a,'b, Point2D> }

    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn apply_transform_v<I>(
        v: I,
        spine_jump: f64,
        reverse: bool,
    ) -> Result<Vec<Vec<(f32, f32)>>, jni::errors::Error>
    where
        I: IntoIterator<Item = SpineAndSatin<'a, 'b>>,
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

jni_wrapper_cliche_impl! { ListWrapper, "java/util/List" }

impl<'a, 'b> ListWrapper<'a, 'b> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn to_vec<T: ConvertJValueToRust<'a, 'b>>(&self) -> Result<Vec<T>, jni::errors::Error> {
        convert_iterable_to_rust_vec(self.jni_env, self.java_this.as_obj())
    }
}

//

pub struct JavaList<'a, 'b, T: ConvertJValueToRust<'a, 'b>> {
    core: ListWrapper<'a, 'b>,
    phantom: PhantomData<T>,
}

impl<'a, 'b, T: ConvertJValueToRust<'a, 'b>> IntoIterator for JavaList<'a, 'b, T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.core.to_vec::<T>().unwrap().into_iter()
    }
}

impl<'a, 'b, T: ConvertJValueToRust<'a, 'b>> From<JavaList<'a, 'b, T>>
    for Result<Vec<T>, jni::errors::Error>
{
    fn from(x: JavaList<'a, 'b, T>) -> Self {
        x.core.to_vec::<T>()
    }
}

impl<'a, 'b, T: ConvertJValueToRust<'a, 'b>> JavaSignatureFor for JavaList<'a, 'b, T> {
    fn signature_for() -> String {
        "Ljava/util/List;".to_string()
    }
}

impl<'a, 'b, T: ConvertJValueToRust<'a, 'b>> ConvertJValueToRust<'a, 'b> for JavaList<'a, 'b, T> {
    fn to_rust(je: &'b JNIEnv<'a>, val: JValue<'a>) -> Result<Self, Error> {
        Ok(JavaList {
            core: ConvertJValueToRust::to_rust(je, val)?,
            phantom: PhantomData,
        })
    }
}

impl<'a, 'b, T: ConvertJValueToRust<'a, 'b>> JavaList<'a, 'b, T> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn to_vec(&self) -> Result<Vec<T>, jni::errors::Error> {
        self.core.to_vec::<T>()
    }
}

impl<'a: 'b, 'b, T: ConvertJValueToRust<'a, 'b>> ConvertRustToJValue<'a, 'b>
    for &JavaList<'a, 'b, T>
{
    type T = jni::sys::jobject;
    fn into_temporary(&self, _je: &'b JNIEnv<'a>) -> Result<Self::T, jni::errors::Error> {
        Ok(*self.core.java_this.as_obj())
    }

    fn temporary_into_jvalue(tmp: &Self::T) -> JValue<'a> {
        jni::objects::JValue::from(wrap_jobject(*tmp))
    }
}

impl<'a: 'b, 'b, T: ConvertJValueToRust<'a, 'b>> ConvertRustToJValue<'a, 'b>
    for JavaList<'a, 'b, T>
{
    type T = jni::sys::jobject;
    fn into_temporary(&self, _je: &'b JNIEnv<'a>) -> Result<Self::T, jni::errors::Error> {
        Ok(*self.core.java_this.as_obj())
    }

    fn temporary_into_jvalue(tmp: &Self::T) -> JValue<'a> {
        jni::objects::JValue::from(wrap_jobject(*tmp))
    }
}

impl<'a: 'b, 'b> JavaList<'a, 'b, SpineAndSatin<'a, 'b>> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn apply_transform(
        &self,
        spine_jump: f64,
        reverse: bool,
    ) -> Result<Vec<Vec<(f32, f32)>>, jni::errors::Error> {
        SpineAndSatin::apply_transform_v(self.to_vec()?, spine_jump, reverse)
    }
}

//
jni_wrapper_cliche_impl! { PathIterator, "java/awt/geom/PathIterator" }
//
jni_wrapper_cliche_impl! { ShapeWrapper, "java/awt/Shape" }
impl<'a, 'b> ShapeWrapper<'a, 'b> {
    jni_instance_method! {'a, 'b, getPathIterator(&AffineTransform)->PathIterator<'a,'b> }
}
//

//converter_for_nullable_temporary!{&'a AffineTransform<'a, 'b>}

//

jni_wrapper_cliche_impl! { PathConverter, "com/purplefrog/batikExperiment/PathConverter"}

impl<'a, 'b> PathConverter<'a, 'b> {
    jni_static_method! { 'a, 'b,  shapeFromPathElement(&DocumentWrapper, &str)->ShapeWrapper<'a,'b>}
    jni_static_method! { 'a, 'b, executePath(&PathIterator, f64) -> ThingAndTransform<'a,'b, JavaList<'a,'b, JavaList<'a,'b, Point2D>>> }

    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn execute_path(
        je: &'b JNIEnv<'a>,
        path: &PathIterator,
        pitch: f64,
    ) -> Result<Vec<Vec<(f32, f32)>>, jni::errors::Error> {
        Self::executePath(je, path, pitch)?.apply_transform()
    }
}

//

//static mut ByteJarsClassLoader_class:Arc<Mutex<jclass>> = Arc::new(Mutex::new(jni::objects::JObject::null));
/*lazy_static! {
    static ref ByteJarsClassLoader_class: Arc<Mutex<Option<jclass>>> =
        { Arc::new(Mutex::new(None)) };
}*/

/*thread_local! {
pub static ByteJarsClassLoader_class:Option<JClass> = None;
}*/

jni_wrapper_cliche_impl! { ByteJarsClassLoader, "com/purplefrog/batikExperiment/ByteJarsClassLoader" }

impl<'a: 'b, 'b> ByteJarsClassLoader<'a, 'b> {
    jni_static_method! {'a, 'b, setThreadContextLoader(&[&[i8]]) }

    fn fabricate_bjcl_class(je: &'b JNIEnv<'a>) -> Result<JClass<'a>, jni::errors::Error> {
        let loader = jni::objects::JObject::null();
        je.define_class(//"com.purplefrog.batikExperiment.ByteJarsClassLoader"
                                    "com/purplefrog/batikExperiment/ByteJarsClassLoader"
                                    ,
                                loader,
                                include_bytes!("/home/thoth/src/batik-experiment/target/classes/com/purplefrog/batikExperiment/ByteJarsClassLoader.class"))
    }

    /* fn get_bjcl_class(je: &JNIEnv) -> Result<f32, jni::errors::Error> {
        let mut guard = ByteJarsClassLoader_class.lock().unwrap();
        if guard.is_none() {
            let loader = jni::objects::JObject::null();
            let cls = je.define_class("com.purplefrog.batikExperiment.ByteJarsClassLoader",
                                      loader,
                                      include_bytes!("/home/thoth/src/batik-experiment/target/classes/com/purplefrog/batikExperiment/ByteJarsClassLoader.class"))?;
            guard = Some(cls);
            guard.unwrap()
        };
        guard
    }*/

    fn get_bjcl_class(je: &'b JNIEnv<'a>) -> Result<JClass<'a>, jni::errors::Error> {
        /*if ByteJarsClassLoader_class.is_none() {
            ByteJarsClassLoader_class = Some(Self::fabricate_bjcl_class(je));
            Ok(ByteJarsClassLoader_class.unwrap())
        }*/
        Self::fabricate_bjcl_class(je)
    }

    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn set_thread_context_loader(
        je: &'b JNIEnv<'a>,
        jars: &[&[i8]],
    ) -> Result<(), jni::errors::Error> {
        let cls: JClass = Self::get_bjcl_class(je)?;

        let arg1 = jars.into_temporary(je)?;
        je.call_static_method(
            cls,
            "setThreadContextLoader",
            "([[B)V",
            &[<&[&[i8]]>::temporary_into_jvalue(&arg1)],
        )?;

        Ok(())
    }
}

//

jni_wrapper_cliche_impl! {JRawTransform, "com/purplefrog/batikExperiment/RawTransform"}

impl<'a: 'b, 'b> JRawTransform<'a, 'b> {
    jni_field! { m00: f64}
    jni_field! { m10: f64}
    jni_field! { m01: f64}
    jni_field! { m11: f64}
    jni_field! { m02: f64}
    jni_field! { m12: f64}
}

#[derive(Copy, Clone)]
pub struct RawTransform {
    pub m00: f32,
    pub m10: f32,
    pub m01: f32,
    pub m11: f32,
    pub m02: f32,
    pub m12: f32,
}

impl RawTransform {
    #[must_use]
    pub fn apply(&self, arg: &Point2D) -> (f32, f32) {
        let x = arg.x;
        let y = arg.y;
        self.apply2(x, y)
    }

    #[must_use]
    pub fn apply2(&self, x: f32, y: f32) -> (f32, f32) {
        let x2 = self.m00 * x + self.m01 * y + self.m02;
        let y2 = self.m10 * x + self.m11 * y + self.m12;
        (x2, y2)
    }

    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    #[allow(clippy::cast_possible_truncation)]
    pub fn convert(java: &JRawTransform) -> Result<RawTransform, jni::errors::Error> {
        Ok(RawTransform {
            m00: java.get_m00()? as f32,
            m10: java.get_m10()? as f32,
            m01: java.get_m01()? as f32,
            m11: java.get_m11()? as f32,
            m02: java.get_m02()? as f32,
            m12: java.get_m12()? as f32,
        })
    }

    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    #[allow(clippy::cast_possible_truncation)]
    pub fn from_transform(java: &AffineTransform) -> Result<RawTransform, jni::errors::Error> {
        Ok(RawTransform {
            m00: java.getScaleX()? as f32,
            m10: java.getShearY()? as f32,
            m01: java.getShearX()? as f32,
            m11: java.getScaleY()? as f32,
            m02: java.getTranslateX()? as f32,
            m12: java.getTranslateY()? as f32,
        })
    }
}

//

jni_wrapper_cliche_impl_T!(
    ThingAndTransform,
    "com/purplefrog/batikExperiment/ThingAndTransform"
);
use jni::sys::jobject;

impl<'a: 'b, 'b, 'c, T> ThingAndTransform<'a, 'b, T>
where
    &'c T: ConvertRustToJValue<'a, 'b, T = jobject>,
    T: 'c
        + ConvertJValueToRust<'a, 'b>
        + JavaSignatureFor
        + ConvertRustToJValue<'a, 'b, T = jobject>,
{
    jni_field! {thing: T = java.lang.Object}
    jni_field! {xform: JRawTransform}

    pub fn apply_transform_v<I>(arg: I, xform: &RawTransform) -> Vec<(f32, f32)>
    where
        I: IntoIterator<Item = Point2D>,
    {
        arg.into_iter().map(|point| xform.apply(&point)).collect()
    }

    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn apply_transform_vv<I>(
        vec: I,
        xform: &RawTransform,
    ) -> Result<Vec<Vec<(f32, f32)>>, Error>
    where
        I: IntoIterator<Item = JavaList<'a, 'b, Point2D>>,
    {
        vec.into_iter()
            .map(|run| run.to_vec().map(|run| Self::apply_transform_v(run, xform)))
            .collect()
    }
}

impl<'a: 'b, 'b> ThingAndTransform<'a, 'b, JavaList<'a, 'b, Point2D>> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn apply_transform(&self) -> Result<Vec<(f32, f32)>, jni::errors::Error> {
        let thing: JavaList<'a, 'b, Point2D> = self.get_thing()?;
        let xform: RawTransform = RawTransform::convert(&self.get_xform()?)?;
        let vec: Vec<Point2D> = thing.to_vec()?;
        Ok(Self::apply_transform_v(vec, &xform))
    }
}

impl<'a: 'b, 'b> ThingAndTransform<'a, 'b, JavaList<'a, 'b, JavaList<'a, 'b, Point2D>>> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn apply_transform(&self) -> Result<Vec<Vec<(f32, f32)>>, jni::errors::Error> {
        let xform: RawTransform = RawTransform::convert(&self.get_xform()?)?;
        let vec: Vec<JavaList<Point2D>> = self.get_thing()?.to_vec()?;
        Self::apply_transform_vv(vec, &xform)
    }
}

//

#[must_use]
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

jni_wrapper_cliche_impl! { LinecapFunction, "com/purplefrog/batikExperiment/PowerStroke$LinecapFunction" }

impl<'a: 'b, 'b> LinecapFunction<'a, 'b> {
    jni_constructor! { 'a, 'b, default=com.purplefrog.batikExperiment.PowerStroke$DefaultLinecap() }
    jni_constructor! { 'a, 'b, round=com.purplefrog.batikExperiment.PowerStroke$RoundLinecap() }
    jni_constructor! { 'a, 'b, point=com.purplefrog.batikExperiment.PowerStroke$PointLinecap() }
}

//

jni_wrapper_cliche_impl! { ImageAndTransform, "com/purplefrog/batikExperiment/ImageAndTransform"}

impl<'a: 'b, 'b> ImageAndTransform<'a, 'b> {
    jni_field! { width: i32}
    jni_field! { height: i32}
    jni_field! { rgbs: Vec<i8>}
    jni_field! { transform: Vec<f32> }
}

#[allow(non_camel_case_types)]
pub struct ImageAndTransform_IX {
    pub width: usize,
    pub height: usize,
    pub rgbs: Vec<u8>,
    pub transform: RawTransform,
}

impl ImageAndTransform_IX {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    ///
    /// # Panics
    /// if the `src.get_width()` or height can't be converted to usize.
    pub fn extract(src: &ImageAndTransform) -> Result<ImageAndTransform_IX, jni::errors::Error> {
        let transform = src.get_transform()?;
        let rval = ImageAndTransform_IX {
            width: src.get_width()?.try_into().expect("overflow"),
            height: src.get_height()?.try_into().expect("overflow"),
            rgbs: transmute_i8_to_u8(&src.get_rgbs()?),
            transform: RawTransform {
                m00: transform[0],
                m10: transform[3],
                m01: transform[1],
                m11: transform[4],
                m02: transform[2],
                m12: transform[5],
            },
        };

        Ok(rval)
    }

    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn convert(env: &JNIEnv, src: JObject) -> Result<ImageAndTransform_IX, jni::errors::Error> {
        Self::extract(&ImageAndTransform::wrap_jobject(
            env,
            AutoLocal::new(env, src),
        ))
    }

    #[must_use]
    pub fn transformed(&self, (x, y): (f32, f32)) -> (f32, f32) {
        self.transform.apply2(x, y)
    }
    /*
    pub fn convert(&self) -> RGBImage {
        RGBImage::new(self.width as i32, self.height as i32, self.rgbs.clone())
    }

    pub fn dilate(&mut self, count: usize) {
        let mut i2 = self.convert();
        for _i in 0..count {
            i2 = filler::dilate_image(&i2, (0, 0, 255), (255, 0, 0));
        }
        self.rgbs = i2.rgbs;
    }*/
}

//
#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        assert_eq!(2 + 2, 4);
    }
}
