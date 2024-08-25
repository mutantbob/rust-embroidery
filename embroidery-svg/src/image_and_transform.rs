use crate::{jni, RawTransform};
use jni::objects::JObject;
use jni::JNIEnv;
use jni_boilerplate::jni_field;
use jni_boilerplate_helper::{jni_wrapper_cliche_impl, JavaConstructible};
jni_wrapper_cliche_impl! { ImageAndTransform, "com/purplefrog/batikExperiment/ImageAndTransform"}

impl<'a: 'b, 'b> ImageAndTransform<'a> {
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
        Self::extract(&ImageAndTransform::wrap_jobject(env, env.auto_local(src)))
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
