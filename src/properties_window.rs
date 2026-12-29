use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Size as ComponentSize, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

// `gpui_kit::*` re-exports GPUI's `test` macro. Keep the built-in Rust
// attribute unambiguous in this module's unit tests.
#[cfg(test)]
use std::prelude::v1::test;

use crate::directory_properties::{
    self as directory, ResourceCategory, ResourceNode, TreemapLayoutMode, TreemapNavigation,
    TreemapRect,
};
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
    root: Option<ResourceNode>,
    notice: Option<SharedString>,
    error: Option<SharedString>,
    scan_summary: Option<SharedString>,
    scan_error: Option<SharedString>,
    scan_truncated: bool,
    layout_mode: TreemapLayoutMode,
    navigation: TreemapNavigation,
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
    let preferred_size = properties_preferred_size(&data);
    let minimum_size = properties_minimum_size(&data);
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            ..Default::default()
        }),
        window_background: WindowBackgroundAppearance::Blurred,
        window_bounds: Some(WindowBounds::centered(preferred_size, cx)),
        window_min_size: Some(minimum_size),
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
        let root_id = data.path.display().to_string();
        let mut this = Self {
            data,
            root: None,
            notice: None,
            error: None,
            scan_summary: None,
            scan_error: None,
            scan_truncated: false,
            layout_mode: TreemapLayoutMode::Squarified,
            navigation: TreemapNavigation::new(root_id),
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
        self.root = None;
        self.notice = None;
        self.error = None;
        self.scan_summary = None;
        self.scan_error = None;
        self.scan_truncated = false;
        self.scanning = false;
        self.navigation = TreemapNavigation::new(self.data.path.display().to_string());
        window.resize(properties_preferred_size(&self.data));
        window.set_window_title(&properties_window_title(&self.data));
        self.start_directory_scan(cx);
        cx.notify();
    }

    fn start_directory_scan(&mut self, cx: &mut Context<Self>) {
        self.scan_generation = self.scan_generation.wrapping_add(1);
        if !self.data.is_directory || !self.data.exists {
            self.scanning = false;
            self.root = None;
            self.scan_summary = None;
            self.scan_error = None;
            self.scan_truncated = false;
            self._scan_task = Task::ready(());
            return;
        }
        self.scanning = true;
        self.root = None;
        self.scan_summary = None;
        self.scan_error = None;
        self.scan_truncated = false;
        self.data.directory_usage = None;
        let path = self.data.path.clone();
        let generation = self.scan_generation;
        self._scan_task = cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { directory::scan_directory_tree(&path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.scan_generation != generation {
                    return;
                }
                match result {
                    Ok(snapshot) => {
                        let root = snapshot.root;
                        let usage = DirectoryUsage {
                            total_bytes: root.byte_size,
                            file_count: root.file_count,
                            directory_count: root.directory_count(),
                            unreadable_count: snapshot.skipped_entry_count,
                        };
                        this.navigation = TreemapNavigation::new(root.id.clone());
                        this.data.directory_usage = Some(usage);
                        let mut summary = format!("已扫描 {} 项", snapshot.scanned_entry_count);
                        if snapshot.skipped_entry_count > 0 {
                            summary
                                .push_str(&format!(" · 跳过 {} 项", snapshot.skipped_entry_count));
                        }
                        if snapshot.truncated {
                            summary.push_str(" · 已达到扫描上限");
                        }
                        this.scan_summary = Some(summary.into());
                        this.scan_truncated = snapshot.truncated;
                        this.root = Some(root);
                        this.scan_error = None;
                    }
                    Err(error) => {
                        this.root = None;
                        this.scan_error = Some(error.into());
                    }
                }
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

    fn focused_node(&self) -> Option<&ResourceNode> {
        let root = self.root.as_ref()?;
        root.node(&self.navigation.focus_id).or(Some(root))
    }

    fn selected_node(&self) -> Option<&ResourceNode> {
        let root = self.root.as_ref()?;
        root.node(&self.navigation.selected_id)
            .or_else(|| self.focused_node())
    }

    fn select_treemap_node(&mut self, node_id: String, click_count: usize, cx: &mut Context<Self>) {
        let Some(root) = self.root.as_ref() else {
            return;
        };
        let Some(node) = root.node(&node_id).cloned() else {
            return;
        };
        if click_count >= 2 && node.has_children() {
            self.navigation.focus_node(&node);
        } else {
            self.navigation.select(node_id);
        }
        self.notice = None;
        cx.notify();
    }

    fn focus_selected_node(&mut self, cx: &mut Context<Self>) {
        let Some(node) = self.selected_node().cloned() else {
            return;
        };
        if self.navigation.focus_node(&node) {
            self.notice = Some("已聚焦放大".into());
        }
        cx.notify();
    }

    fn drill_up_treemap(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.as_ref() else {
            return;
        };
        if self.navigation.drill_up(root) {
            self.notice = None;
        }
        cx.notify();
    }

    fn reset_treemap(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.as_ref() else {
            return;
        };
        self.navigation.reset(root.id.clone());
        self.notice = None;
        cx.notify();
    }

    fn zoom_treemap_in(&mut self, cx: &mut Context<Self>) {
        let candidate = self
            .selected_node()
            .filter(|node| node.id != self.navigation.focus_id && node.has_children())
            .cloned()
            .or_else(|| {
                self.focused_node().and_then(|focus| {
                    focus
                        .children
                        .iter()
                        .find(|child| child.has_children())
                        .cloned()
                })
            });
        if let Some(node) = candidate {
            self.navigation.focus_node(&node);
        }
        cx.notify();
    }

    fn render_breadcrumb(&self, root: &ResourceNode, cx: &mut Context<Self>) -> AnyElement {
        let crumbs = root
            .path_to(&self.navigation.focus_id)
            .unwrap_or_else(|| vec![root.clone()]);
        h_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_0p5()
            .children(crumbs.into_iter().enumerate().map(|(index, node)| {
                let node_id = node.id.clone();
                h_flex()
                    .items_center()
                    .gap_0p5()
                    .when(index > 0, |this| {
                        this.child(
                            Icon::new(IconName::ChevronRight)
                                .size(px(10.))
                                .text_color(cx.theme().muted_foreground.opacity(0.7)),
                        )
                    })
                    .child(
                        Button::new(SharedString::from(format!(
                            "treemap-breadcrumb-{index}-{node_id}"
                        )))
                        .ghost()
                        .compact()
                        .label(node.name.clone())
                        .disabled(!node.has_children() && node.id != self.navigation.focus_id)
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                if let Some(node) = this
                                    .root
                                    .as_ref()
                                    .and_then(|root| root.node(&node_id))
                                    .cloned()
                                    && node.has_children()
                                {
                                    this.navigation.focus_node(&node);
                                    this.notice = None;
                                    cx.notify();
                                }
                            },
                        )),
                    )
                    .into_any_element()
            }))
            .into_any_element()
    }

    fn render_treemap_legend(&self, cx: &App) -> AnyElement {
        h_flex()
            .w_full()
            .flex_wrap()
            .items_center()
            .gap_3()
            .children(ResourceCategory::ALL.into_iter().map(|category| {
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .size(px(8.))
                            .rounded(px(2.))
                            .bg(resource_category_color(category, cx)),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(cx.theme().muted_foreground)
                            .child(category.title()),
                    )
                    .into_any_element()
            }))
            .into_any_element()
    }

    fn render_treemap_canvas(
        &mut self,
        root: &ResourceNode,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let model = directory::render_treemap(
            root,
            &self.navigation.focus_id,
            self.layout_mode,
            self.navigation.visible_depth(),
            TreemapRect::new(0.0, 0.0, width.max(1.0), height.max(1.0)),
        );
        let dark = cx.theme().mode.is_dark();
        let selected_id = self.navigation.selected_id.clone();
        let tile_border = if dark {
            rgba(0x00000059).into()
        } else {
            rgba(0xFFFFFF99).into()
        };
        let mut canvas = div()
            .id("kite-treemap-canvas")
            .relative()
            .w(px(width))
            .h(px(height))
            .flex_shrink_0()
            .rounded(px(12.))
            .overflow_hidden()
            .bg(crate::gpui_theme::glass_surface(cx, false))
            .border_1()
            .border_color(crate::gpui_theme::glass_border(cx))
            .on_scroll_wheel(cx.listener(|this, event: &ScrollWheelEvent, window, cx| {
                let delta = event.delta.pixel_delta(window.line_height()).y.as_f32();
                if delta > 0.0 {
                    this.zoom_treemap_in(cx);
                } else if delta < 0.0 {
                    this.drill_up_treemap(cx);
                }
                cx.stop_propagation();
            }));

        for column in &model.columns {
            let color = resource_category_color(column.category, cx);
            let label = if column.rect.width >= 104.0 {
                format!(
                    "{} · {}",
                    column.category.title(),
                    format_size_label(column.byte_size)
                )
            } else {
                column.category.title().to_string()
            };
            canvas = canvas.child(
                h_flex()
                    .absolute()
                    .left(px(column.rect.x))
                    .top(px(2.))
                    .w(px(column.rect.width.max(1.0)))
                    .h(px(16.))
                    .items_center()
                    .gap_1()
                    .overflow_hidden()
                    .child(div().size(px(6.)).rounded(px(2.)).bg(color))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().muted_foreground)
                            .child(label),
                    ),
            );
        }

        for placement in &model.placements {
            let is_selected = placement.node_id == selected_id;
            let is_focus = placement.node_id == self.navigation.focus_id;
            let width_px = placement.rect.width.max(1.0);
            let height_px = placement.rect.height.max(1.0);
            let alpha = (0.94 - placement.depth as f32 * 0.07).clamp(0.58, 0.94);
            let fill = resource_category_color(placement.category, cx).opacity(alpha);
            let label_color: Hsla = if dark {
                rgba(0xFFFFFFFF).into()
            } else {
                rgba(0x0B1220).into()
            };
            let accessibility_label = format!(
                "{}，{}，{}",
                placement.name,
                format_size_label(placement.byte_size),
                placement.category.title()
            );
            let mut tile = v_flex()
                .id(SharedString::from(format!(
                    "kite-treemap-tile-{}",
                    placement.node_id
                )))
                .absolute()
                .left(px(placement.rect.x))
                .top(px(placement.rect.y))
                .w(px(width_px))
                .h(px(height_px))
                .overflow_hidden()
                .rounded(px(if placement.depth == 0 { 8. } else { 3. }))
                .bg(fill)
                .border(px(if is_selected { 2. } else { 1. }))
                .border_color(if is_selected {
                    cx.theme().primary
                } else if is_focus {
                    cx.theme().foreground.opacity(0.55)
                } else {
                    tile_border
                })
                .aria_label(accessibility_label.clone());

            if placement.has_children {
                // Container tiles are visual backgrounds. Only their header is
                // interactive so parent rectangles never steal clicks from the
                // child tiles stacked above them.
                let header_height: f32 = if placement.depth == 0 {
                    17.0
                } else if height_px > 90.0 {
                    18.0
                } else {
                    13.0
                };
                if width_px >= 54.0 && height_px >= 20.0 {
                    let label = if width_px >= 112.0 {
                        format!(
                            "{} · {}",
                            placement.name,
                            format_size_label(placement.byte_size)
                        )
                    } else {
                        placement.name.clone()
                    };
                    let node_id = placement.node_id.clone();
                    tile = tile.child(
                        h_flex()
                            .id(SharedString::from(format!(
                                "kite-treemap-header-{}",
                                placement.node_id
                            )))
                            .absolute()
                            .left(px(0.))
                            .top(px(0.))
                            .w_full()
                            .h(px(header_height.min(height_px)))
                            .px(px(5.))
                            .items_center()
                            .overflow_hidden()
                            .cursor_pointer()
                            .aria_label(accessibility_label)
                            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                                this.select_treemap_node(node_id.clone(), event.click_count(), cx);
                            }))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(if placement.depth == 0 { 10.5 } else { 10.0 }))
                                    .font_weight(if placement.depth <= 1 {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(label_color)
                                    .child(label),
                            ),
                    );
                }
            } else if width_px >= 54.0 && height_px >= 20.0 {
                let node_id = placement.node_id.clone();
                tile = tile
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        this.select_treemap_node(node_id.clone(), event.click_count(), cx);
                    }))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .px(px(5.))
                            .pt(px(4.))
                            .truncate()
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(label_color)
                            .child(placement.name.clone()),
                    );
                if height_px >= 36.0 {
                    tile = tile.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .px(px(5.))
                            .truncate()
                            .text_size(px(9.))
                            .text_color(label_color.opacity(0.78))
                            .child(format_size_label(placement.byte_size)),
                    );
                }
            }
            canvas = canvas.child(tile);
        }

        if model.placements.is_empty() {
            canvas = canvas.child(
                h_flex()
                    .absolute()
                    .inset_0()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .child("目录中没有可绘制的非空项目"),
                    ),
            );
        }
        canvas.into_any_element()
    }

    fn render_treemap_inspector(
        &self,
        root: &ResourceNode,
        focus: &ResourceNode,
        selected: &ResourceNode,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let share = if focus.byte_size > 0 {
            (selected.byte_size as f64 / focus.byte_size as f64).clamp(0.0, 1.0) as f32
        } else if selected.id == focus.id {
            1.0
        } else {
            0.0
        };
        let depth = root
            .path_to(&selected.id)
            .map(|path| path.len().saturating_sub(1))
            .unwrap_or(0);
        let modified = selected
            .modified
            .map(format_system_time)
            .unwrap_or_else(|| "—".to_string());
        let category_color = resource_category_color(selected.category, cx);
        let muted = cx.theme().muted_foreground;
        let border = crate::gpui_theme::glass_border(cx);
        let can_focus = selected.id != self.navigation.focus_id && selected.has_children();
        let can_go_up = self.navigation.focus_id != root.id;

        let mut inspector = v_flex()
            .id("kite-treemap-inspector")
            .w(px(270.))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .overflow_y_scroll()
            .rounded(px(12.))
            .bg(crate::gpui_theme::glass_surface(cx, false))
            .border_1()
            .border_color(border)
            .p(px(14.))
            .gap_3();

        inspector = inspector
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(muted)
                    .child("选择"),
            )
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(selected.name.clone()),
            )
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_size(px(10.5))
                    .text_color(muted)
                    .child(selected.path.display().to_string()),
            )
            .child(
                h_flex()
                    .items_baseline()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format_size_label(selected.byte_size)),
                    )
                    .child(div().text_size(px(10.5)).text_color(muted).child(format!(
                        "占{}范围 {:.1}%",
                        if self.scan_truncated {
                            "已扫描"
                        } else {
                            "当前"
                        },
                        share * 100.0
                    ))),
            )
            .child(
                Progress::new("kite-treemap-share")
                    .value(share * 100.0)
                    .color(category_color)
                    .with_size(ComponentSize::Small)
                    .accessibility_label(format!(
                        "占{}范围 {:.0}%",
                        if self.scan_truncated {
                            "已扫描"
                        } else {
                            "当前"
                        },
                        share * 100.0
                    )),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(border)
                    .overflow_hidden()
                    .children(
                        [
                            ("文件", selected.file_count.to_string()),
                            ("修改", modified),
                            ("类型", selected.category.title().to_string()),
                            (
                                "层级",
                                format!("{depth} 层 · {} 个子项", selected.children.len()),
                            ),
                            ("可释放", format_size_label(selected.recoverable_bytes())),
                            ("可重建", format_size_label(selected.renewable_bytes())),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(index, (label, value))| {
                            h_flex()
                                .w_full()
                                .gap_2()
                                .px(px(8.))
                                .py(px(6.))
                                .when(index > 0, |this| this.border_t_1().border_color(border))
                                .child(
                                    div()
                                        .w(px(50.))
                                        .flex_shrink_0()
                                        .text_size(px(10.5))
                                        .text_color(muted)
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(11.))
                                        .child(value),
                                )
                                .into_any_element()
                        }),
                    ),
            )
            .child(
                h_flex()
                    .gap_1p5()
                    .flex_wrap()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .rounded(px(99.))
                            .bg(category_color.opacity(0.18))
                            .px(px(8.))
                            .py(px(3.))
                            .child(div().size(px(6.)).rounded_full().bg(category_color))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(selected.category.title()),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .rounded(px(99.))
                            .bg(cx.theme().muted.opacity(0.7))
                            .px(px(8.))
                            .py(px(3.))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(selected.disposition.title()),
                            ),
                    ),
            );

        if !selected.children.is_empty() {
            inspector = inspector
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(muted)
                        .child("直接子项"),
                )
                .child(v_flex().w_full().gap(px(3.)).children(
                    selected.children.iter().take(6).map(|child| {
                        let child_id = child.id.clone();
                        h_flex()
                            .id(SharedString::from(format!(
                                "kite-treemap-child-{}",
                                child.id
                            )))
                            .w_full()
                            .h(px(28.))
                            .px(px(6.))
                            .gap_2()
                            .items_center()
                            .rounded(px(6.))
                            .hover(|style| style.bg(crate::gpui_theme::hover_surface(cx)))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                                this.select_treemap_node(child_id.clone(), event.click_count(), cx);
                            }))
                            .child(
                                div()
                                    .size(px(7.))
                                    .rounded(px(2.))
                                    .bg(resource_category_color(child.category, cx)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(10.5))
                                    .child(child.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(9.5))
                                    .text_color(muted)
                                    .child(format_size_label(child.byte_size)),
                            )
                            .into_any_element()
                    }),
                ));
        }

        inspector =
            inspector.child(
                h_flex()
                    .w_full()
                    .gap_1p5()
                    .flex_wrap()
                    .child(
                        Button::new("kite-treemap-focus")
                            .outline()
                            .compact()
                            .label("聚焦放大")
                            .disabled(!can_focus)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.focus_selected_node(cx)
                            })),
                    )
                    .when(can_go_up, |this| {
                        this.child(
                            Button::new("kite-treemap-back")
                                .outline()
                                .compact()
                                .icon(IconName::ChevronLeft)
                                .label("返回上级")
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.drill_up_treemap(cx)
                                })),
                        )
                    })
                    .child(
                        Button::new("kite-treemap-copy-path")
                            .outline()
                            .compact()
                            .label("复制路径")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    this.selected_node()
                                        .map(|node| node.path.display().to_string())
                                        .unwrap_or_default(),
                                ));
                                this.notice = Some("已复制路径".into());
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("kite-treemap-rescan")
                            .outline()
                            .compact()
                            .icon(IconName::RotateCw)
                            .label("重新扫描")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.start_directory_scan(cx);
                            })),
                    ),
            );

        inspector.into_any_element()
    }

    fn render_treemap_workspace(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let header = self.render_header(cx);
        let usage_card = self.render_usage_card(cx);
        let viewport = window.viewport_size();
        let canvas_width = (viewport.width.as_f32() - 18.0 * 2.0 - 270.0 - 12.0).max(320.0);
        let reserved = if usage_card.is_some() { 365.0 } else { 245.0 };
        let canvas_height = (viewport.height.as_f32() - reserved).clamp(190.0, 440.0);

        if let Some(root) = self.root.clone() {
            let focus = root
                .node(&self.navigation.focus_id)
                .cloned()
                .unwrap_or_else(|| root.clone());
            let selected = root
                .node(&self.navigation.selected_id)
                .cloned()
                .unwrap_or_else(|| focus.clone());
            let can_go_up = self.navigation.focus_id != root.id;
            let can_reset = can_go_up || self.navigation.zoom_level > 0;
            let breadcrumb = self.render_breadcrumb(&root, cx);
            let legend = self.render_treemap_legend(cx);
            let canvas = self.render_treemap_canvas(&root, canvas_width, canvas_height, cx);
            let inspector = self.render_treemap_inspector(&root, &focus, &selected, cx);
            let squarified_selected = self.layout_mode == TreemapLayoutMode::Squarified;
            let layout_button = |active: bool, id: &'static str, label: &'static str| {
                let button = if active {
                    Button::new(id).primary().compact()
                } else {
                    Button::new(id).ghost().compact()
                };
                button.label(label)
            };
            let toolbar = h_flex()
                .w_full()
                .h(px(36.))
                .items_center()
                .gap_1p5()
                .child(
                    Button::new("kite-treemap-toolbar-back")
                        .ghost()
                        .compact()
                        .icon(IconName::ChevronLeft)
                        .tooltip("返回上级")
                        .disabled(!can_go_up)
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.drill_up_treemap(cx)),
                        ),
                )
                .child(
                    Button::new("kite-treemap-toolbar-reset")
                        .ghost()
                        .compact()
                        .icon(IconName::RotateCw)
                        .tooltip("回到根目录")
                        .disabled(!can_reset)
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.reset_treemap(cx)),
                        ),
                )
                .child(
                    div()
                        .w(px(1.))
                        .h(px(18.))
                        .bg(crate::gpui_theme::hairline(cx)),
                )
                .child(breadcrumb)
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .rounded(px(8.))
                        .bg(cx.theme().muted.opacity(0.55))
                        .p(px(2.))
                        .gap(px(1.))
                        .child(
                            layout_button(
                                squarified_selected,
                                "kite-treemap-mode-squarified",
                                TreemapLayoutMode::Squarified.title(),
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.layout_mode = TreemapLayoutMode::Squarified;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            layout_button(
                                !squarified_selected,
                                "kite-treemap-mode-columns",
                                TreemapLayoutMode::TypeColumns.title(),
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.layout_mode = TreemapLayoutMode::TypeColumns;
                                    cx.notify();
                                },
                            )),
                        ),
                );
            let scope_size = if self.scan_truncated {
                format!("已扫描 {}", format_size_label(focus.byte_size))
            } else {
                format_size_label(focus.byte_size)
            };
            let mut status_parts = vec![scope_size, format!("{} 个文件", focus.file_count)];
            if let Some(summary) = self.scan_summary.clone() {
                status_parts.push(summary.to_string());
            }
            let status = status_parts.join(" · ");
            let body = h_flex()
                .w_full()
                .flex_1()
                .min_h_0()
                .gap_3()
                .items_start()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .child(legend)
                        .child(canvas),
                )
                .child(inspector)
                .into_any_element();

            return v_flex()
                .id("kite-properties-treemap-root")
                .size_full()
                .bg(crate::gpui_theme::window_backdrop(cx))
                .text_color(cx.theme().foreground)
                .p(px(18.))
                .gap_3()
                .child(header)
                .when_some(usage_card, |this, card| this.child(card))
                .child(toolbar)
                .child(body)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(10.5))
                                .text_color(muted)
                                .child(status),
                        )
                        .child(
                            h_flex().gap_1p5().child(
                                Button::new("kite-treemap-footer-close")
                                    .primary()
                                    .compact()
                                    .label("关闭")
                                    .on_click(|_, window, _| window.remove_window()),
                            ),
                        ),
                )
                .into_any_element();
        }

        let loading_or_error = if self.scanning {
            v_flex()
                .flex_1()
                .w_full()
                .items_center()
                .justify_center()
                .gap_2()
                .child(Icon::new(IconName::Loader).size(px(22.)).text_color(muted))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(muted)
                        .child("正在扫描目录并生成 Treemap…"),
                )
                .into_any_element()
        } else {
            v_flex()
                .flex_1()
                .w_full()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().danger)
                        .child(
                            self.scan_error
                                .clone()
                                .unwrap_or_else(|| "无法读取目录内容".into()),
                        ),
                )
                .child(
                    Button::new("kite-treemap-retry")
                        .outline()
                        .compact()
                        .label("重新扫描")
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.start_directory_scan(cx);
                        })),
                )
                .into_any_element()
        };

        v_flex()
            .id("kite-properties-treemap-loading-root")
            .size_full()
            .bg(crate::gpui_theme::window_backdrop(cx))
            .text_color(cx.theme().foreground)
            .p(px(18.))
            .gap_3()
            .child(header)
            .when_some(usage_card, |this, card| this.child(card))
            .child(loading_or_error)
            .child(
                h_flex().w_full().justify_end().child(
                    Button::new("kite-properties-loading-close")
                        .primary()
                        .compact()
                        .label("关闭")
                        .on_click(|_, window, _| window.remove_window()),
                ),
            )
            .into_any_element()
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: AnyElement = if self.data.is_directory {
            self.render_treemap_workspace(window, cx)
        } else {
            self.render_file_properties(cx)
        };
        content
    }
}

impl PropertiesWindow {
    fn render_file_properties(&self, cx: &mut Context<Self>) -> AnyElement {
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
            .into_any_element()
    }
}

fn properties_window_title(data: &PropertiesData) -> String {
    format!("属性 — {}", data.name)
}

fn properties_preferred_size(data: &PropertiesData) -> Size<Pixels> {
    if data.is_directory {
        size(px(1120.), px(860.))
    } else {
        size(px(620.), px(660.))
    }
}

fn properties_minimum_size(data: &PropertiesData) -> Size<Pixels> {
    if data.is_directory {
        size(px(860.), px(620.))
    } else {
        size(px(500.), px(520.))
    }
}

fn resource_category_color(category: ResourceCategory, cx: &App) -> Hsla {
    if cx.theme().mode.is_dark() {
        match category {
            ResourceCategory::CodeAndBuild => rgb(0x67D391).into(),
            ResourceCategory::Images => rgb(0x64B5FF).into(),
            ResourceCategory::Documents => rgb(0x70B4FF).into(),
            ResourceCategory::Archives => rgb(0xF1A85B).into(),
            ResourceCategory::Applications => rgb(0xC59BFF).into(),
            ResourceCategory::Audio => rgb(0xD78CFF).into(),
            ResourceCategory::Video => rgb(0xFF8791).into(),
            ResourceCategory::Other => rgb(0x9BA6B8).into(),
        }
    } else {
        match category {
            ResourceCategory::CodeAndBuild => rgb(0x1F9D62).into(),
            ResourceCategory::Images => rgb(0x2563EB).into(),
            ResourceCategory::Documents => rgb(0x2F73D9).into(),
            ResourceCategory::Archives => rgb(0xB45309).into(),
            ResourceCategory::Applications => rgb(0x7C3AED).into(),
            ResourceCategory::Audio => rgb(0x9333EA).into(),
            ResourceCategory::Video => rgb(0xE11D48).into(),
            ResourceCategory::Other => rgb(0x64748B).into(),
        }
    }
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

        let snapshot = directory::scan_directory_tree(&root).expect("scan directory tree");
        assert_eq!(snapshot.root.file_count, 2);
        assert_eq!(snapshot.root.directory_count(), 1);
        assert_eq!(snapshot.root.byte_size, 12);
        assert_eq!(snapshot.skipped_entry_count, 0);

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
