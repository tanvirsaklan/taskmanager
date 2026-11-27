//! JNI call into `native/android/.../TaskBridge.kt`.

use jni::objects::{JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};

/// This declaration makes `dx` compile and package the Kotlin module. Calls are
/// made by hand below because application classes must be resolved through the
/// app's class loader, whichever thread Rust is running on.
#[allow(dead_code)]
mod bundled {
    #[manganis::ffi("native/android")]
    extern "Kotlin" {
        pub type TaskBridge;
    }
}

const CLASS: &str = "app.taskmanager.bridge.TaskBridge";

pub fn invoke(request: &str) -> Result<String, String> {
    let android = ndk_context::android_context();
    // SAFETY: both pointers are supplied by the Android runtime through
    // `ndk-context` and stay valid for the life of the process.
    let vm = unsafe { JavaVM::from_raw(android.vm().cast()) }.map_err(describe)?;
    let mut env = vm.attach_current_thread().map_err(describe)?;
    let context = unsafe { JObject::from_raw(android.context().cast()) };

    let result = env.with_local_frame(16, |env| call(env, &context, request));
    if result.is_err() && env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result.map_err(describe)
}

fn call(env: &mut JNIEnv<'_>, context: &JObject<'_>, request: &str) -> jni::errors::Result<String> {
    let loader =
        env.call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()?;
    let name = env.new_string(CLASS)?;
    let class: JClass = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?
        .into();
    let request = env.new_string(request)?;
    let reply: JString = env
        .call_static_method(
            &class,
            "invoke",
            "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(context), JValue::Object(&request)],
        )?
        .l()?
        .into();
    let reply = env.get_string(&reply)?.into();
    Ok(reply)
}

fn describe(error: jni::errors::Error) -> String {
    format!("Android error: {error}")
}
