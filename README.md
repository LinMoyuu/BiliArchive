# BiliArchive

哔哩哔哩稿件评论、私信和互动通知的本地采集与归档工具。

## 功能

- **稿件评论**：采集他人在你稿件下发表的评论。支持视频、动态、转发动态、专栏和音频，可按类型选页或勾选稿件。
- **消息归档**：采集回复、@、赞通知、私信和粉丝团消息。「我的评论」从已归档的回复和点赞通知中整理。
- **自动保存**：评论按稿件保存，消息按分类和会话保存。支持暂停和断点续采。
- **本地预览**：在网页中搜索、排序和按主题分组，查看私信会话和图片。

## 下载与使用

1. 打开 [Windows build](https://github.com/LinMoyuu/BiliArchive/actions/workflows/windows-build.yml)，进入一条成功的运行记录。在 **Artifacts** 下载 `biliarchive-windows-x64`，解压后运行 `biliarchive.exe`。
2. 点击桌面端右上角「账号登录」，用哔哩哔哩手机客户端扫码。通过左上角产品名称切换工作区，选择范围后开始采集。
3. 点击左下角的网页服务状态打开预览，默认地址为 `http://127.0.0.1:8686`。

## 数据与备份

Windows 默认将归档保存到 `%APPDATA%\BiliArchive\exports\archive-v1`，可在设置中更改导出目录。登录后会读取同一账号的本地归档，网页账号菜单显示最近一次成功保存采集数据的时间。

通过桌面账号菜单导出离线资料包（ZIP）可备份归档、已保存的资源、断点和 NG 项。资料包不含登录凭据，导入后可离线浏览。采集范围和完整度取决于哔哩哔哩接口返回的数据。

归档目录、资源策略和字段说明见 [归档格式](docs/archive-v1.md) 与 [JSON Schema](schemas/archive-v1.schema.json)。

## 从源码构建

Windows 下需要 Rust MSVC 工具链、Visual Studio C++ 生成工具和 Windows SDK。在项目根目录执行：

```powershell
cargo build --release --locked
```

生成文件位于 `target/release/biliarchive.exe`。

许可证见 [GPL-3.0](LICENSE)。
