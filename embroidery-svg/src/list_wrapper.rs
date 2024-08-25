use crate::*;

jni_wrapper_cliche_impl! { ListWrapper, "java/util/List" }

impl<'a> ListWrapper<'a> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn to_vec<T: ConvertJValueToRust<'a>>(&self) -> Result<Vec<T>, jni::errors::Error> {
        let mut jni_env = self.jni_env.borrow_mut();
        let list = jni_env.new_local_ref(&self.java_this)?;
        convert_iterable_to_rust_vec(jni_env.deref_mut(), list)
    }
}

//

pub struct JavaList<'a, T: ConvertJValueToRust<'a>> {
    core: ListWrapper<'a>,
    phantom: PhantomData<T>,
}

impl<'a, T: ConvertJValueToRust<'a>> IntoIterator for JavaList<'a, T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.core.to_vec::<T>().unwrap().into_iter()
    }
}

impl<'a, T: ConvertJValueToRust<'a>> From<JavaList<'a, T>> for Result<Vec<T>, jni::errors::Error> {
    fn from(x: JavaList<'a, T>) -> Self {
        x.core.to_vec::<T>()
    }
}

impl<'a, T: ConvertJValueToRust<'a>> JavaSignatureFor for JavaList<'a, T> {
    fn signature_for() -> String {
        "Ljava/util/List;".to_string()
    }
}

impl<'a, T: ConvertJValueToRust<'a>> ConvertJValueToRust<'a> for JavaList<'a, T> {
    fn to_rust(je: &mut JNIEnv<'a>, val: jni::objects::JValueOwned<'a>) -> Result<Self, Error> {
        Ok(JavaList {
            core: ConvertJValueToRust::to_rust(je, val)?,
            phantom: PhantomData,
        })
    }
}

impl<'a, T: ConvertJValueToRust<'a>> JavaList<'a, T> {
    /// # Errors
    ///
    /// if the JNI calls malfunction, they get propagated.
    pub fn to_vec(&self) -> Result<Vec<T>, jni::errors::Error> {
        self.core.to_vec::<T>()
    }
}

impl<'a: 'b, 'b, T: ConvertJValueToRust<'a>> ConvertRustToJValue<'a> for &JavaList<'a, T> {
    type T = AutoLocal<'a, JObject<'a>>;
    fn into_temporary(&self, je: &mut JNIEnv<'a>) -> Result<Self::T, jni::errors::Error> {
        let rval = je.auto_local(je.new_local_ref(&self.core.java_this)?);
        Ok(rval)
    }

    fn temporary_into_jvalue<'s>(tmp: &'s Self::T) -> JValue<'a, 's> {
        jni::objects::JValue::from(tmp)
    }
}

impl<'a, T: ConvertJValueToRust<'a>> ConvertRustToJValue<'a> for JavaList<'a, T> {
    type T = AutoLocal<'a, JObject<'a>>;
    fn into_temporary<'b>(&self, je: &mut JNIEnv<'a>) -> Result<Self::T, jni::errors::Error> {
        let rval = je.auto_local(je.new_local_ref(&self.core.java_this)?);
        Ok(rval)
    }

    fn temporary_into_jvalue<'s>(tmp: &'s Self::T) -> JValue<'a, 's> {
        jni::objects::JValue::from(tmp)
    }
}

impl<'a: 'b, 'b> JavaList<'a, SpineAndSatin<'a>> {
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
