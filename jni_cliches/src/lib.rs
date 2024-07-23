use filler::StitchFillPlan;
use jni::objects::{JObject, JValue};
use jni::{InitArgs, InitArgsBuilder, JNIEnv, JNIVersion, JavaVM};
use std::convert::TryInto;

//

#[derive(Debug)]
pub enum ErrorPile {
    IO(std::io::Error),
    JNI(jni::errors::Error),
    IMAGE(image::ImageError),
}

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

//
//
//

pub fn replace_repo(src: &str) -> String {
    let home = std::env::var("HOME").expect("missing HOME environment variable");
    let repo = format!("{home}/.m2/repository");
    src.replace("\"$REPO\"", &repo)
}

pub fn build_batik_jvm() -> Result<JavaVM, jni::errors::Error> {
    build_simple_jvm8(&heinous_classpath())
}

fn heinous_classpath() -> String {
    let x = include_bytes!("../batik-classpath.txt");
    let x = &x[0..x.len() - 1];
    let class_path = String::from_utf8(x.to_vec()).unwrap();
    let rval = replace_repo(&class_path);
    println!("{}", rval);

    rval
}

//

/// # Errors
///
/// if the JNI calls malfunction, they get propagated.
pub fn build_simple_jvm8(classpath: &str) -> Result<JavaVM, jni::errors::Error> {
    let jvm_args = jvm8_args_with_classpath(classpath);
    let jvm: JavaVM = JavaVM::new(jvm_args)?;

    Ok(jvm)
}

/// # Panics
///
/// if the construction of the JVM initialization arguments malfunctions
#[must_use]
pub fn jvm8_args_with_classpath(classpath: &str) -> InitArgs {
    InitArgsBuilder::new()
        .version(JNIVersion::V8)
        .option("-Xcheck:jni")
        .option(&format!("-Djava.class.path={classpath}",))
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
pub fn copy_from_bytearray(je: &JNIEnv, rgbs: &mut JObject) -> Result<Vec<i8>, jni::errors::Error> {
    let blen = je.get_array_length(**rgbs)?.try_into().expect("wrap");
    je.exception_check()?;
    let mut rgbs3: Vec<i8> = vec![0; blen];
    println!("byte array length = {blen}",);

    je.get_byte_array_region(**rgbs, 0, &mut rgbs3)?;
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
    src_float_array: &mut JObject,
) -> Result<Vec<f32>, jni::errors::Error> {
    let blen = je
        .get_array_length(**src_float_array)?
        .try_into()
        .expect("wrap");
    je.exception_check()?;
    let mut float_array: Vec<f32> = vec![0.; blen];
    println!("float array length = {blen}",);

    je.get_float_array_region(**src_float_array, 0, &mut float_array)?;
    je.exception_check()?;

    Ok(float_array)
}

/// # Errors
///
/// if the JNI calls malfunction, they get propagated.
#[allow(clippy::cast_possible_truncation)]
pub fn convert_array_point2d_double(
    je: &JNIEnv,
    stitches: &mut JObject,
) -> Result<Vec<(f32, f32)>, jni::errors::Error> {
    convert_java_array(je, stitches, |je, p2d| {
        let x: JValue = je.get_field(*p2d, "x", "D")?;
        let y = je.get_field(*p2d, "y", "D")?;
        Ok((x.d()? as f32, y.d()? as f32))
    })
}

/// # Errors
///
/// if the JNI calls malfunction, they get propagated.
pub fn convert_array2_point2d_double(
    je: &JNIEnv,
    stitches: &mut JObject,
) -> Result<Vec<Vec<(f32, f32)>>, jni::errors::Error> {
    convert_java_array(je, stitches, convert_array_point2d_double)
}

/// # Errors
///
/// if the JNI calls malfunction, they get propagated.
pub fn convert_java_array<T, F>(
    je: &JNIEnv,
    array: &mut JObject,
    converter: F,
) -> Result<Vec<T>, jni::errors::Error>
where
    F: Fn(&JNIEnv, &mut JObject) -> Result<T, jni::errors::Error>,
{
    let mut rval: Vec<T> = Vec::new();

    let len = je.get_array_length(**array)?;

    for i in 0..len {
        let mut item = je.get_object_array_element(**array, i)?;
        rval.push(converter(je, &mut item)?);
        je.delete_local_ref(item)?;
    }

    Ok(rval)
}

pub fn fill_plan_1(pitch: f32) -> StitchFillPlan {
    StitchFillPlan::tatami(pitch, 4.)
}
