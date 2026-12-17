//! Notifications and foreground dialog status for both update workers.
use super::{context, dialog_class};
use cleat::android::{
    jni::{self, Env, JValue, jni_sig, jni_str, objects::JObject},
    with_java,
};
use std::path::Path;

const CHANNEL: &str = "cleat_fgo_updates";
const NOTIFICATION_ID: i32 = 0x434c4541;
const RELEASE_PAGE: &str = "https://github.com/jhq223/cleat-fgo-build/releases/latest";

const DATA_ID: i32 = NOTIFICATION_ID + 1;

enum Action<'a> {
    None,
    Release,
    Install(&'a Path),
}

fn dialog_status(apk: bool, message: &str) {
    let result = with_java(|env| {
        let app = context(env)?;
        let class = dialog_class(env, &app)?;
        let message = env.new_string(message)?;
        env.call_static_method(
            &class,
            jni_str!("progress"),
            jni_sig!("(ZLjava/lang/String;)V"),
            &[JValue::Bool(apk), JValue::Object(&message)],
        )?;
        Ok(())
    });
    if let Err(error) = result {
        log::warn!("progress dialog: {error}");
    }
}

pub fn apk_status(message: &str) {
    dialog_status(true, message);
}

pub fn clear_apk_notification() {
    cancel(NOTIFICATION_ID);
}

pub fn data_status(message: &str, percent: Option<i32>) {
    dialog_status(false, message);
    if message.is_empty() {
        cancel(DATA_ID);
    } else if let Err(error) = post(
        DATA_ID,
        "FGO 汉化数据",
        message,
        Some((percent.unwrap_or_default(), percent.is_none())),
        true,
        Action::None,
    ) {
        log::warn!("translation notification: {error}");
    }
}

fn cancel(id: i32) {
    let result = with_java(|env| {
        let app = context(env)?;
        let manager = service(env, &app, "notification")?;
        let tag = env.new_string(CHANNEL)?;
        env.call_method(
            &manager,
            jni_str!("cancel"),
            jni_sig!("(Ljava/lang/String;I)V"),
            &[JValue::Object(&tag), JValue::Int(id)],
        )?;
        Ok(())
    });
    if let Err(error) = result {
        log::warn!("cancel update notification: {error}");
    }
}

#[derive(Default)]
pub struct DownloadProgress {
    reported_error: bool,
}

impl DownloadProgress {
    pub fn update(&mut self, percent: i32, text: &str) {
        apk_status(&format!("下载 APK　{text}"));
        let result = post(
            NOTIFICATION_ID,
            "FGO 更新下载中",
            text,
            Some((percent, false)),
            true,
            Action::None,
        );
        self.report(result);
    }

    pub fn verifying(&mut self) {
        apk_status("正在校验 APK…");
        let result = post(
            NOTIFICATION_ID,
            "正在校验 FGO 安装包",
            "下载完成",
            Some((0, true)),
            true,
            Action::None,
        );
        self.report(result);
    }

    pub fn failed(&mut self) {
        apk_status("APK 下载或校验失败，稍后重试");
        let result = post(
            NOTIFICATION_ID,
            "FGO 更新未完成",
            "稍后自动重试，点击打开下载页",
            None,
            false,
            Action::Release,
        );
        self.report(result);
    }

    fn report(&mut self, result: Result<bool, String>) {
        if self.reported_error {
            return;
        }
        match result {
            Ok(true) => return,
            Ok(false) => log::info!("APK notifications are disabled in Android settings"),
            Err(error) => log::warn!("APK notification: {error}"),
        }
        self.reported_error = true;
    }
}

pub fn notify_update(version: &str, path: Option<&Path>) -> Result<bool, String> {
    let (title, action) = match path {
        Some(file) => ("FGO 更新已就绪，点击安装", Action::Install(file)),
        None => ("FGO 有可用更新，点击下载", Action::Release),
    };
    post(NOTIFICATION_ID, title, version, None, false, action)
}

fn service<'a>(
    env: &mut Env<'a>,
    app: &JObject<'a>,
    name: &str,
) -> jni::errors::Result<JObject<'a>> {
    let name = env.new_string(name)?;
    env.call_method(
        app,
        jni_str!("getSystemService"),
        jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
        &[JValue::Object(&name)],
    )?
    .l()
}

fn post(
    id: i32,
    title: &str,
    text: &str,
    progress: Option<(i32, bool)>,
    ongoing: bool,
    action: Action<'_>,
) -> Result<bool, String> {
    with_java(|env| {
        let app = context(env)?;
        let manager = service(env, &app, "notification")?;
        let sdk = env.get_static_field(jni_str!("android/os/Build$VERSION"), jni_str!("SDK_INT"), jni_sig!("I"))?.i()?;
        let channel_id = env.new_string(CHANNEL)?;
        if sdk >= 26 {
            let name = env.new_string("FGO 更新")?;
            let channel = env.new_object(jni_str!("android/app/NotificationChannel"), jni_sig!("(Ljava/lang/String;Ljava/lang/CharSequence;I)V"), &[JValue::Object(&channel_id), JValue::Object(&name), JValue::Int(2)])?;
            env.call_method(&manager, jni_str!("createNotificationChannel"), jni_sig!("(Landroid/app/NotificationChannel;)V"), &[JValue::Object(&channel)])?;
            let channel = env.call_method(&manager, jni_str!("getNotificationChannel"), jni_sig!("(Ljava/lang/String;)Landroid/app/NotificationChannel;"), &[JValue::Object(&channel_id)])?.l()?;
            if !channel.is_null() && env.call_method(&channel, jni_str!("getImportance"), jni_sig!("()I"), &[])?.i()? == 0 {
                return Ok(false);
            }
        }
        if !env.call_method(&manager, jni_str!("areNotificationsEnabled"), jni_sig!("()Z"), &[])?.z()? {
            return Ok(false);
        }
        let builder = if sdk >= 26 {
            env.new_object(jni_str!("android/app/Notification$Builder"), jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"), &[JValue::Object(&app), JValue::Object(&channel_id)])?
        } else {
            env.new_object(jni_str!("android/app/Notification$Builder"), jni_sig!("(Landroid/content/Context;)V"), &[JValue::Object(&app)])?
        };
        let icon = jni_str!("stat_sys_download");
        let icon = env.get_static_field(jni_str!("android/R$drawable"), icon, jni_sig!("I"))?.i()?;
        env.call_method(&builder, jni_str!("setSmallIcon"), jni_sig!("(I)Landroid/app/Notification$Builder;"), &[JValue::Int(icon)])?;
        for (method, value) in [(jni_str!("setContentTitle"), title), (jni_str!("setContentText"), text)] {
            let value = env.new_string(value)?;
            env.call_method(&builder, method, jni_sig!("(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;"), &[JValue::Object(&value)])?;
        }
        for (method, value) in [
            (jni_str!("setOngoing"), ongoing),
            (jni_str!("setOnlyAlertOnce"), true),
            (jni_str!("setAutoCancel"), !ongoing),
            (jni_str!("setShowWhen"), false),
        ] {
            env.call_method(&builder, method, jni_sig!("(Z)Landroid/app/Notification$Builder;"), &[JValue::Bool(value)])?;
        }
        if let Some((percent, indeterminate)) = progress {
            env.call_method(&builder, jni_str!("setProgress"), jni_sig!("(IIZ)Landroid/app/Notification$Builder;"), &[JValue::Int(100), JValue::Int(percent), JValue::Bool(indeterminate)])?;
        }
        if let Some(intent) = action_intent(env, &app, action)? {
            let pending = env.call_static_method(
                jni_str!("android/app/PendingIntent"), jni_str!("getActivity"),
                jni_sig!("(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;"),
                &[JValue::Object(&app), JValue::Int(id), JValue::Object(&intent), JValue::Int(0x0c000000)],
            )?.l()?;
            env.call_method(&builder, jni_str!("setContentIntent"), jni_sig!("(Landroid/app/PendingIntent;)Landroid/app/Notification$Builder;"), &[JValue::Object(&pending)])?;
        }
        let notification = env.call_method(&builder, jni_str!("build"), jni_sig!("()Landroid/app/Notification;"), &[])?.l()?;
        let tag = env.new_string(CHANNEL)?;
        env.call_method(&manager, jni_str!("notify"), jni_sig!("(Ljava/lang/String;ILandroid/app/Notification;)V"), &[JValue::Object(&tag), JValue::Int(id), JValue::Object(&notification)])?;
        Ok(true)
    }).map_err(|error| error.to_string())
}

fn action_intent<'a>(
    env: &mut Env<'a>,
    app: &JObject<'a>,
    action: Action<'_>,
) -> jni::errors::Result<Option<JObject<'a>>> {
    if let Action::Install(path) = action {
        let class = dialog_class(env, app)?;
        let file = env.new_string(path.to_string_lossy())?;
        let intent = env
            .call_static_method(
                &class,
                jni_str!("installIntent"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;)Landroid/content/Intent;"),
                &[JValue::Object(app), JValue::Object(&file)],
            )?
            .l()?;
        return Ok(Some(intent));
    }
    if matches!(action, Action::None) {
        return Ok(None);
    }
    let name = env.new_string("android.intent.action.VIEW")?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&name)],
    )?;

    let url = env.new_string(RELEASE_PAGE)?;
    let uri = env
        .call_static_method(
            jni_str!("android/net/Uri"),
            jni_str!("parse"),
            jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
            &[JValue::Object(&url)],
        )?
        .l()?;
    env.call_method(
        &intent,
        jni_str!("setData"),
        jni_sig!("(Landroid/net/Uri;)Landroid/content/Intent;"),
        &[JValue::Object(&uri)],
    )?;
    // FLAG_ACTIVITY_NEW_TASK | FLAG_GRANT_READ_URI_PERMISSION.
    env.call_method(
        &intent,
        jni_str!("addFlags"),
        jni_sig!("(I)Landroid/content/Intent;"),
        &[JValue::Int(0x10000001)],
    )?;
    Ok(Some(intent))
}
