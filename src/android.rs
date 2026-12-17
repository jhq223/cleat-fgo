//! Android package metadata and download notifications, implemented through JNI.
use cleat::android::{
    jni::{
        self, Env, JValue, jni_sig, jni_str,
        objects::{JClass, JObject, JString},
    },
    with_java,
};
use std::path::Path;

mod notifications;
pub use notifications::{DownloadProgress, apk_status, clear_apk_notification, data_status};

fn context<'a>(env: &mut Env<'a>) -> jni::errors::Result<JObject<'a>> {
    env.call_static_method(
        jni_str!("android/app/ActivityThread"),
        jni_str!("currentApplication"),
        jni_sig!("()Landroid/app/Application;"),
        &[],
    )?
    .l()
}

pub fn version_code() -> Result<i64, String> {
    with_java(|env| {
        let app = context(env)?;
        let package = env
            .call_method(
                &app,
                jni_str!("getPackageName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let manager = env
            .call_method(
                &app,
                jni_str!("getPackageManager"),
                jni_sig!("()Landroid/content/pm/PackageManager;"),
                &[],
            )?
            .l()?;
        let info = env
            .call_method(
                &manager,
                jni_str!("getPackageInfo"),
                jni_sig!("(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;"),
                &[JValue::Object(&package), JValue::Int(0)],
            )?
            .l()?;
        Ok(i64::from(
            env.get_field(&info, jni_str!("versionCode"), jni_sig!("I"))?
                .i()?,
        ))
    })
    .map_err(|e| e.to_string())
}

pub fn validate_apk(path: &Path, expected_code: i64) -> Result<(), String> {
    let (package, code) = with_java(|env| {
        let app = context(env)?;
        let manager = env
            .call_method(
                &app,
                jni_str!("getPackageManager"),
                jni_sig!("()Landroid/content/pm/PackageManager;"),
                &[],
            )?
            .l()?;
        let path = env.new_string(path.to_string_lossy())?;
        let info = env
            .call_method(
                &manager,
                jni_str!("getPackageArchiveInfo"),
                jni_sig!("(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;"),
                &[JValue::Object(&path), JValue::Int(0)],
            )?
            .l()?;
        let package = env
            .get_field(
                &info,
                jni_str!("packageName"),
                jni_sig!("Ljava/lang/String;"),
            )?
            .l()?;
        let package = JString::cast_local(env, package)?.try_to_string(env)?;
        let code = i64::from(
            env.get_field(&info, jni_str!("versionCode"), jni_sig!("I"))?
                .i()?,
        );
        Ok((package, code))
    })
    .map_err(|e| e.to_string())?;
    if package != "com.aniplex.fategrandorder" || code != expected_code {
        return Err("downloaded APK package/version differs from its manifest".into());
    }
    Ok(())
}

/// A Rust worker has the boot class loader. Resolve the packaged UI through
/// the application's loader, then let it post onto Android's main looper.
fn dialog_class<'a>(env: &mut Env<'a>, app: &JObject<'a>) -> jni::errors::Result<JClass<'a>> {
    let loader = env
        .call_method(
            app,
            jni_str!("getClassLoader"),
            jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;
    let name = env.new_string("org.cleat.fgo.UpdateDialog")?;
    let class = env
        .call_method(
            loader,
            jni_str!("loadClass"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
            &[JValue::Object(&name)],
        )?
        .l()?;
    JClass::cast_local(env, class)
}

pub fn prompt_update(label: &str, path: Option<&Path>) -> Result<(), String> {
    let dialog = with_java(|env| {
        let app = context(env)?;
        let class = dialog_class(env, &app)?;
        let label = env.new_string(label)?;
        let file = match path {
            Some(path) => JObject::from(env.new_string(path.to_string_lossy())?),
            None => JObject::null(),
        };
        env.call_static_method(
            &class,
            jni_str!("show"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(&label), JValue::Object(&file)],
        )?;
        Ok(())
    });
    let notification = notifications::notify_update(label, path);
    if let Err(error) = &notification {
        log::warn!("APK notification: {error}");
    }
    if let Err(error) = dialog {
        log::warn!("APK dialog: {error}");
        if !matches!(notification, Ok(true)) {
            return Err(error.to_string());
        }
    }
    Ok(())
}
