use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, Size as ComponentSize, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

// `gpui_kit::*` re-exports GPUI's `test` macro. Keep the built-in Rust
// attribute unambiguous in this module's unit tests.
#[cfg(test)]
use std::prelude::v1::test;

use crate::table::{FileIconKind, icon_color_for_kind, icon_kind_for_path};
use crate::windows_capability_ui::{
    self as capability, StorageVolume, VolumeKind, format_size_label, paths_equal,
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct PropertyRow {
    label: &'static str,
    value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct DirectoryUsage {
    total_bytes: u64,
    file_count: u64,
    directory_count: u64,
    unreadable_count: u64,
}

#[derive(Clone, Debug)]
struct VolumeProperties {
    display_name: String,
    kind_label: &'static str,
    total_bytes: Option<u64>,
    free_bytes: Option<u64>,
    read_only: bool,
}

impl VolumeProperties {
    fn from_volume(volume: &StorageVolume) -> Self {
        let display_name = volume
            .volume_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .or_else(|| {
                volume
                    .device_name
                    .as_deref()
                    .filter(|name| !name.trim().is_empty())
            })
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| match volume.kind {
                VolumeKind::Usb => "USB 设备".to_string(),
                VolumeKind::Removable => "可移动磁盘".to_string(),
                VolumeKind::Fixed => "本地磁盘".to_string(),
                VolumeKind::Optical => "光盘".to_string(),
                VolumeKind::Network => "网络驱动器".to_string(),
                VolumeKind::Other => "磁盘".to_string(),
            });
        Self {
            display_name,
            kind_label: volume_kind_label(volume.kind),
            total_bytes: volume.total_bytes,
            free_bytes: volume.free_bytes,
            read_only: matches!(volume.kind, VolumeKind::Optical),
        }
    }

    fn used_bytes(&self) -> Option<u64> {
        self.total_bytes?.checked_sub(self.free_bytes?)
    }

    fn used_percent(&self) -> Option<f32> {
        let total = self.total_bytes?;
        if total == 0 {
            return None;
        }
        let used = self.used_bytes()?;
        Some((used as f64 / total as f64 * 100.0).clamp(0.0, 100.0) as f32)
    }
}

#[derive(Clone, Debug)]
struct PropertiesData {
    path: PathBuf,
    name: String,
    kind_label: &'static str,
    icon_kind: FileIconKind,
    exists: bool,
    is_directory: bool,
    directory_usage: Option<DirectoryUsage>,
    volume: Option<VolumeProperties>,
    rows: Vec<PropertyRow>,
}

struct PropertiesWindow {
    data: PropertiesData,
    notice: Option<SharedString>,
    error: Option<SharedString>,
    scanning: bool,
    scan_generation: u64,
    _scan_task: Task<()>,
}

#[derive(Clone)]
struct WindowRegistration {
    entity: WeakEntity<PropertiesWindow>,
    window: AnyWindowHandle,
}

thread_local! {
    static PROPERTIES_WINDOW: RefCell<Option<WindowRegistration>> = const { RefCell::new(None) };
}

pub(crate) fn open_properties_window(path: PathBuf, cx: &mut App) -> Result<(), String> {
    let existing = PROPERTIES_WINDOW.with(|registration| registration.borrow().clone());
    if let Some(existing) = existing
        && let Some(entity) = existing.entity.upgrade()
    {
        let weak = entity.downgrade();
        let target = path.clone();
        let updated = cx.update_window(existing.window, move |_, window, cx| {
            if let Some(entity) = weak.upgrade() {
                entity.update(cx, |this, cx| {
                    this.set_target(target, window, cx);
                });
                window.activate_window();
            }
        });
        if updated.is_ok() {
            return Ok(());
        }
    }

    let data = load_properties(&path);
    let title = properties_window_title(&data);
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            ..Default::default()
        }),
        window_background: WindowBackgroundAppearance::Blurred,
        window_bounds: Some(WindowBounds::centered(size(px(620.), px(660.)), cx)),
        window_min_size: Some(size(px(500.), px(520.))),
        ..Default::default()
    };
    let (window, entity) = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| PropertiesWindow::new(data, window, cx))
    })
    .map_err(|error| format!("无法打开属性窗口：{error}"))?;
    PROPERTIES_WINDOW.with(|registration| {
        *registration.borrow_mut() = Some(WindowRegistration {
            entity: entity.downgrade(),
            window,
        });
    });
    let _ = window.update(cx, |_, window, _| window.activate_window());
    Ok(())
}

impl PropertiesWindow {
    fn new(data: PropertiesData, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            data,
            notice: None,
            error: None,
            scanning: false,
            scan_generation: 0,
            _scan_task: Task::ready(()),
        };
        this.start_directory_scan(cx);
        window.set_window_title(&properties_window_title(&this.data));
        this
    }

    fn set_target(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.data = load_properties(&path);
        self.notice = None;
        self.error = None;
        self.scanning = false;
        window.set_window_title(&properties_window_title(&self.data));
        self.start_directory_scan(cx);
        cx.notify();
    }

    fn start_directory_scan(&mut self, cx: &mut Context<Self>) {
        self.scan_generation = self.scan_generation.wrapping_add(1);
        if !self.data.is_directory || self.data.volume.is_some() || !self.data.exists {
            self.scanning = false;
            self._scan_task = Task::ready(());
            return;
        }
        self.scanning = true;
        let path = self.data.path.clone();
        let generation = self.scan_generation;
        self._scan_task = cx.spawn(async move |this, cx| {
            let usage = cx
                .background_spawn(async move { scan_directory_usage(&path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.scan_generation != generation {
                    return;
                }
                this.data.directory_usage = Some(usage);
                this.scanning = false;
                cx.notify();
            });
        });
    }

    fn copy_path(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(
            self.data.path.display().to_string(),
        ));
        self.notice = Some("已复制路径".into());
        self.error = None;
        cx.notify();
    }

    fn render_header(&self, cx: &App) -> AnyElement {
        let foreground = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let icon_color = icon_color_for_kind(self.data.icon_kind, cx);
        let subtitle = if self.data.exists {
            self.data.kind_label
        } else {
            "项目已不存在"
        };
        h_flex()
            .w_full()
            .items_center()
            .gap_4()
            .child(
                h_flex()
                    .size(px(62.))
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .rounded(px(15.))
                    .bg(crate::gpui_theme::glass_surface(cx, false))
                    .border_1()
                    .border_color(crate::gpui_theme::glass_border(cx))
                    .child(
                        Icon::new(self.data.icon_kind)
                            .size(px(38.))
                            .text_color(icon_color),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(foreground)
                            .child(self.data.name.clone()),
                    )
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(muted)
                            .child(subtitle),
                    ),
            )
            .into_any_element()
    }

    fn render_usage_card(&self, cx: &App) -> Option<AnyElement> {
        let volume = self.data.volume.as_ref()?;
        let foreground = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let total = volume.total_bytes;
        let free = volume.free_bytes;
        let used = volume.used_bytes();
        let percent = volume.used_percent();
        let progress_color = if volume.read_only {
            cx.theme().muted_foreground
        } else {
            cx.theme().primary
        };

        Some(
            v_flex()
                .w_full()
                .gap_3()
                .rounded(px(12.))
                .bg(crate::gpui_theme::glass_surface(cx, true))
                .border_1()
                .border_color(crate::gpui_theme::glass_border(cx))
                .p(px(14.))
                .when_some(percent, |this, percent| {
                    this.child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(foreground)
                                    .child("已用空间"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(muted)
                                    .child(format!("{percent:.0}%")),
                            ),
                    )
                    .child(
                        Progress::new("properties-volume-usage")
                            .value(percent)
                            .color(progress_color)
                            .with_size(ComponentSize::Small)
                            .accessibility_label(format!("已用空间 {percent:.0}%")),
                    )
                })
                .child(
                    h_flex()
                        .w_full()
                        .gap_3()
                        .when_some(total, |this, total| {
                            this.child(stat_block("总容量", format_size_label(total), cx))
                        })
                        .when_some(used, |this, used| {
                            this.child(stat_block("已使用", format_size_label(used), cx))
                        })
                        .when_some(free, |this, free| {
                            this.child(stat_block("可用空间", format_size_label(free), cx))
                        })
                        .when(volume.read_only, |this| {
                            this.child(stat_block("介质", "只读".to_string(), cx))
                        }),
                )
                .into_any_element(),
        )
    }

    fn render_rows(&self, cx: &App) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let border = crate::gpui_theme::glass_border(cx);
        let mut rows = self.data.rows.clone();
        if let Some(usage) = &self.data.directory_usage {
            rows.push(PropertyRow {
                label: "包含",
                value: format!(
                    "{} 个文件 · {} 个文件夹{}",
                    usage.file_count,
                    usage.directory_count,
                    if usage.unreadable_count > 0 {
                        format!(" · {} 处无法读取", usage.unreadable_count)
                    } else {
                        String::new()
                    }
                ),
            });
            rows.push(PropertyRow {
                label: "目录大小",
                value: format_size_label(usage.total_bytes),
            });
        }

        v_flex()
            .w_full()
            .rounded(px(12.))
            .bg(crate::gpui_theme::glass_surface(cx, false))
            .border_1()
            .border_color(border)
            .overflow_hidden()
            .children(rows.into_iter().enumerate().map(|(index, row)| {
                h_flex()
                    .w_full()
                    .min_h(px(38.))
                    .items_start()
                    .gap_3()
                    .px(px(14.))
                    .py(px(8.))
                    .when(index > 0, |this| this.border_t_1().border_color(border))
                    .child(
                        div()
                            .w(px(90.))
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .text_color(muted)
                            .child(row.label),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .text_color(cx.theme().foreground)
                            .child(row.value),
                    )
                    .into_any_element()
            }))
            .into_any_element()
    }
}

impl Render for PropertiesWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let header = self.render_header(cx);
        let usage_card = self.render_usage_card(cx);
        let rows = self.render_rows(cx);
        let scan_status = self.scanning.then(|| {
            h_flex()
                .items_center()
                .gap_2()
                .child(Icon::new(IconName::Loader).size(px(13.)).text_color(muted))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(muted)
                        .child("正在统计目录内容…"),
                )
                .into_any_element()
        });

        v_flex()
            .id("kite-properties-root")
            .size_full()
            .bg(crate::gpui_theme::window_backdrop(cx))
            .text_color(cx.theme().foreground)
            .p(px(18.))
            .gap_4()
            .child(header)
            .when_some(usage_card, |this, card| this.child(card))
            .child(
                v_flex()
                    .id("kite-properties-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .gap_3()
                    .child(rows)
                    .when_some(scan_status, |this, status| this.child(status))
                    .when_some(self.notice.clone(), |this, notice| {
                        this.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(cx.theme().success)
                                .child(notice),
                        )
                    })
                    .when_some(self.error.clone(), |this, error| {
                        this.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(cx.theme().danger)
                                .child(error),
                        )
                    }),
            )
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("properties-copy-path")
                            .outline()
                            .label("复制路径")
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.copy_path(cx)),
                            ),
                    )
                    .child(
                        Button::new("properties-close")
                            .primary()
                            .label("关闭")
                            .on_click(|_, window, _| window.remove_window()),
                    ),
            )
    }
}

fn properties_window_title(data: &PropertiesData) -> String {
    format!("属性 — {}", data.name)
}

fn stat_block(label: &'static str, value: String, cx: &App) -> AnyElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(10.5))
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().foreground)
                .child(value),
        )
        .into_any_element()
}

fn volume_kind_label(kind: VolumeKind) -> &'static str {
    match kind {
        VolumeKind::Usb => "USB 设备",
        VolumeKind::Removable => "可移动磁盘",
        VolumeKind::Fixed => "本地磁盘",
        VolumeKind::Optical => "光盘",
        VolumeKind::Network => "网络驱动器",
        VolumeKind::Other => "磁盘",
    }
}

fn load_properties(path: &Path) -> PropertiesData {
    let symlink_metadata = std::fs::symlink_metadata(path).ok();
    let metadata = std::fs::metadata(path)
        .ok()
        .or_else(|| symlink_metadata.clone());
    let exists = metadata.is_some();
    let is_symlink = symlink_metadata
        .as_ref()
        .is_some_and(|metadata| metadata.file_type().is_symlink());
    let is_directory = metadata.as_ref().is_some_and(std::fs::Metadata::is_dir);
    let volume = capability::device_snapshot()
        .volumes
        .into_iter()
        .find(|volume| paths_equal(&volume.path, path))
        .map(|volume| VolumeProperties::from_volume(&volume));

    let fallback_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.display().to_string());
    let name = volume
        .as_ref()
        .map(|volume| volume.display_name.clone())
        .unwrap_or_else(|| fallback_name.clone());
    let kind_label = if let Some(volume) = volume.as_ref() {
        volume.kind_label
    } else if is_directory {
        "文件夹"
    } else if is_symlink {
        "替身"
    } else if let Some(extension) = path
        .extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| !extension.is_empty())
    {
        if extension.eq_ignore_ascii_case("app") {
            "应用程序"
        } else {
            "文件"
        }
    } else {
        "文件"
    };
    let icon_kind = if volume.is_some() {
        FileIconKind::DiskImage
    } else {
        icon_kind_for_path(path, is_directory)
    };

    let mut rows = vec![
        PropertyRow {
            label: "名称",
            value: name.clone(),
        },
        PropertyRow {
            label: "位置",
            value: path
                .parent()
                .map(|parent| parent.display().to_string())
                .filter(|parent| !parent.is_empty())
                .unwrap_or_else(|| path.display().to_string()),
        },
        PropertyRow {
            label: "种类",
            value: volume
                .as_ref()
                .map(|volume| volume.kind_label.to_string())
                .unwrap_or_else(|| {
                    if is_symlink {
                        "符号链接".to_string()
                    } else if is_directory {
                        "文件夹".to_string()
                    } else {
                        path.extension()
                            .and_then(|extension| extension.to_str())
                            .filter(|extension| !extension.is_empty())
                            .map(|extension| format!("{} 文件", extension.to_ascii_uppercase()))
                            .unwrap_or_else(|| "文件".to_string())
                    }
                }),
        },
        PropertyRow {
            label: "路径",
            value: path.display().to_string(),
        },
    ];

    if let Some(volume) = volume.as_ref() {
        rows.extend([
            PropertyRow {
                label: "总容量",
                value: volume
                    .total_bytes
                    .map(format_size_label)
                    .unwrap_or_else(|| "未知".to_string()),
            },
            PropertyRow {
                label: "可用空间",
                value: volume
                    .free_bytes
                    .map(format_size_label)
                    .unwrap_or_else(|| "未知".to_string()),
            },
        ]);
    } else if let Some(metadata) = metadata.as_ref() {
        if !is_directory {
            rows.push(PropertyRow {
                label: "大小",
                value: format_size_label(metadata.len()),
            });
        }
        rows.push(PropertyRow {
            label: "只读",
            value: if metadata.permissions().readonly() {
                "是".to_string()
            } else {
                "否".to_string()
            },
        });
    }

    if let Some(metadata) = metadata.as_ref() {
        if let Ok(modified) = metadata.modified() {
            rows.push(PropertyRow {
                label: "修改时间",
                value: format_system_time(modified),
            });
        }
        if let Ok(created) = metadata.created() {
            rows.push(PropertyRow {
                label: "创建时间",
                value: format_system_time(created),
            });
        }
        if let Ok(accessed) = metadata.accessed() {
            rows.push(PropertyRow {
                label: "访问时间",
                value: format_system_time(accessed),
            });
        }
    }

    PropertiesData {
        path: path.to_path_buf(),
        name,
        kind_label,
        icon_kind,
        exists,
        is_directory,
        directory_usage: None,
        volume,
        rows,
    }
}

fn format_system_time(time: SystemTime) -> String {
    let datetime: chrono::DateTime<chrono::Local> = time.into();
    datetime.format("%Y-%m-%d %H:%M").to_string()
}

fn scan_directory_usage(root: &Path) -> DirectoryUsage {
    let mut usage = DirectoryUsage::default();
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => {
                usage.unreadable_count = usage.unreadable_count.saturating_add(1);
                continue;
            }
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                usage.unreadable_count = usage.unreadable_count.saturating_add(1);
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                usage.directory_count = usage.directory_count.saturating_add(1);
                stack.push(entry.path());
                continue;
            }
            if file_type.is_file() {
                match entry.metadata() {
                    Ok(metadata) => {
                        usage.file_count = usage.file_count.saturating_add(1);
                        usage.total_bytes = usage.total_bytes.saturating_add(metadata.len());
                    }
                    Err(_) => {
                        usage.unreadable_count = usage.unreadable_count.saturating_add(1);
                    }
                }
            }
        }
    }
    usage
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture_directory(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        let directory = std::env::temp_dir().join(format!(
            "kite-properties-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).expect("create fixture directory");
        directory
    }

    #[test]
    fn directory_scan_aggregates_nested_files() {
        let root = fixture_directory("scan");
        std::fs::create_dir_all(root.join("nested")).expect("create nested directory");
        std::fs::write(root.join("a.bin"), b"12345").expect("write root file");
        std::fs::write(root.join("nested").join("b.bin"), b"1234567").expect("write nested file");

        let usage = scan_directory_usage(&root);
        assert_eq!(usage.file_count, 2);
        assert_eq!(usage.directory_count, 1);
        assert_eq!(usage.total_bytes, 12);
        assert_eq!(usage.unreadable_count, 0);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn file_properties_report_name_size_and_path() {
        let root = fixture_directory("file");
        let path = root.join("hello.md");
        std::fs::write(&path, b"# Hello").expect("write fixture file");

        let data = load_properties(&path);
        assert!(data.exists);
        assert!(!data.is_directory);
        assert_eq!(data.name, "hello.md");
        assert!(
            data.rows
                .iter()
                .any(|row| row.label == "大小" && row.value == "7 B")
        );

        let _ = std::fs::remove_dir_all(root);
    }
}
