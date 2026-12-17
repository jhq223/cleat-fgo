# cleat-fgo

An Android translation module for FGO JP, built with [cleat](https://github.com/jhq223/cleat).

[中文](README_zh.md) · [Download APK](https://github.com/jhq223/cleat-fgo-build/releases/latest) · [Changes](CHANGELOG.md)

## Install

Download and install `fgo-mod.apk`, then start the game. The module enables 60 FPS and downloads translations automatically. Restart after the first download to apply story, interface and font updates.

[Chaldea](https://github.com/chaldea-center/chaldea-data) mappings provide translations for servants, skills, Noble Phantasms, equipment, items, quests and events. Story packs align CN dialogue, choices and speakers with JP scripts.

## Updates

The module checks [APK releases](https://github.com/jhq223/cleat-fgo-build/releases/latest) independently on each cold start. While running, it checks for APKs, mappings and [story resources](https://github.com/jhq223/cleat-fgo/releases/tag/resources) every 24 hours by default. Failed checks retry after about 15 minutes.

An Android dialog shows mapping counts, the current resource and APK download progress. Choose 后台继续 to continue in the background. Enable notifications to follow progress there. Restart the game after translation updates.

Once the APK passes verification, choose 立即更新 to update or 退出游戏 to exit. If Android asks for permission to install from this source, return to the game and tap 立即更新 again after granting it. Android asks for confirmation before installation. With automatic downloads disabled, the button opens the release page.

Downloads resume after interruptions. A pending APK is reused until installed, then removed on the next launch. Successful resource updates keep the active pack and reuse unchanged files.

## Import into Chaldea

After a successful login, the response is saved to:

```text
/storage/emulated/0/Android/data/com.aniplex.fategrandorder/files/Mod/exports/chaldea-login.json
```

Copy the file with a Shizuku-enabled file manager, then select it in Chaldea to import servant and material data. See the [Chaldea import guide](https://docs.chaldea.center/guide/import_https/). Each successful login updates the file.

## Configuration

Configuration is created on first launch at `Android/data/com.aniplex.fategrandorder/files/Mod/config.json`. Restart the game after editing it.

| Setting | Default | Purpose |
|---|---|---|
| `auto_update` | `true` | Update translation mappings and resource packs |
| `update_interval_hours` | `24` | Periodic check interval from 1 to 168 hours. Cold starts also check the APK |
| `resource_manifest_url` | `manifest.json` in this repository's resources Release | Story resource URL; set to `null` to disable |
| `github_mirror` | `https://gh-proxy.com` | GitHub download mirror; set to `null` for direct access |
| `record_missing` | `true` | Record untranslated text in `missing-text.jsonl` |
| `export_login_response` | `true` | Save the Chaldea import file |
| `check_apk_updates` | `true` | Check for APK updates |
| `download_apk_updates` | `true` | Download new APKs automatically |

## Add translations

Place custom translations in `Mod/overrides/`. For example, create `ui.json`:

```json
{
  "ゲーム開始": "开始游戏",
  "閉じる": "关闭"
}
```

Each key is the original text and each value is its translation. Preserve format arguments such as `{0}` and `%s`.

| File | Contents |
|---|---|
| `ui.json` | Original-to-translated text mapping |
| `*.script` | Story bundle |
| `LocalizationJpn.txt` | Interface localization |
| `Font` | Unity AssetBundle containing `FGO-Main-Font-Mod` |
| Chaldea mapping JSON | Translations for the corresponding category |

Files load in this priority order: `overrides/` → the `Mod/` directory → online resources. Remove a local file to use its online version.

See [cleat-fgo-helper](https://github.com/jhq223/cleat-fgo-helper) to build and publish story packs.

## Build

Place cleat next to this repository and follow its [build guide](https://github.com/jhq223/cleat/blob/main/docs/en/BUILD.md) to set up Rust and Android NDK. Run:

```sh
cargo ndk -t arm64-v8a build --release --locked
```

The library is written to `target/aarch64-linux-android/release/libcleat_fgo.so`. The complete `lib.zip` also requires `updates.dex`, built by the [module workflow](.github/workflows/release.yml). [cleat-fgo-build](https://github.com/jhq223/cleat-fgo-build) includes the dialog and install request permission before signing. Replacing only the shared library in an older APK will leave the dialog unavailable.
