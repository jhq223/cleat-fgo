//! APK download notifications backed by Android's notification and download APIs.
use super::context;
use cleat::android::{
    jni::{self, Env, JValue, jni_sig, jni_str, objects::JObject},
    with_java,
};
use std::time::{Duration, Instant};

const CHANNEL: &str = "cleat_fgo_updates";
const NOTIFICATION_ID: i32 = 0x434c4541;
const RELEASE_PAGE: &str = "https://github.com/jhq223/cleat-fgo-build/releases/latest";

enum Action {
    None,
    Release,
}

#[derive(Default)]
pub struct DownloadProgress {
    last_update: Option<Instant>,
    reported_error: bool,
}

impl DownloadProgress {
    pub fn update(&mut self, downloaded: u64, total: u64) {
        if downloaded != 0
            && downloaded != total
            && self
                .last_update
                .is_some_and(|last| last.elapsed() < Duration::from_millis(500))
        {
            return;
        }
        self.last_update = Some(Instant::now());
        let percent = if total == 0 {
            0
        } else {
            downloaded
                .saturating_mul(100)
                .checked_div(total)
                .unwrap_or(0)
                .min(100) as i32
        };
        let text = format!(
            "{percent}% · {:.1} / {:.1} MB",
            downloaded as f64 / 1_048_576.0,
            total as f64 / 1_048_576.0
        );
        let result = post(
            "FGO 更新下载中",
            &text,
            Some((percent, false)),
            true,
            Action::None,
        );
        self.report(result);
    }

    pub fn verifying(&mut self) {
        let result = post(
            "正在校验 FGO 安装包",
            "下载完成",
            Some((0, true)),
            true,
            Action::None,
        );
        self.report(result);
    }

    pub fn completed(&mut self) {
        let result = with_java(|env| {
            let app = context(env)?;
            let manager = service(env, &app, "notification")?;
            let tag = env.new_string(CHANNEL)?;
            env.call_method(
                &manager,
                jni_str!("cancel"),
                jni_sig!("(Ljava/lang/String;I)V"),
                &[JValue::Object(&tag), JValue::Int(NOTIFICATION_ID)],
            )?;
            Ok(true)
        })
        .map_err(|error| error.to_string());
        self.report(result);
    }

    pub fn failed(&mut self) {
        let result = post(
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

pub fn notify_update(version: &str) -> Result<bool, String> {
    post(
        "FGO 有可用更新",
        &format!("{version} · 点击下载"),
        None,
        false,
        Action::Release,
    )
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
    title: &str,
    text: &str,
    progress: Option<(i32, bool)>,
    ongoing: bool,
    action: Action,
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
        if let Some(intent) = action_intent(env, action)? {
            let pending = env.call_static_method(
                jni_str!("android/app/PendingIntent"), jni_str!("getActivity"),
                jni_sig!("(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;"),
                &[JValue::Object(&app), JValue::Int(NOTIFICATION_ID), JValue::Object(&intent), JValue::Int(0x0c000000)],
            )?.l()?;
            env.call_method(&builder, jni_str!("setContentIntent"), jni_sig!("(Landroid/app/PendingIntent;)Landroid/app/Notification$Builder;"), &[JValue::Object(&pending)])?;
        }
        let notification = env.call_method(&builder, jni_str!("build"), jni_sig!("()Landroid/app/Notification;"), &[])?.l()?;
        let tag = env.new_string(CHANNEL)?;
        env.call_method(&manager, jni_str!("notify"), jni_sig!("(Ljava/lang/String;ILandroid/app/Notification;)V"), &[JValue::Object(&tag), JValue::Int(NOTIFICATION_ID), JValue::Object(&notification)])?;
        Ok(true)
    }).map_err(|error| error.to_string())
}

fn action_intent<'a>(
    env: &mut Env<'a>,
    action: Action,
) -> jni::errors::Result<Option<JObject<'a>>> {
    if matches!(action, Action::None) {
        return Ok(None);
    }
    let name = env.new_string("android.intent.action.VIEW")?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&name)],
    )?;
    match action {
        Action::Release => {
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
        }
        Action::None => unreachable!(),
    }
    // FLAG_ACTIVITY_NEW_TASK | FLAG_GRANT_READ_URI_PERMISSION.
    env.call_method(
        &intent,
        jni_str!("addFlags"),
        jni_sig!("(I)Landroid/content/Intent;"),
        &[JValue::Int(0x10000001)],
    )?;
    Ok(Some(intent))
}
