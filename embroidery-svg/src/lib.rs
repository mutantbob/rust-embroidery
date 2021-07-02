extern crate jni;
#[macro_use]
extern crate jni_boilerplate;
#[macro_use]
extern crate jni_boilerplate_helper;
// #[macro_use]
// extern crate lazy_static;
use jni_boilerplate_helper::{
    convert_iterable_to_rust_vec, ConvertJValueToRust, ConvertRustToJValue, JValueNonScalar,
    JavaConstructible, JavaSignatureFor,
};

mod point2d;
mod render_target_rect;

// use jni::sys::jclass;
use jni::JNIEnv;
pub use point2d::*;
pub use render_target_rect::RenderTargetRect;
// use std::sync::{Arc, Mutex};
use jni::objects::{JClass, JValue};
use std::marker::PhantomData;
use jni::errors::Error;

//
//
//

jni_wrapper_cliche_impl! { DocumentWrapper, "org/w3c/dom/Document"}

//

jni_wrapper_cliche_impl! { ParsedSVGThingy, "com/purplefrog/batikExperiment/ParsedSVGThingy"}

impl<'a: 'b, 'b> ParsedSVGThingy<'a, 'b> {
    jni_constructor! { 'a, 'b, com.purplefrog.batikExperiment.ParsedSVGThingy(&DocumentWrapper<'a, 'b>) }
    jni_static_method! { 'a, 'b,  toSVGDoc(&str)-> DocumentWrapper<'a,'b>}
    jni_instance_method! {'a, 'b, pixelsWhatever100x100(&RenderTargetRect, &str, i32) -> Vec<i8> }
    jni_instance_method! {'a, 'b, pixelsWhatever(&RenderTargetRect, &str, i32, &AffineTransform) -> Vec<i8> }
//    public List<List<Point2D.Double>> stitchAlongPath(String elementId, StitchContext ctx)
    jni_instance_method! {'a, 'b, stitchAlongPath(&str, &StitchContext) -> ListWrapper<'a, 'b>}
//    public List<SpineAndSatin> satinPowerStrokeElement(String id, AffineTransform xform, double pitch, double spineJump)
    jni_instance_method! {'a, 'b, satinPowerStrokeElement(&str, &AffineTransform, f64, f64) -> JavaList<'a, 'b, SpineAndSatin<'a,'b>>}
    //    public List<Point2D.Double> polySatinBridge(String elementId, int breakIdx1, boolean open1, int breakIdx2, boolean open2, boolean reversed, StitchContext ctx)
    jni_instance_method! {'a, 'b, polySatinBridge(&str, i32, bool, i32, bool, bool, &StitchContext) -> JavaList<'a, 'b, Point2D> }
    jni_instance_method! {'a, 'b, getUseElement(&str) -> UseData<'a,'b> }

}

jni_wrapper_cliche_impl! { StitchContext, "com/purplefrog/batikExperiment/ParsedSVGThingy$StitchContext"}

impl<'a:'b, 'b> StitchContext<'a,'b> {
    //public StitchContext(AffineTransform xform, double satinPitch, double spineJump)
     jni_constructor! {'a, 'b, com.purplefrog.batikExperiment.ParsedSVGThingy$StitchContext(&AffineTransform, f64,f64)}
}

//

jni_wrapper_cliche_impl! { UseData, "com/purplefrog/batikExperiment/ParsedSVGThingy$UseData"}

impl<'a:'b, 'b> UseData<'a, 'b> {
    jni_field!{ xform:AffineTransform<'a,'b>}
/*    pub fn get_xform(&self) -> Result<AffineTransform<'a, 'b>, jni::errors::Error> {
        ConvertJValueToRust::to_rust(self.jni_env,
                                     &self.jni_env.get_field(self.java_this.as_obj(), "xform", AffineTransform::signature_for())?
        )
    }
*/
    /*pub fn get_href(&self) -> Result<String, jni::errors::Error> {
        ConvertJValueToRust::to_rust(self.jni_env,
                                     &self.jni_env.get_field(self.java_this.as_obj(), "href", String::signature_for())?
        )
    }*/
    jni_field!{ href:String }
}

//

jni_wrapper_cliche_impl! { AffineTransform, "java/awt/geom/AffineTransform"}

impl<'a, 'b> AffineTransform<'a, 'b> {
    jni_constructor! { 'a, 'b, java.awt.geom.AffineTransform() }
}

//
jni_wrapper_cliche_impl! { SpineAndSatin, "com/purplefrog/batikExperiment/SpineAndSatin" }

impl<'a, 'b> SpineAndSatin<'a, 'b> {
    jni_instance_method! {'a, 'b, combine(f64) -> JavaList<'a, 'b, Point2D> }
    jni_instance_method! {'a, 'b, reversedCombine(f64) -> JavaList<'a, 'b, Point2D> }

    jni_field!{ spine: JavaList<'a,'b, Point2D> = java.util.LinkedList }
    /*pub fn get_spine(&self) -> Result<JavaList<'a,'b, Point2D>, jni::errors::Error> {
         ConvertJValueToRust::to_rust(self.jni_env,
                                     &self.jni_env
            .get_field(self.java_this.as_obj(), "spine", "Ljava/util/LinkedList;")?
        )
    }*/

    /*pub fn get_satin(&self) -> Result<JavaList<'a,'b, Point2D>, jni::errors::Error> {
        type L<'a,'b> = JavaList<'a,'b, Point2D>;
        ConvertJValueToRust::to_rust(self.jni_env,
                                             &self.jni_env
            .get_field(self.java_this.as_obj(), "satin", L::signature_for())?
        )
    }*/
    jni_field!{ satin: JavaList<'a,'b, Point2D> }
}

//

jni_wrapper_cliche_impl! { ListWrapper, "java/util/List" }

impl<'a, 'b> ListWrapper<'a, 'b> {
    pub fn to_vec<T: ConvertJValueToRust<'a, 'b>>(&self) -> Result<Vec<T>, jni::errors::Error> {
        convert_iterable_to_rust_vec(self.jni_env, self.java_this.as_obj())
    }
}

//

pub struct JavaList<'a, 'b, T: ConvertJValueToRust<'a, 'b>> {
    core: ListWrapper<'a, 'b>,
    phantom: PhantomData<T>,
}

impl<'a, 'b, T:ConvertJValueToRust<'a, 'b>> IntoIterator for JavaList<'a, 'b, T>
{
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.core.to_vec::<T>().unwrap().into_iter()
    }
}

impl<'a, 'b, T:ConvertJValueToRust<'a, 'b>> From<JavaList<'a, 'b, T>> for Result<Vec<T>,jni::errors::Error>
{
    fn from(x:JavaList<'a, 'b, T>) -> Self
    {
        x.core.to_vec::<T>()
    }
}

impl<'a, 'b, T:ConvertJValueToRust<'a, 'b>> JavaSignatureFor for JavaList<'a, 'b, T>
{
    fn signature_for() -> String {
        "Ljava/util/List;".to_string()
    }
}

impl<'a, 'b, T:ConvertJValueToRust<'a, 'b>> ConvertJValueToRust<'a,'b> for JavaList<'a, 'b, T>
{
    fn to_rust(je: &'b JNIEnv<'a>, val: &JValue<'a>) -> Result<Self, Error> {
        Ok( JavaList {
            core: ConvertJValueToRust::to_rust(je, val)?,
            phantom:PhantomData,
        } )
    }
}

impl <'a, 'b, T:ConvertJValueToRust<'a, 'b>> JavaList<'a, 'b, T>
{
    pub fn to_vec(&self) -> Result<Vec<T>, jni::errors::Error>
    {
        self.core.to_vec::<T>()
    }
}

/*impl <'a, 'b, T:ConvertJValueToRust<'a, 'b>> JavaList<'a, 'b, T>
{

}
*/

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

jni_wrapper_cliche_impl! { SatinPowerStroke, "com/purplefrog/batikExperiment/SatinPowerStroke"}

impl<'a, 'b> SatinPowerStroke<'a, 'b> {
    jni_static_method! { 'a, 'b, satinPointsForId(&DocumentWrapper, &str, &AffineTransform, f64, f64)->Vec<Vec<Point2D>> }
    jni_static_method! { 'a, 'b, satinSpinesForId(&DocumentWrapper, &str, &AffineTransform, f64, f64)->ListWrapper<'a,'b> }
    jni_static_method! { 'a, 'b, spinesToPoints(&ListWrapper, f64, bool) -> Vec<Vec<Point2D>> }


}

//

jni_wrapper_cliche_impl! { PathConverter, "com/purplefrog/batikExperiment/PathConverter"}

impl<'a, 'b> PathConverter<'a, 'b> {
    jni_static_method! { 'a, 'b,  shapeFromPathElement(&DocumentWrapper, &str)->ShapeWrapper<'a,'b>}
    jni_static_method! { 'a, 'b, executePath(&PathIterator, f64) -> ListWrapper<'a,'b> }

    pub fn execute_path(
        je: &'b JNIEnv<'a>,
        path: &PathIterator,
        pitch: f64,
    ) -> Result<Vec<Vec<Point2D>>, jni::errors::Error> {
        let tmp: ListWrapper = Self::executePath(je, path, pitch)?;
        let pass1: Vec<ListWrapper> = convert_iterable_to_rust_vec(je, tmp.java_this.as_obj())?;
        let pass2: Vec<Vec<Point2D>> = pass1.iter().map(|list| list.to_vec().unwrap()).collect();
        Ok(pass2)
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

impl<'a:'b, 'b> ByteJarsClassLoader<'a, 'b> {
    jni_static_method! {'a, 'b, setThreadContextLoader(&[&[i8]]) }

    fn fabricate_bjcl_class(je: &'b JNIEnv<'a>)
    ->Result<JClass<'a>, jni::errors::Error> {
        let loader = jni::objects::JObject::null();
        Ok( je.define_class(//"com.purplefrog.batikExperiment.ByteJarsClassLoader"
                            "com/purplefrog/batikExperiment/ByteJarsClassLoader"
                            ,
                        loader,
                        include_bytes!("/home/thoth/src/batik-experiment/target/classes/com/purplefrog/batikExperiment/ByteJarsClassLoader.class"))? )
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
            &[
                <&[&[i8]]>::temporary_into_jvalue(&arg1)],
        )?;

        Ok(())
    }
}

//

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
