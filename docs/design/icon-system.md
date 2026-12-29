# Kite 图标系统

图标名称为 Twin Flow。
图标使用透明画布。
风筝由一块不对称三角翼和两条尾流组成。

## 视觉规则

- 左侧翼面使用氧化橙玻璃。
- 右侧翼面使用藏青玻璃。
- 中央折缝从风筝鼻尖延伸到尾轴。
- 两条尾流分别使用橙色和藏青色。
- 六角尾轴使用藏青色。
- 图标没有方形底板。
- 图标没有旧方案的十字龙骨。
- 图标没有中心齿轮。

## Rust 关联

氧化橙表达 Rust 的名称和材料属性。
藏青色表达稳定结构和安全边界。
六角尾轴表达工程连接。
两条尾流表达并行数据流。
图标不是 Rust 官方标志。

## 资产管线

- `assets/icon/kite-icon.svg`：矢量母版。
- `assets/kite-icon-master.png`：1024 像素透明 PNG。
- `assets/kite.ico`：Windows 图标。
- `assets/kite.icns`：macOS 图标。
- `assets/kite-icon-preview.png`：浅色、深色和尺寸预览。

## 生成要求

1. 安装 Python 和 Pillow。
2. 安装 Chrome、Edge 或 Chromium。
3. 运行 `py .\assets\icon\build_icons.py`。
4. 检查 `assets/kite-icon-preview.png`。

脚本用浏览器把 SVG 渲染成透明 PNG。
脚本用 Pillow 生成 ICO、ICNS 和预览板。

## 资源管理器文件图标

Windows GPUI 的列表、分栏、收藏、搜索结果、暂存栏、文档目录树、预览占位和属性窗口共用 `FileIcon`。macOS 原生界面继续通过 `NSWorkspace` 获取图标。

- 程序、快捷方式、ICO 和自定义文件夹按实际路径获取图标。普通文件使用扩展名查询 Windows 关联应用，避免逐条读取文件。UNC、映射网络盘和虚拟设备不做逐项图标提取。
- 原生图标保留颜色和快捷方式箭头。系统返回通用纸张或普通文件夹、读取失败、请求尚未完成时使用 `assets/file-icons` 中的矢量图标。选中时只有分类图标跟随前景色变化。
- 文件图标使用 24 × 24 画布，按 16、22、36 像素检查轮廓。通过透明度区分主体、折角和内部符号，保留右下角的 Git/SVN 状态标记空间。
- Windows Shell 调用运行在独立 COM 线程上，按显示缩放选择 16、32、48 像素。最多允许 96 个不同的请求同时等待，缓存最多保留 1,536 项。相同请求共享结果，每批只通知受影响的视图。
