use filler::StitchFillPlan;
pub use jni;
use jni::errors::{StartJvmError, StartJvmResult};
use jni::objects::{JByteArray, JFloatArray, JObject, JObjectArray, JValueOwned};
use jni::{InitArgs, InitArgsBuilder, JNIEnv, JNIVersion, JavaVM};
use std::convert::TryInto;
use std::fmt::{Display, Formatter};

//

#[derive(Debug)]
pub enum ErrorPile {
    IO(std::io::Error),
    JNI(jni::errors::Error),
    IMAGE(image::ImageError),
    JSTART(StartJvmError),
}

impl Display for ErrorPile {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ErrorPile {}

macro_rules! error_from {
    ( $ename:ident, $cls:ty) => {
        impl From<$cls> for ErrorPile {
            fn from(err: $cls) -> Self {
                ErrorPile::$ename(err)
            }
        }
    };
}

error_from! { IO, std::io::Error }
error_from! { JNI, jni::errors::Error }
error_from! { IMAGE, image::ImageError }
error_from! { JSTART, StartJvmError }

//
//
//

#[must_use]
pub fn replace_repo(src: &str) -> String {
    let home = std::env::var("HOME").expect("missing HOME environment variable");
    let repo = format!("{home}/.m2/repository");
    src.replace("\"$REPO\"", &repo)
}

pub fn build_batik_jvm() -> StartJvmResult<JavaVM> {
    build_simple_jvm8(&heinous_classpath())
}

fn heinous_classpath() -> String {
    let x = include_bytes!("../batik-classpath.txt");
    let x = &x[0..x.len() - 1];
    let class_path = String::from_utf8(x.to_vec()).unwrap();
    let rval = replace_repo(&class_path);
    if false {
        println!("{rval}");
    }
    rval
}

//

/// # Errors
///
/// if the JNI calls malfunction, they get propagated.
pub fn build_simple_jvm8(classpath: &str) -> StartJvmResult<JavaVM> {
    let jvm_args = jvm8_args_with_classpath(classpath);
    let jvm: JavaVM = JavaVM::new(jvm_args)?;

    Ok(jvm)
}

/// # Panics
///
/// if the construction of the JVM initialization arguments malfunctions
#[must_use]
pub fn jvm8_args_with_classpath(classpath: &str) -> InitArgs {
    let java_class_path = format!("-Djava.class.path={classpath}",);
    InitArgsBuilder::new()
        .version(JNIVersion::V8)
        .option("-Xcheck:jni")
        .option(java_class_path)
        .option("-Djava.awt.headless=true")
        .build()
        .expect("impossible, failed to construct JVM initialization args")
}

//

/// # Errors
///
/// if the JNI calls malfunction, they get propagated.
/// # Panics
///
/// if scalar value conversions malfunction
pub fn copy_from_bytearray(je: &JNIEnv, rgbs: &JByteArray) -> Result<Vec<i8>, jni::errors::Error> {
    let blen = je.get_array_length(rgbs)?.try_into().expect("wrap");
    je.exception_check()?;
    let mut rgbs3: Vec<i8> = vec![0; blen];
    println!("byte array length = {blen}",);

    je.get_byte_array_region(rgbs, 0, &mut rgbs3)?;
    je.exception_check()?;

    Ok(rgbs3)
}

/// # Errors
///
/// if the JNI calls malfunction, they get propagated.
/// # Panics
///
/// if scalar value conversions malfunction
pub fn copy_from_floatarray(
    je: &JNIEnv,
    src_float_array: &mut JFloatArray,
) -> Result<Vec<f32>, jni::errors::Error> {
    let blen = je
        .get_array_length(src_float_array)?
        .try_into()
        .expect("wrap");
    je.exception_check()?;
    let mut float_array: Vec<f32> = vec![0.; blen];
    println!("float array length = {blen}",);

    je.get_float_array_region(src_float_array, 0, &mut float_array)?;
    je.exception_check()?;

    Ok(float_array)
}

/// # Errors
///
/// if the JNI calls malfunction, they get propagated.
#[allow(clippy::cast_possible_truncation)]
pub fn convert_array_point2d_double(
    je: &mut JNIEnv,
    stitches: &JObject,
) -> Result<Vec<(f32, f32)>, jni::errors::Error> {
    let raw = stitches.as_raw();
    let ar = unsafe { JObjectArray::from_raw(raw) }; // XXX this violates the "no other JObject" rule

    convert_java_array(je, &ar, |je, p2d| {
        let x: JValueOwned = je.get_field(p2d, "x", "D")?;
        let y = je.get_field(p2d, "y", "D")?;
        Ok((x.d()? as f32, y.d()? as f32))
    })
}

/// # Errors
///
/// if the JNI calls malfunction, they get propagated.
pub fn convert_array2_point2d_double(
    je: &mut JNIEnv,
    stitches: &JObjectArray,
) -> Result<Vec<Vec<(f32, f32)>>, jni::errors::Error> {
    convert_java_array(je, stitches, convert_array_point2d_double)
}

/// # Errors
///
/// if the JNI calls malfunction, they get propagated.
pub fn convert_java_array<T, F>(
    je: &mut JNIEnv,
    array: &JObjectArray,
    converter: F,
) -> Result<Vec<T>, jni::errors::Error>
where
    F: Fn(&mut JNIEnv, &JObject) -> Result<T, jni::errors::Error>,
{
    let mut rval: Vec<T> = Vec::new();

    let len = je.get_array_length(array)?;

    for i in 0..len {
        let item = je.get_object_array_element(array, i)?;
        rval.push(converter(je, &item)?);
        je.delete_local_ref(item)?;
    }

    Ok(rval)
}

pub fn fill_plan_1(pitch: f32) -> StitchFillPlan {
    StitchFillPlan::tatami(pitch, 4.)
}
