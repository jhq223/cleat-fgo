package org.cleat.fgo;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.util.Log;
import android.widget.Toast;

import java.io.File;
import java.lang.ref.WeakReference;

/** UI only. The APK and translation workers never wait for the Android UI thread. */
public final class UpdateDialog {
    private static final String TAG = "cleat-fgo";
    private static final String RELEASE = "https://github.com/jhq223/cleat-fgo-build/releases/latest";
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static final Runnable RENDER = UpdateDialog::render;
    private static WeakReference<AlertDialog> current = new WeakReference<>(null);
    private static String translations = "";
    private static String apk = "";
    private static String version;
    private static String file;
    private static boolean background;
    private static boolean showingPrompt;

    private UpdateDialog() {}

    public static void progress(boolean isApk, String message) {
        MAIN.post(() -> {
            if (isApk) {
                apk = message;
            } else {
                translations = message;
            }
            render();
        });
    }

    public static void show(String label, String path) {
        MAIN.post(() -> {
            apk = "";
            version = label;
            file = path;
            dismiss();
            render();
        });
    }

    private static void dismiss() {
        AlertDialog dialog = current.get();
        current.clear();
        if (dialog != null && dialog.isShowing()) {
            dialog.dismiss();
        }
    }

    private static void render() {
        MAIN.removeCallbacks(RENDER);
        boolean prompt = version != null;
        String progress = (apk + "\n" + translations).trim();
        if (!prompt && (progress.isEmpty() || background)) {
            if (progress.isEmpty()) {
                background = false;
            }
            dismiss();
            return;
        }
        try {
            Activity activity = (Activity) Class.forName("com.unity3d.player.UnityPlayer")
                    .getField("currentActivity").get(null);
            AlertDialog dialog = current.get();
            if (dialog != null && dialog.isShowing() && dialog.getOwnerActivity() == activity
                    && showingPrompt == prompt) {
                dialog.setMessage(message(progress));
                return;
            }
            // Startup, rotating the screen, or returning from the installer can
            // temporarily leave Unity without an Activity that owns a window.
            if (activity == null || activity.isFinishing() || activity.isDestroyed()
                    || !activity.hasWindowFocus()) {
                MAIN.postDelayed(RENDER, 750);
                return;
            }
            dismiss();
            // FGO uses Holo.Light on Android 12+. Use the device theme for our dialogs.
            int nightMode = activity.getResources().getConfiguration().uiMode
                    & Configuration.UI_MODE_NIGHT_MASK;
            int dialogTheme = nightMode == Configuration.UI_MODE_NIGHT_YES
                    ? android.R.style.Theme_DeviceDefault_Dialog_Alert
                    : android.R.style.Theme_DeviceDefault_Light_Dialog_Alert;
            AlertDialog.Builder builder = new AlertDialog.Builder(activity, dialogTheme)
                    .setTitle(prompt ? "FGO 有新版本" : "FGO 更新进度")
                    .setMessage(message(progress))
                    .setNegativeButton("退出游戏", (d, button) -> activity.finishAndRemoveTask());
            if (prompt) {
                builder.setCancelable(false).setPositiveButton("立即更新", null);
            } else {
                builder.setPositiveButton("后台继续", (d, button) -> background = true)
                        .setOnCancelListener(d -> background = true);
            }
            AlertDialog next = builder.create();
            next.setOwnerActivity(activity);
            next.show();
            if (prompt) {
                // Keep the button available when the user comes back from
                // the unknown-source settings or cancels the system installer.
                next.getButton(AlertDialog.BUTTON_POSITIVE)
                        .setOnClickListener(view -> update(activity));
            }
            current = new WeakReference<>(next);
            showingPrompt = prompt;
        } catch (ReflectiveOperationException | RuntimeException error) {
            Log.w(TAG, "Cannot show update dialog", error);
        }
    }

    private static String message(String progress) {
        if (version == null) {
            return progress;
        }
        String action = file == null ? "将打开发布页下载 APK。" : "安装包已校验，请在系统安装界面确认更新。";
        return version + "\n" + action + (progress.isEmpty() ? "" : "\n\n" + progress);
    }

    private static void update(Activity activity) {
        try {
            if (file == null) {
                activity.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(RELEASE)));
            } else if (Build.VERSION.SDK_INT >= 26
                    && !activity.getPackageManager().canRequestPackageInstalls()) {
                Toast.makeText(activity, "允许此来源安装应用后，返回并再次点“立即更新”",
                        Toast.LENGTH_LONG).show();
                activity.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                        Uri.parse("package:" + activity.getPackageName())));
            } else {
                activity.startActivity(installIntent(activity, file));
            }
        } catch (ReflectiveOperationException | RuntimeException error) {
            Log.w(TAG, "Cannot start installer", error);
            Toast.makeText(activity, "无法打开安装器，请从发布页手动更新", Toast.LENGTH_LONG).show();
            file = null;
            render();
        }
    }

    // Use the game's existing FileProvider. Grant read access to this APK only.
    public static Intent installIntent(Context app, String path) throws ReflectiveOperationException {
        Uri uri = (Uri) Class.forName("androidx.core.content.FileProvider")
                .getMethod("getUriForFile", Context.class, String.class, File.class)
                .invoke(null, app, app.getPackageName() + ".unitywebview.fileprovider", new File(path));
        return new Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, "application/vnd.android.package-archive")
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
    }
}
