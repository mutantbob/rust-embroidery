use crate::jni::JNIEnv;
use crate::*;
use jni_boilerplate::{jni_constructor, jni_instance_method, jni_static_method};
use jni_boilerplate_helper::{jni_wrapper_cliche_impl, kludge_mut_jnienv};
use regex::Regex;
use std::error::Error;

jni_wrapper_cliche_impl! { DocumentWrapper, "org/w3c/dom/Document"}

impl<'a> DocumentWrapper<'a> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn make_layer_visible(&self, element_id: &str) -> Result<(), jni::errors::Error> {
        ParsedSVGThingy::makeLayerVisible(&mut self.jni_env.borrow_mut(), self, element_id)
    }

    jni_instance_method! { '_, '_, getDocumentElement()->Element<'a>}
}

//

jni_wrapper_cliche_impl! { Element, "org/w3c/dom/Element"}

impl<'a> Element<'a> {
    jni_instance_method! { getAttribute(&str)->String }
    jni_instance_method! { getTagName()->String }
    jni_instance_method! { 'a, getChildNodes()->NodeList<'a> }
}

jni_wrapper_cliche_impl! { NodeList, "org/w3c/dom/NodeList"}

impl<'a> NodeList<'a> {
    jni_instance_method! { getLength() -> i32}
    jni_instance_method! { item(i32) -> Node<'a> }
}

jni_wrapper_cliche_impl! { Node, "org/w3c/dom/Node"}
impl<'a> Node<'a> {
    jni_instance_method! { getChildNodes()->NodeList<'a> }

    pub fn get_element(self) -> Result<Element<'a>, Self> {
        Ok(Element {
            java_this: self.java_this,
            jni_env: self.jni_env,
        })
    }
}

//

jni_wrapper_cliche_impl! { ParsedSVGThingy, "com/purplefrog/batikExperiment/ParsedSVGThingy"}

#[allow(clippy::too_many_arguments)]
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

    jni_field! {doc:DocumentWrapper<'a>}

    jni_constructor! { 'a, 'b, com.purplefrog.batikExperiment.ParsedSVGThingy(&DocumentWrapper<'a>) }
    jni_static_method! { 'a, 'b,  toSVGDoc(&str)-> DocumentWrapper<'a>}
    jni_instance_method! {'a, 'b, pixelsWhatever100x100(&RenderTargetRect<'a>, &str, i32) -> Vec<i8> }
    /// the AffineTransform should transform from SVG coordinate space into rendered image space.
    /// `left_x` becomes 0; `right_x` becomes `rtr.width`;
    /// `top_y` becomes 0; `bottom_y` becomes `rtr.height`.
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

    pub fn view_box_plus(&self) -> Result<ViewBoxPlus, Box<dyn Error>> {
        let doc = self.get_doc()?;
        let root = doc.getDocumentElement()?;
        ViewBoxPlus::from_svg_element(&root)
    }

    #[allow(clippy::type_complexity)]
    /// returns a function that will transform a coordinate from SVG reference frame to the viewbox reference frame
    pub fn unvewbox_transform(&self) -> Result<impl Fn((f32, f32)) -> (f32, f32), Box<dyn Error>> {
        let ViewBoxPlus {
            width,
            height,
            view_box:
                ViewBox {
                    x0,
                    y0,
                    width: w2,
                    height: h2,
                },
        } = self.view_box_plus()?;

        Ok(move |(x, y): (f32, f32)| {
            let x2 = x / width * w2 + x0;
            let y2 = y / height * h2 + y0;
            (x2, y2)
        })
    }
}

//

pub struct ViewBox {
    pub x0: f32,
    pub y0: f32,
    pub width: f32,
    pub height: f32,
}

impl std::str::FromStr for ViewBox {
    type Err = Box<dyn Error>;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let regex = Regex::new("\\s+")?;
        let mut parts = regex.splitn(raw, 4);
        let x0: f32 = parts.next().unwrap().parse()?;
        let y0: f32 = parts.next().unwrap().parse()?;
        let width: f32 = parts.next().unwrap().parse()?;
        let height: f32 = parts.next().unwrap().parse()?;
        Ok(Self {
            x0,
            y0,
            width,
            height,
        })
    }
}

//

pub struct ViewBoxPlus {
    pub width: f32,
    pub height: f32,
    pub view_box: ViewBox,
}

impl ViewBoxPlus {
    pub fn from_svg_element(root: &Element) -> Result<Self, Box<dyn Error>> {
        let width: f32 = root.getAttribute("width")?.parse()?;
        let height: f32 = root.getAttribute("height")?.parse()?;
        let view_box = root.getAttribute("viewBox")?;
        let view_box = view_box.parse().unwrap();
        Ok(Self {
            width,
            height,
            view_box,
        })
    }
}

//

jni_wrapper_cliche_impl! { StitchContext, "com/purplefrog/batikExperiment/ParsedSVGThingy$StitchContext"}

impl<'a: 'b, 'b> StitchContext<'a> {
    /// public StitchContext(AffineTransform xform, double satinPitch, double spineJump)
    /// The xform attribute should ???
    jni_constructor! {'a, 'b, com.purplefrog.batikExperiment.ParsedSVGThingy$StitchContext(&AffineTransform<'a>, f64,f64)}
}

//

jni_wrapper_cliche_impl! { UseData, "com/purplefrog/batikExperiment/ParsedSVGThingy$UseData"}

impl<'a> UseData<'a> {
    jni_field! { xform:AffineTransform<'a>}
    jni_field! { href:String }
}
