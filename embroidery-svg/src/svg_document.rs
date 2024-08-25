use crate::jni::JNIEnv;
use crate::*;
use jni_boilerplate::{jni_constructor, jni_instance_method, jni_static_method};
use jni_boilerplate_helper::{jni_wrapper_cliche_impl, kludge_mut_jnienv};
use std::ops::DerefMut;

jni_wrapper_cliche_impl! { DocumentWrapper, "org/w3c/dom/Document"}

impl<'a: 'b, 'b> DocumentWrapper<'a> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn make_layer_visible(&self, element_id: &str) -> Result<(), jni::errors::Error> {
        ParsedSVGThingy::makeLayerVisible(self.jni_env.borrow_mut().deref_mut(), self, element_id)
    }
}

//

jni_wrapper_cliche_impl! { ParsedSVGThingy, "com/purplefrog/batikExperiment/ParsedSVGThingy"}

impl<'a: 'b, 'b> ParsedSVGThingy<'a> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    #[must_use]
    pub fn wrap(jni_env: &'b JNIEnv<'a>, java_this: JObject<'a>) -> ParsedSVGThingy<'a> {
        let java_this = jni_env.auto_local(java_this);
        let jni_env = kludge_mut_jnienv!(jni_env);
        ParsedSVGThingy { java_this, jni_env }
    }

    jni_constructor! { 'a, 'b, com.purplefrog.batikExperiment.ParsedSVGThingy(&DocumentWrapper<'a>) }
    jni_static_method! { 'a, 'b,  toSVGDoc(&str)-> DocumentWrapper<'a>}
    jni_instance_method! {'a, 'b, pixelsWhatever100x100(&RenderTargetRect<'a>, &str, i32) -> Vec<i8> }
    jni_instance_method! {'a, 'b, pixelsWhatever(&RenderTargetRect<'a>, &str, i32, &AffineTransform<'a>) -> Vec<i8> }
    //    public List<List<Point2D.Double>> stitchAlongPath(String elementId, StitchContext ctx)
    jni_instance_method! {'a, 'b, stitchAlongPath(&str, &StitchContext<'a>) -> ThingAndTransform<'a, JavaList<'a, JavaList<'a, Point2D>>>}
    //    public List<SpineAndSatin> satinPowerStrokeElement(String id, AffineTransform xform, double pitch, double spineJump)
    jni_instance_method! {'a, 'b, satinPowerStrokeElement(&str, &AffineTransform<'a>, f64, f64) ->  JavaList<'a, SpineAndSatin<'a>>}
    //    public List<Point2D.Double> polySatinBridge(String elementId, int breakIdx1, boolean open1, int breakIdx2, boolean open2, boolean reversed, StitchContext ctx)
    jni_instance_method! {'a, 'b, polySatinBridge(&str, i32, bool, i32, bool, bool, &StitchContext<'a>) -> ThingAndTransform<'a, JavaList<'a, Point2D>> }
    jni_instance_method! {'a, 'b, satinStitchPath(&str, &AffineTransform<'a>, f64, f64, &LinecapFunction<'a>, &LinecapFunction<'a>) -> JavaList<'a, SpineAndSatin<'a>> }
    jni_instance_method! {'a, 'b, getUseElement(&str) -> UseData<'a> }
    jni_static_method! { 'a, 'b, transformForRect(f64, f64, f64, f64, i32, i32) -> AffineTransform<'a> }
    jni_static_method! { 'a, 'b, makeLayerVisible(&DocumentWrapper<'a>, &str) }
}

//

jni_wrapper_cliche_impl! { StitchContext, "com/purplefrog/batikExperiment/ParsedSVGThingy$StitchContext"}

impl<'a: 'b, 'b> StitchContext<'a> {
    //public StitchContext(AffineTransform xform, double satinPitch, double spineJump)
    jni_constructor! {'a, 'b, com.purplefrog.batikExperiment.ParsedSVGThingy$StitchContext(&AffineTransform<'a>, f64,f64)}
}

//

jni_wrapper_cliche_impl! { UseData, "com/purplefrog/batikExperiment/ParsedSVGThingy$UseData"}

impl<'a: 'b, 'b> UseData<'a> {
    jni_field! { xform:AffineTransform<'a>}
    jni_field! { href:String }
}
