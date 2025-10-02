use crate::*;

jni_wrapper_cliche_impl! {JRawTransform, "com/purplefrog/batikExperiment/RawTransform"}

impl<'a> JRawTransform<'a> {
    jni_field! { m00: f64}
    jni_field! { m10: f64}
    jni_field! { m01: f64}
    jni_field! { m11: f64}
    jni_field! { m02: f64}
    jni_field! { m12: f64}
}

#[derive(Copy, Clone, Debug)]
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

impl<'a, T> ThingAndTransform<'a, T>
where
    for<'c> &'c T: ConvertRustToJValue<'a>,
    T: ConvertJValueToRust<'a> + JavaSignatureFor + ConvertRustToJValue<'a>,
{
    jni_field! {thing: T = java.lang.Object}
    jni_field! {xform: JRawTransform<'a>}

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
        I: IntoIterator<Item = JavaList<'a, Point2D>>,
    {
        vec.into_iter()
            .map(|run| run.to_vec().map(|run| Self::apply_transform_v(run, xform)))
            .collect()
    }
}

impl<'a> ThingAndTransform<'a, JavaList<'a, Point2D>> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn apply_transform(&self) -> Result<Vec<(f32, f32)>, jni::errors::Error> {
        let thing: JavaList<'a, Point2D> = self.get_thing()?;
        let xform: RawTransform = RawTransform::convert(&self.get_xform()?)?;
        let vec: Vec<Point2D> = thing.to_vec()?;
        Ok(Self::apply_transform_v(vec, &xform))
    }
}

impl<'a> ThingAndTransform<'a, JavaList<'a, JavaList<'a, Point2D>>> {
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

jni_wrapper_cliche_impl! { AffineTransform, "java/awt/geom/AffineTransform"}

impl<'a, 'b> AffineTransform<'a> {
    jni_constructor! { 'a, 'b, java.awt.geom.AffineTransform() }
    jni_constructor! { 'a, 'b, from_scalars=java.awt.geom.AffineTransform(f32,f32,f32,f32,f32,f32,) }
    jni_instance_method! {'a, 'b, getScaleX()->f64 }
    jni_instance_method! {'a, 'b, getShearX()->f64 }
    jni_instance_method! {'a, 'b, getShearY()->f64 }
    jni_instance_method! {'a, 'b, getScaleY()->f64 }
    jni_instance_method! {'a, 'b, getTranslateX()->f64 }
    jni_instance_method! {'a, 'b, getTranslateY()->f64 }
    jni_instance_method! {'a, 'b, transform(&Point2D_java<'a>, &Point2D_java<'a>)-> Point2D_java<'a> }

    jni_instance_method! {'a, 'b, createInverse() -> AffineTransform<'a>}
    jni_instance_method! {'a, 'b, concatenate(&AffineTransform<'a>) }
    jni_static_method! {'a, 'b, getScaleInstance(f64, f64) -> AffineTransform<'a>}

    #[allow(clippy::cast_possible_truncation)]
    pub fn apply(&self, point: &Point2D) -> Result<Point2D, Error> {
        let mut je = self.jni_env.borrow_mut();
        let dst = Point2Df32_java::new(&mut je, 0.0, 0.0)?;
        let src = point.to_java(&mut je)?;
        drop(je);
        let tmp = self.transform(&src, &dst.downcast())?;
        let x = tmp.getX()? as f32;
        let y = tmp.getY()? as f32;
        Ok(Point2D { x, y })
    }
}

impl std::fmt::Display for AffineTransform<'_> {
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
