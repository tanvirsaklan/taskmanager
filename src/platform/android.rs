//! Android 11 (API 30) and newer, through JNI only. Only framework classes are used.
use super::NotifyStatus;
use jni::errors::Error;
use jni::objects::{JByteArray, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use std::path::PathBuf;

const CHANNEL: &str = "tasks";
const POST: &str = "android.permission.POST_NOTIFICATIONS";

/// Attaches the thread, runs `f` in a local frame and clears any pending Java exception.
fn with_env<T>(f: impl FnOnce(&mut JNIEnv, &JObject) -> Result<T, Error>) -> Result<T, String> {
    let ctx = ndk_context::android_context();
    // SAFETY: tao stores a valid JavaVM and a global reference to the activity before the app starts.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
    let result = env.with_local_frame(64, |env| f(env, &activity));
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result.map_err(|_| "Android could not complete that action.".to_string())
}

fn string<'a>(env: &mut JNIEnv<'a>, s: &str) -> Result<JString<'a>, Error> {
    env.new_string(s)
}

pub fn data_dir() -> Result<PathBuf, String> {
    with_env(|env, act| {
        let dir = env
            .call_method(act, "getFilesDir", "()Ljava/io/File;", &[])?
            .l()?;
        let path: JString = env
            .call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?
            .l()?
            .into();
        let s: String = env.get_string(&path)?.into();
        Ok(PathBuf::from(s))
    })
}

fn manager<'a>(env: &mut JNIEnv<'a>, act: &JObject) -> Result<JObject<'a>, Error> {
    let name = string(env, "notification")?;
    env.call_method(
        act,
        "getSystemService",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        &[JValue::Object(&name)],
    )?
    .l()
}

pub fn notification_status() -> NotifyStatus {
    let on = with_env(|env, act| {
        let m = manager(env, act)?;
        env.call_method(&m, "areNotificationsEnabled", "()Z", &[])?
            .z()
    });
    match on {
        Ok(true) => NotifyStatus::Granted,
        Ok(false) => NotifyStatus::Denied,
        Err(_) => NotifyStatus::Unsupported,
    }
}

fn sdk() -> Result<i32, String> {
    with_env(|env, _| {
        env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
            .i()
    })
}

/// Android 13+ shows a prompt. Older versions allow notifications by default.
pub fn request_notifications() -> Result<(), String> {
    if sdk()? < 33 {
        return match notification_status() {
            NotifyStatus::Granted => Ok(()),
            _ => Err("Turn notifications on in the phone's app settings.".into()),
        };
    }
    with_env(|env, act| {
        let p = string(env, POST)?;
        let list = env.new_object_array(1, "java/lang/String", &p)?;
        env.call_method(
            act,
            "requestPermissions",
            "([Ljava/lang/String;I)V",
            &[JValue::Object(&list), JValue::Int(7)],
        )?;
        Ok(())
    })
}

pub fn show_notification(id: i32, title: &str, body: &str) -> Result<(), String> {
    if notification_status() != NotifyStatus::Granted {
        return Err("Notifications are not allowed.".into());
    }
    with_env(|env, act| {
        let m = manager(env, act)?;
        let channel_id = string(env, CHANNEL)?;
        let channel_name = string(env, "Task alerts")?;
        // IMPORTANCE_HIGH = 4. Creating an existing channel changes nothing.
        let channel = env.new_object(
            "android/app/NotificationChannel",
            "(Ljava/lang/String;Ljava/lang/CharSequence;I)V",
            &[
                JValue::Object(&channel_id),
                JValue::Object(&channel_name),
                JValue::Int(4),
            ],
        )?;
        env.call_method(
            &m,
            "createNotificationChannel",
            "(Landroid/app/NotificationChannel;)V",
            &[JValue::Object(&channel)],
        )?;

        let builder = env.new_object(
            "android/app/Notification$Builder",
            "(Landroid/content/Context;Ljava/lang/String;)V",
            &[JValue::Object(act), JValue::Object(&channel_id)],
        )?;
        let info = env
            .call_method(
                act,
                "getApplicationInfo",
                "()Landroid/content/pm/ApplicationInfo;",
                &[],
            )?
            .l()?;
        let icon = env.get_field(&info, "icon", "I")?.i()?;
        env.call_method(
            &builder,
            "setSmallIcon",
            "(I)Landroid/app/Notification$Builder;",
            &[JValue::Int(icon)],
        )?;
        for (method, text) in [("setContentTitle", title), ("setContentText", body)] {
            let t = string(env, text)?;
            env.call_method(
                &builder,
                method,
                "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;",
                &[JValue::Object(&t)],
            )?;
        }
        env.call_method(
            &builder,
            "setAutoCancel",
            "(Z)Landroid/app/Notification$Builder;",
            &[JValue::Bool(1)],
        )?;

        // Tapping the notification opens the app. FLAG_IMMUTABLE = 0x04000000.
        let pm = env
            .call_method(
                act,
                "getPackageManager",
                "()Landroid/content/pm/PackageManager;",
                &[],
            )?
            .l()?;
        let package = env
            .call_method(act, "getPackageName", "()Ljava/lang/String;", &[])?
            .l()?;
        let intent = env
            .call_method(
                &pm,
                "getLaunchIntentForPackage",
                "(Ljava/lang/String;)Landroid/content/Intent;",
                &[JValue::Object(&package)],
            )?
            .l()?;
        let pending = env
            .call_static_method(
                "android/app/PendingIntent",
                "getActivity",
                "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
                &[
                    JValue::Object(act),
                    JValue::Int(0),
                    JValue::Object(&intent),
                    JValue::Int(0x0400_0000),
                ],
            )?
            .l()?;
        env.call_method(
            &builder,
            "setContentIntent",
            "(Landroid/app/PendingIntent;)Landroid/app/Notification$Builder;",
            &[JValue::Object(&pending)],
        )?;

        let note = env
            .call_method(&builder, "build", "()Landroid/app/Notification;", &[])?
            .l()?;
        env.call_method(
            &m,
            "notify",
            "(ILandroid/app/Notification;)V",
            &[JValue::Int(id), JValue::Object(&note)],
        )?;
        Ok(())
    })
}

/// Writes to Downloads through MediaStore (no storage permission on Android 11+), then reads it back.
pub fn save_file(bytes: &[u8], name: &str) -> Result<String, String> {
    let same = with_env(|env, act| {
        let values = env.new_object("android/content/ContentValues", "()V", &[])?;
        let mime = if name.ends_with(".pdf") { "application/pdf" } else { "application/zip" };
        for (k, v) in [
            ("_display_name", name),
            ("mime_type", mime),
            ("relative_path", "Download"),
        ] {
            let (k, v) = (string(env, k)?, string(env, v)?);
            env.call_method(
                &values,
                "put",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                &[JValue::Object(&k), JValue::Object(&v)],
            )?;
        }
        let resolver = env
            .call_method(
                act,
                "getContentResolver",
                "()Landroid/content/ContentResolver;",
                &[],
            )?
            .l()?;
        let downloads = env
            .get_static_field(
                "android/provider/MediaStore$Downloads",
                "EXTERNAL_CONTENT_URI",
                "Landroid/net/Uri;",
            )?
            .l()?;
        let uri = env
            .call_method(
                &resolver,
                "insert",
                "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;",
                &[JValue::Object(&downloads), JValue::Object(&values)],
            )?
            .l()?;
        if uri.as_raw().is_null() {
            return Err(Error::NullPtr("insert"));
        }

        let out = env
            .call_method(
                &resolver,
                "openOutputStream",
                "(Landroid/net/Uri;)Ljava/io/OutputStream;",
                &[JValue::Object(&uri)],
            )?
            .l()?;
        let array = env.byte_array_from_slice(bytes)?;
        env.call_method(&out, "write", "([B)V", &[JValue::Object(&array)])?;
        env.call_method(&out, "close", "()V", &[])?;

        let input = env
            .call_method(
                &resolver,
                "openInputStream",
                "(Landroid/net/Uri;)Ljava/io/InputStream;",
                &[JValue::Object(&uri)],
            )?
            .l()?;
        let buffer: JByteArray = env.new_byte_array(32 * 1024)?;
        let mut back = Vec::with_capacity(bytes.len());
        loop {
            let n = env
                .call_method(&input, "read", "([B)I", &[JValue::Object(&buffer)])?
                .i()?;
            if n < 0 || back.len() > bytes.len() {
                break;
            }
            let part = env.convert_byte_array(&buffer)?;
            back.extend_from_slice(&part[..n as usize]);
        }
        env.call_method(&input, "close", "()V", &[])?;
        Ok(back == bytes)
    })?;
    if same {
        Ok(format!("Saved to Downloads as {name}"))
    } else {
        Err("The saved file did not match. Please try again.".into())
    }
}
