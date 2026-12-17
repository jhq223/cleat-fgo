# cleat-fgo

FGO 日服 Android 汉化模块，基于 [cleat](https://github.com/jhq223/cleat)。

[English](README.md) · [下载 APK](https://github.com/jhq223/cleat-fgo-build/releases/latest) · [修改历史](CHANGELOG.md)

## 安装

下载并安装 `fgo-mod.apk`，启动游戏。模块默认启用 60 FPS，并自动下载翻译数据。首次下载完成后重启游戏，应用剧情、界面文本和字体更新。

汉化使用 [Chaldea](https://github.com/chaldea-center/chaldea-data) 的从者、技能、宝具、礼装、物品、任务和活动等映射。剧情使用国服文本，按日服脚本对齐对白、选项和姓名。

## 更新

每次冷启动都会独立检查 [APK 更新](https://github.com/jhq223/cleat-fgo-build/releases/latest)。运行期间默认每 24 小时检查 APK、翻译映射和[剧情资源](https://github.com/jhq223/cleat-fgo/releases/tag/resources)。检查失败后约 15 分钟重试。

启动时的 Android 弹窗显示翻译映射进度、当前资源和 APK 下载大小。点「后台继续」可收起弹窗，允许游戏发送通知后还能从通知栏查看进度。翻译更新完成后重启游戏。

APK 校验通过后，选择「立即更新」或「退出游戏」。如果系统要求允许此来源安装应用，确认后返回游戏再点「立即更新」。安装由 Android 提示确认。关闭自动下载时，「立即更新」会打开发布页。

待安装的 APK 可以复用，下载中断后可续传。安装成功后下次启动会清理旧包。资源更新成功后只保留当前资源包，未变化的文件会复用。

## 导入 Chaldea

登录成功后，响应文件保存到：

```text
/storage/emulated/0/Android/data/com.aniplex.fategrandorder/files/Mod/exports/chaldea-login.json
```

用支持 Shizuku 的文件管理器复制该文件，再在 Chaldea 中选择导入从者和素材数据。详见 [Chaldea 导入指南](https://docs.chaldea.center/zh/guide/import_https/)。每次成功登录会更新这个文件。

## 配置

配置位于 `Android/data/com.aniplex.fategrandorder/files/Mod/config.json`，首次启动时生成。修改后重启游戏。

| 配置项 | 默认值 | 用途 |
|---|---|---|
| `auto_update` | `true` | 自动更新翻译映射和资源包 |
| `update_interval_hours` | `24` | 定期检查间隔，范围 1～168 小时。每次冷启动另查 APK |
| `resource_manifest_url` | 本仓库 resources Release 的 `manifest.json` | 剧情资源地址；设为 `null` 可关闭 |
| `github_mirror` | `https://gh-proxy.com` | GitHub 下载镜像；设为 `null` 可直连 |
| `record_missing` | `true` | 将待翻译文本记录到 `missing-text.jsonl` |
| `export_login_response` | `true` | 保存 Chaldea 导入文件 |
| `check_apk_updates` | `true` | 检查 APK 更新 |
| `download_apk_updates` | `true` | 自动下载新 APK |

## 补充翻译

将自定义翻译放在 `Mod/overrides/`。例如创建 `ui.json`：

```json
{
  "ゲーム開始": "开始游戏",
  "閉じる": "关闭"
}
```

键为游戏原文，值为译文。保留原文中的 `{0}`、`%s` 等格式参数。

| 文件 | 内容 |
|---|---|
| `ui.json` | 原文到译文的 JSON 映射 |
| `*.script` | 剧情包 |
| `LocalizationJpn.txt` | 界面本地化文本 |
| `Font` | 包含 `FGO-Main-Font-Mod` 的 Unity AssetBundle |
| Chaldea 映射 JSON | 对应类别的翻译数据 |

加载优先级为 `overrides/` → `Mod/` 根目录 → 在线资源。移走本地同名文件即可使用在线版本。

剧情包的制作和发布见 [cleat-fgo-helper](https://github.com/jhq223/cleat-fgo-helper)。

## 构建

将 cleat 与此仓库放在同一目录下，按 [cleat 构建文档](https://github.com/jhq223/cleat/blob/main/docs/zh/BUILD.md)准备 Rust 和 Android NDK，在本仓库执行：

```sh
cargo ndk -t arm64-v8a build --release --locked
```

输出为 `target/aarch64-linux-android/release/libcleat_fgo.so`。完整的 `lib.zip` 还需要 `updates.dex`，编译步骤见[模块工作流](.github/workflows/release.yml)。[cleat-fgo-build](https://github.com/jhq223/cleat-fgo-build) 会在签名前加入弹窗组件和请求安装权限。仅替换旧 APK 中的动态库无法启用原生弹窗。
