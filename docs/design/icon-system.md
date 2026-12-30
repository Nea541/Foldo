# Foldo 图标系统

## Foldo 应用图标「翻页」

![Foldo 在 Windows 和 macOS 上的尺寸预览](../../assets/kite-icon-preview.png)

图标以蓝色文件夹为轮廓。左上角的标签和两张错开的纸页交代层次，右下角翻起的封面露出深蓝内页。文件夹外缘透明。

- Windows 图标在 1024 像素画布中占宽 928 像素。小尺寸优先保留左上角的标签轮廓和右下角的明暗对比。
- macOS 图标在同一画布内占宽约 824 像素，为 Dock 留出外边距。两个平台使用同一份图形母版。
- 应用显示名为 Foldo，既有资源路径、安装目录和应用标识沿用 Kite。文件类型图标独立于应用图标。

## 生成与检查

编辑 [SVG 母版](../../assets/icon/kite-icon.svg)，安装 Python、Pillow 和 Chrome、Edge 或 Chromium。在仓库根目录执行以下命令。也可用 `KITE_ICON_BROWSER` 指定浏览器可执行文件。

```sh
python3 assets/icon/build_icons.py
```

| 资源 | 用途 |
| --- | --- |
| `assets/kite-icon-master.png` | 1024 像素透明母图、README 和便携包 |
| `assets/kite.ico` | Windows 可执行文件、快捷方式、截图托盘、GPUI 关于页、安装与卸载向导 |
| `assets/kite.icns` | macOS 应用包中的 `AppIcon.icns`，供 Finder、Dock 和系统应用图标入口使用 |
| `assets/kite-icon-preview.png` | 平台留白、明暗背景和小尺寸预览 |

检查 16、24 和 32 像素预览中的标签与卷角，确认透明边缘在浅色和深色背景下都清晰。Windows 程序通过 `build.rs` 嵌入资源组 1，GPUI 窗口和托盘均使用这个资源组。

## 资源管理器文件图标

Windows GPUI 的列表、分栏、收藏、搜索结果、暂存栏、文档目录树、预览占位和属性窗口共用 `FileIcon`。macOS 原生界面继续通过 `NSWorkspace` 获取图标。

- 程序、快捷方式、ICO 和自定义文件夹按实际路径获取图标。普通文件使用扩展名查询 Windows 关联应用，避免逐条读取文件。UNC、映射网络盘和虚拟设备不做逐项图标提取。
- 原生图标保留颜色和快捷方式箭头。系统返回通用纸张或普通文件夹、读取失败、请求尚未完成时使用 `assets/file-icons` 中的矢量图标。选中时保留文件图标的颜色。
- 分类图标使用 64 × 64 画布。普通文件使用浅色折角纸张，文档、表格、演示稿和 PDF 使用左侧色标。分栏沿用 SwiftUI 的 20 像素图标、22 像素占位和 9 像素间距，右下角留给 Git/SVN 标记。
- GPUI 按 32、64、128 像素缓存全彩分类图标。每种类型和尺寸只渲染一次，原生图标可用时直接显示原图标。
- Windows Shell 调用运行在独立 COM 线程上，按显示缩放选择 16、32、48 像素。最多允许 96 个不同的请求同时等待，缓存最多保留 1,536 项。相同请求共享结果，每批只通知受影响的视图。
