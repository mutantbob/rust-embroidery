//! experimental library to embed jars into a rust binary.  Did not yet succeed.
use crate::*;

//static mut ByteJarsClassLoader_class:Arc<Mutex<jclass>> = Arc::new(Mutex::new(jni::objects::JObject::null));
/*lazy_static! {
    static ref ByteJarsClassLoader_class: Arc<Mutex<Option<jclass>>> =
        { Arc::new(Mutex::new(None)) };
}*/

/*thread_local! {
pub static ByteJarsClassLoader_class:Option<JClass> = None;
}*/

jni_wrapper_cliche_impl! { ByteJarsClassLoader, "com/purplefrog/batikExperiment/ByteJarsClassLoader" }

impl<'a: 'b, 'b> ByteJarsClassLoader<'a> {
    jni_static_method! {'a, 'b, setThreadContextLoader(&[&[i8]]) }

    fn fabricate_bjcl_class(je: &'b mut JNIEnv<'a>) -> Result<JClass<'a>, jni::errors::Error> {
        let loader = jni::objects::JObject::null();
        je.define_class(//"com.purplefrog.batikExperiment.ByteJarsClassLoader"
                        "com/purplefrog/batikExperiment/ByteJarsClassLoader"
                        ,
                        &loader,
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

    fn get_bjcl_class(je: &'b mut JNIEnv<'a>) -> Result<JClass<'a>, jni::errors::Error> {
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
        je: &'b mut JNIEnv<'a>,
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
