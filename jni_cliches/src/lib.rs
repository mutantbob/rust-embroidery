use jni::{JNIEnv, JavaVM, InitArgsBuilder, JNIVersion, InitArgs};
use jni::objects::{JObject, JValue};
use filler::{RGBImage, StitchFillPlan, StitchFillPattern};

//

#[derive(Debug)]
pub enum ErrorPile
{
    IO(std::io::Error),
    JNI(jni::errors::Error),
    IMAGE(image::ImageError),
}

macro_rules! error_from {
( $ename:ident, $cls:ty) => {
impl From<$cls> for ErrorPile {
    fn from(err: $cls) -> Self { ErrorPile::$ename(err) }
}
}
}

error_from! { IO, std::io::Error }
error_from! { JNI, jni::errors::Error }
error_from! { IMAGE, image::ImageError }

//

pub fn build_simple_jvm8(classpath:&str) -> Result<JavaVM,jni::errors::Error> {
    let jvm_args = jvm8_args_with_classpath(&classpath);
    let jvm: JavaVM = JavaVM::new(jvm_args)?;

    Ok(jvm)
}

pub fn jvm8_args_with_classpath(classpath: &&str) -> InitArgs {
    let jvm_args = InitArgsBuilder::new()
        .version(JNIVersion::V8)
        .option("-Xcheck:jni")
        .option(&format!("-Djava.class.path={}", classpath))
        .option("-Djava.awt.headless=true")
        .build()
        .expect("impossible, failed to construct JVM initialization args");
    jvm_args
}

//

#[allow(non_camel_case_types)]
pub struct ImageAndTransform_IX
{
    pub width:usize,
    pub height:usize,
    pub rgbs:Vec<u8>,
    pub transform: [f32;6],
}

impl ImageAndTransform_IX
{
    pub fn extract(env : &JNIEnv, src : JObject) -> Result<ImageAndTransform_IX, jni::errors::Error>
    {
        let width:i32 = env.get_field(src, "width", "I")?.i()?;
        let height:i32 = env.get_field(src, "height", "I")?.i()?;
        let mut rgbs_:JObject = env.get_field(src, "rgbs", "[B")?.l()?;

        let mut transform: JObject = env.get_field(src, "transform", "[F")?.l()?;
        let transform_v:Vec<f32> = copy_from_floatarray(env, &mut transform)?;
        let transform_a:[f32;6] = [
            transform_v[0],
            transform_v[1],
            transform_v[2],
            transform_v[3],
            transform_v[4],
            transform_v[5],
        ];

        let rval = ImageAndTransform_IX {
            width: width as usize,
            height: height as usize,
            rgbs: copy_from_bytearray(env, &mut rgbs_)?.iter().map(|i| *i as u8).collect(),
            transform: transform_a,
        };

        return Ok(rval);
    }

    pub fn transformed(&self, (x,y):(f32,f32)) ->(f32,f32)
    {
        let x2 = x*self.transform[0] + y*self.transform[1] + self.transform[2];
        let y2 = x*self.transform[3] + y*self.transform[4] + self.transform[5];
        return (x2,y2);
    }

    pub fn convert(&self) ->RGBImage
    {
        return RGBImage::new(self.width as i32, self.height as i32, self.rgbs.clone());
    }

    pub fn dilate(&mut self, count: usize)
    {
        let mut i2 = self.convert();
        for _i in 0..count {
            i2 = filler::dilate_image(&i2, (0, 0, 255), (255, 0, 0));
        }
        self.rgbs = i2.rgbs;
    }
}

pub fn copy_from_bytearray(je: &JNIEnv, rgbs: &mut JObject) -> Result<Vec<i8>, jni::errors::Error>
{

    let blen = je.get_array_length(**rgbs)? as usize;
    je.exception_check()?;
    let mut rgbs3: Vec<i8> = vec![0; blen];
    println!("byte array length = {}", blen);

    je.get_byte_array_region(**rgbs, 0, &mut rgbs3)?;
    je.exception_check()?;

    return Ok(rgbs3);
}

pub fn copy_from_floatarray(je: &JNIEnv, src_float_array: &mut JObject) -> Result<Vec<f32>, jni::errors::Error>
{

    let blen = je.get_array_length(**src_float_array)? as usize;
    je.exception_check()?;
    let mut float_array: Vec<f32> = vec![0.; blen];
    println!("float array length = {}", blen);

    je.get_float_array_region(**src_float_array, 0, &mut float_array)?;
    je.exception_check()?;

    return Ok(float_array);
}

pub fn convert_array_point2d_double(je: &JNIEnv, stitches: &mut JObject) -> Result< Vec<(f32,f32)>, jni::errors::Error >
{
    return convert_java_array(je, stitches,
                              |je, p2d| {
                                  let x: JValue = je.get_field(*p2d, "x", "D")?;
                                  let y = je.get_field(*p2d, "y", "D")?;
                                  return Ok( (x.d()? as f32, y.d()? as f32) );
                              });
}

pub fn convert_array2_point2d_double(je: &JNIEnv, stitches: &mut JObject) -> Result< Vec<Vec<(f32,f32)>>, jni::errors::Error >
{
    return convert_java_array(je, stitches, convert_array_point2d_double);
}

pub fn convert_java_array<T,F>(je: &JNIEnv, array: &mut JObject, converter:F) -> Result<Vec<T>, jni::errors::Error>
    where F: Fn(&JNIEnv, &mut JObject) -> Result<T, jni::errors::Error>
{
    let mut rval:Vec<T> = Vec::new();

    let len = je.get_array_length(**array)?;

    for i in 0..len {
        let mut item = je.get_object_array_element(**array, i)?;
        rval.push(converter(je, &mut item)?);
        je.delete_local_ref(item)?;
    }

    return Ok(rval);

}

pub fn fill_plan_1(pitch: f32) -> StitchFillPlan {
    StitchFillPlan::new(0., pitch, StitchFillPattern::tatami(4.), 0.)
}
