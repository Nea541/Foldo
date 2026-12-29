use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

const DEFAULT_MAX_ENTRIES: u64 = 50_000;
const DEFAULT_MAX_DEPTH: usize = 16;
const MAX_VISIBLE_DEPTH: usize = 8;
const MAX_ZOOM_LEVEL: u8 = 5;
const MAX_LAYOUT_CHILDREN: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum ResourceCategory {
    CodeAndBuild,
    Images,
    Documents,
    Archives,
    Applications,
    Audio,
    Video,
    Other,
}

impl ResourceCategory {
    pub(crate) const ALL: [Self; 8] = [
        Self::CodeAndBuild,
        Self::Images,
        Self::Documents,
        Self::Archives,
        Self::Applications,
        Self::Audio,
        Self::Video,
        Self::Other,
    ];

    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::CodeAndBuild => "代码与构建",
            Self::Images => "图片",
            Self::Documents => "文档",
            Self::Archives => "压缩包",
            Self::Applications => "应用程序",
            Self::Audio => "音频",
            Self::Video => "视频",
            Self::Other => "其他",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResourceDisposition {
    Keep,
    Reclaimable,
    Renewable,
    Review,
}

impl ResourceDisposition {
    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::Keep => "保留",
            Self::Reclaimable => "可释放",
            Self::Renewable => "可重新生成",
            Self::Review => "待复核",
        }
    }

    pub(crate) const fn is_candidate(self) -> bool {
        !matches!(self, Self::Keep)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TreemapLayoutMode {
    #[default]
    Squarified,
    TypeColumns,
}

impl TreemapLayoutMode {
    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::Squarified => "块状堆叠",
            Self::TypeColumns => "类型列",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ResourceNode {
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub is_directory: bool,
    pub byte_size: u64,
    pub file_count: u64,
    pub modified: Option<SystemTime>,
    pub category: ResourceCategory,
    pub disposition: ResourceDisposition,
    pub children: Vec<ResourceNode>,
}

impl ResourceNode {
    pub(crate) fn has_children(&self) -> bool {
        !self.children.is_empty()
    }

    pub(crate) fn node(&self, id: &str) -> Option<&Self> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.node(id))
    }

    pub(crate) fn path_to(&self, id: &str) -> Option<Vec<Self>> {
        if self.id == id {
            return Some(vec![self.clone()]);
        }
        for child in &self.children {
            if let Some(mut path) = child.path_to(id) {
                path.insert(0, self.clone());
                return Some(path);
            }
        }
        None
    }

    pub(crate) fn parent_id_of(&self, id: &str) -> Option<String> {
        if self.id == id {
            return None;
        }
        for child in &self.children {
            if child.id == id {
                return Some(self.id.clone());
            }
            if let Some(parent) = child.parent_id_of(id) {
                return Some(parent);
            }
        }
        None
    }

    pub(crate) fn directory_count(&self) -> u64 {
        self.children.iter().fold(0, |total, child| {
            total
                + u64::from(child.is_directory)
                + if child.is_directory {
                    child.directory_count()
                } else {
                    0
                }
        })
    }

    pub(crate) fn recoverable_bytes(&self) -> u64 {
        if self.disposition.is_candidate() {
            return self.byte_size;
        }
        self.children.iter().fold(0u64, |total, child| {
            total.saturating_add(child.recoverable_bytes())
        })
    }

    pub(crate) fn renewable_bytes(&self) -> u64 {
        if self.disposition == ResourceDisposition::Renewable {
            return self.byte_size;
        }
        self.children.iter().fold(0u64, |total, child| {
            total.saturating_add(child.renewable_bytes())
        })
    }
}

#[derive(Clone, Debug)]
pub(crate) struct DirectoryScanSnapshot {
    pub root: ResourceNode,
    pub scanned_entry_count: u64,
    pub skipped_entry_count: u64,
    pub truncated: bool,
}

struct ScanBudget {
    maximum_entries: u64,
    maximum_depth: usize,
    scanned_entry_count: u64,
    skipped_entry_count: u64,
    truncated: bool,
}

struct MutableNode {
    path: PathBuf,
    name: String,
    is_directory: bool,
    byte_size: u64,
    file_count: u64,
    modified: Option<SystemTime>,
    category: ResourceCategory,
    disposition: ResourceDisposition,
    children: Vec<usize>,
}

pub(crate) fn scan_directory_tree(root: &Path) -> Result<DirectoryScanSnapshot, String> {
    let metadata =
        std::fs::symlink_metadata(root).map_err(|error| format!("无法读取目录信息：{error}"))?;
    if !metadata.is_dir() {
        return Err("所选项目不是目录".to_string());
    }
    let root_name = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| root.display().to_string());
    #[cfg(unix)]
    let root_device = metadata.dev();
    let mut budget = ScanBudget {
        maximum_entries: DEFAULT_MAX_ENTRIES,
        maximum_depth: DEFAULT_MAX_DEPTH,
        scanned_entry_count: 0,
        skipped_entry_count: 0,
        truncated: false,
    };
    let mut arena = vec![MutableNode {
        path: root.to_path_buf(),
        name: root_name,
        is_directory: true,
        byte_size: 0,
        file_count: 0,
        modified: metadata.modified().ok(),
        category: ResourceCategory::Other,
        disposition: ResourceDisposition::Keep,
        children: Vec::new(),
    }];
    let mut directories = VecDeque::from([(0usize, root.to_path_buf(), 0usize)]);
    'breadth_first: while let Some((parent_index, directory, depth)) = directories.pop_front() {
        if depth >= budget.maximum_depth {
            budget.skipped_entry_count = budget.skipped_entry_count.saturating_add(1);
            continue;
        }
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => {
                budget.skipped_entry_count = budget.skipped_entry_count.saturating_add(1);
                continue;
            }
        };
        for entry in entries {
            if budget.scanned_entry_count >= budget.maximum_entries {
                budget.truncated = true;
                break 'breadth_first;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => {
                    budget.skipped_entry_count = budget.skipped_entry_count.saturating_add(1);
                    continue;
                }
            };
            let path = entry.path();
            let metadata = match std::fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(_) => {
                    budget.skipped_entry_count = budget.skipped_entry_count.saturating_add(1);
                    continue;
                }
            };
            if metadata.file_type().is_symlink() {
                budget.skipped_entry_count = budget.skipped_entry_count.saturating_add(1);
                continue;
            }
            let is_directory = metadata.is_dir();
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_directory
                && (should_skip_directory(root, &path, &name) || {
                    #[cfg(unix)]
                    {
                        metadata.dev() != root_device
                    }
                    #[cfg(not(unix))]
                    {
                        false
                    }
                })
            {
                budget.skipped_entry_count = budget.skipped_entry_count.saturating_add(1);
                continue;
            }
            let child_index = arena.len();
            arena.push(MutableNode {
                path: path.clone(),
                name,
                is_directory,
                byte_size: if is_directory { 0 } else { metadata.len() },
                file_count: u64::from(!is_directory),
                modified: metadata.modified().ok(),
                category: classify_path(&path, is_directory),
                disposition: classify_disposition(&path, is_directory),
                children: Vec::new(),
            });
            arena[parent_index].children.push(child_index);
            budget.scanned_entry_count = budget.scanned_entry_count.saturating_add(1);
            if is_directory {
                directories.push_back((child_index, path, depth + 1));
            }
        }
    }
    let root_node = freeze_arena(&arena, 0);
    Ok(DirectoryScanSnapshot {
        root: root_node,
        scanned_entry_count: budget.scanned_entry_count,
        skipped_entry_count: budget.skipped_entry_count,
        truncated: budget.truncated,
    })
}

fn freeze_arena(arena: &[MutableNode], index: usize) -> ResourceNode {
    let mutable = &arena[index];
    let mut children = mutable
        .children
        .iter()
        .map(|child_index| freeze_arena(arena, *child_index))
        .collect::<Vec<_>>();
    children.sort_by(|left, right| {
        right
            .byte_size
            .cmp(&left.byte_size)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    let aggregate_size = children
        .iter()
        .fold(0u64, |total, child| total.saturating_add(child.byte_size));
    let aggregate_files = children
        .iter()
        .fold(0u64, |total, child| total.saturating_add(child.file_count));
    let category = if mutable.is_directory && mutable.category == ResourceCategory::Other {
        dominant_category(&children)
    } else {
        mutable.category
    };
    let modified = children
        .iter()
        .filter_map(|child| child.modified)
        .chain(mutable.modified)
        .max();
    ResourceNode {
        id: mutable.path.display().to_string(),
        path: mutable.path.clone(),
        name: mutable.name.clone(),
        is_directory: mutable.is_directory,
        byte_size: if mutable.is_directory {
            aggregate_size
        } else {
            mutable.byte_size
        },
        file_count: if mutable.is_directory {
            aggregate_files
        } else {
            mutable.file_count.max(1)
        },
        modified,
        category,
        disposition: mutable.disposition,
        children,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TreemapRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl TreemapRect {
    pub(crate) const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn max_y(self) -> f32 {
        self.y + self.height
    }

    fn inset(self, horizontal: f32, top: f32, bottom: f32) -> Self {
        Self {
            x: self.x + horizontal,
            y: self.y + top,
            width: (self.width - horizontal * 2.0).max(1.0),
            height: (self.height - top - bottom).max(1.0),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct TreemapPlacement {
    pub node_id: String,
    pub name: String,
    pub rect: TreemapRect,
    pub depth: usize,
    pub byte_size: u64,
    pub category: ResourceCategory,
    pub has_children: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct TreemapColumn {
    pub category: ResourceCategory,
    pub byte_size: u64,
    pub rect: TreemapRect,
}

#[derive(Clone, Debug)]
pub(crate) struct TreemapRenderModel {
    pub placements: Vec<TreemapPlacement>,
    pub columns: Vec<TreemapColumn>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TreemapNavigation {
    pub root_id: String,
    pub focus_id: String,
    pub selected_id: String,
    pub zoom_level: u8,
}

impl TreemapNavigation {
    pub(crate) fn new(root_id: impl Into<String>) -> Self {
        let root_id = root_id.into();
        Self {
            focus_id: root_id.clone(),
            selected_id: root_id.clone(),
            root_id,
            zoom_level: 0,
        }
    }

    pub(crate) fn visible_depth(&self) -> usize {
        (3usize + self.zoom_level as usize).min(MAX_VISIBLE_DEPTH)
    }

    pub(crate) fn select(&mut self, node_id: impl Into<String>) {
        self.selected_id = node_id.into();
    }

    pub(crate) fn focus_node(&mut self, node: &ResourceNode) -> bool {
        if !node.has_children() || node.id == self.focus_id {
            return false;
        }
        self.focus_id = node.id.clone();
        self.selected_id = node.id.clone();
        self.zoom_level = self.zoom_level.saturating_add(1).min(MAX_ZOOM_LEVEL);
        true
    }

    pub(crate) fn drill_up(&mut self, root: &ResourceNode) -> bool {
        let Some(parent_id) = root.parent_id_of(&self.focus_id) else {
            return false;
        };
        self.focus_id = parent_id.clone();
        self.selected_id = parent_id;
        self.zoom_level = self.zoom_level.saturating_sub(1);
        true
    }

    pub(crate) fn reset(&mut self, root_id: impl Into<String>) {
        *self = Self::new(root_id);
    }
}

pub(crate) fn render_treemap(
    root: &ResourceNode,
    focus_id: &str,
    mode: TreemapLayoutMode,
    visible_depth: usize,
    rect: TreemapRect,
) -> TreemapRenderModel {
    let focus = root.node(focus_id).unwrap_or(root);
    match mode {
        TreemapLayoutMode::Squarified => render_squarified(focus, visible_depth, rect),
        TreemapLayoutMode::TypeColumns => render_type_columns(focus, visible_depth, rect),
    }
}

fn render_squarified(
    focus: &ResourceNode,
    visible_depth: usize,
    rect: TreemapRect,
) -> TreemapRenderModel {
    let safe_rect = TreemapRect::new(
        rect.x.max(0.0),
        rect.y.max(0.0),
        rect.width.max(0.0),
        rect.height.max(0.0),
    );
    let mut placements = vec![placement_for(focus, safe_rect, 0)];
    if safe_rect.width > 0.0 && safe_rect.height > 0.0 {
        let maximum_depth = visible_depth.clamp(1, MAX_VISIBLE_DEPTH);
        recurse_squarified(focus, safe_rect, 0, maximum_depth, &mut placements);
    }
    placements.sort_by_key(|placement| placement.depth);
    TreemapRenderModel {
        placements,
        columns: Vec::new(),
    }
}

fn recurse_squarified(
    node: &ResourceNode,
    rect: TreemapRect,
    depth: usize,
    maximum_depth: usize,
    placements: &mut Vec<TreemapPlacement>,
) {
    if depth >= maximum_depth || !node.has_children() || rect.width <= 42.0 || rect.height <= 30.0 {
        return;
    }
    let header = if depth == 0 {
        17.0
    } else if rect.height > 90.0 {
        18.0
    } else {
        13.0
    };
    let content = rect.inset(2.0, header, 4.0);
    for placed in place_squarified(&layout_children(node, MAX_LAYOUT_CHILDREN), content) {
        let child_rect = placed.rect;
        placements.push(placement_for(&placed.node, child_rect, depth + 1));
        recurse_squarified(
            &placed.node,
            child_rect,
            depth + 1,
            maximum_depth,
            placements,
        );
    }
}

struct PlacedNode {
    node: ResourceNode,
    rect: TreemapRect,
}

struct WorkItem {
    node: ResourceNode,
    area: f32,
}

fn place_squarified(nodes: &[ResourceNode], rect: TreemapRect) -> Vec<PlacedNode> {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return Vec::new();
    }
    let mut source = nodes
        .iter()
        .filter(|node| node.byte_size > 0)
        .cloned()
        .collect::<Vec<_>>();
    source.sort_by(|left, right| {
        right
            .byte_size
            .cmp(&left.byte_size)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    if source.is_empty() {
        return Vec::new();
    }
    let total = source
        .iter()
        .fold(0u64, |total, node| total.saturating_add(node.byte_size));
    if total == 0 {
        return Vec::new();
    }
    let scale = rect.width * rect.height / total as f32;
    let mut remaining = source
        .into_iter()
        .map(|node| WorkItem {
            area: (node.byte_size as f32 * scale).max(0.0001),
            node,
        })
        .collect::<Vec<_>>();
    let mut x = rect.x;
    let mut y = rect.y;
    let mut width = rect.width;
    let mut height = rect.height;
    let mut output = Vec::new();
    while !remaining.is_empty() && width > 0.0001 && height > 0.0001 {
        let short_side = width.min(height);
        let mut row = vec![remaining.remove(0)];
        while let Some(candidate) = remaining.first() {
            let current_ratio = worst_aspect_ratio(&row, short_side);
            let mut with_candidate = row.iter().map(|item| item.area).collect::<Vec<_>>();
            with_candidate.push(candidate.area);
            let candidate_ratio = worst_aspect_ratio_values(&with_candidate, short_side);
            if candidate_ratio > current_ratio {
                break;
            }
            row.push(remaining.remove(0));
        }
        let row_area = row.iter().map(|item| item.area).sum::<f32>();
        if width >= height {
            let row_width = (row_area / height).min(width);
            let mut cursor_y = y;
            let last = row.len().saturating_sub(1);
            for (index, item) in row.into_iter().enumerate() {
                let item_height = if index == last {
                    (y + height - cursor_y).max(0.0)
                } else if row_width > 0.0 {
                    item.area / row_width
                } else {
                    0.0
                };
                output.push(PlacedNode {
                    node: item.node,
                    rect: TreemapRect::new(x, cursor_y, row_width, item_height),
                });
                cursor_y += item_height;
            }
            x += row_width;
            width = (width - row_width).max(0.0);
        } else {
            let row_height = (row_area / width).min(height);
            let mut cursor_x = x;
            let last = row.len().saturating_sub(1);
            for (index, item) in row.into_iter().enumerate() {
                let item_width = if index == last {
                    (x + width - cursor_x).max(0.0)
                } else if row_height > 0.0 {
                    item.area / row_height
                } else {
                    0.0
                };
                output.push(PlacedNode {
                    node: item.node,
                    rect: TreemapRect::new(cursor_x, y, item_width, row_height),
                });
                cursor_x += item_width;
            }
            y += row_height;
            height = (height - row_height).max(0.0);
        }
    }
    output
}

fn worst_aspect_ratio(row: &[WorkItem], short_side: f32) -> f32 {
    let areas = row.iter().map(|item| item.area).collect::<Vec<_>>();
    worst_aspect_ratio_values(&areas, short_side)
}

fn worst_aspect_ratio_values(areas: &[f32], short_side: f32) -> f32 {
    if areas.is_empty() || short_side <= 0.0 {
        return f32::INFINITY;
    }
    let sum = areas.iter().sum::<f32>();
    if sum <= 0.0 {
        return f32::INFINITY;
    }
    let maximum = areas.iter().copied().fold(0.0f32, f32::max);
    let minimum = areas.iter().copied().fold(f32::INFINITY, f32::min);
    if minimum <= 0.0 || !minimum.is_finite() {
        return f32::INFINITY;
    }
    let side_squared = short_side * short_side;
    (side_squared * maximum / (sum * sum)).max((sum * sum) / (side_squared * minimum))
}

fn render_type_columns(
    focus: &ResourceNode,
    visible_depth: usize,
    rect: TreemapRect,
) -> TreemapRenderModel {
    let safe_rect = TreemapRect::new(
        rect.x.max(0.0),
        rect.y.max(0.0),
        rect.width.max(0.0),
        rect.height.max(0.0),
    );
    if safe_rect.width <= 0.0 || safe_rect.height <= 0.0 {
        return TreemapRenderModel {
            placements: Vec::new(),
            columns: Vec::new(),
        };
    }
    let plot_rect = TreemapRect::new(
        safe_rect.x,
        safe_rect.y + 18.0,
        safe_rect.width,
        (safe_rect.height - 18.0).max(1.0),
    );
    let visible = layout_children(focus, MAX_LAYOUT_CHILDREN);
    if visible.is_empty() {
        return TreemapRenderModel {
            placements: vec![placement_for(focus, plot_rect, 0)],
            columns: Vec::new(),
        };
    }
    let mut grouped = BTreeMap::<ResourceCategory, Vec<ResourceNode>>::new();
    for child in visible {
        grouped.entry(child.category).or_default().push(child);
    }
    let groups = ResourceCategory::ALL
        .iter()
        .filter_map(|category| {
            let nodes = grouped.remove(category)?;
            let total = nodes
                .iter()
                .fold(0u64, |total, node| total.saturating_add(node.byte_size));
            (total > 0).then_some((*category, nodes, total))
        })
        .collect::<Vec<_>>();
    if groups.is_empty() {
        return TreemapRenderModel {
            placements: vec![placement_for(focus, plot_rect, 0)],
            columns: Vec::new(),
        };
    }
    let global_maximum = groups
        .iter()
        .map(|(_, _, total)| *total)
        .max()
        .unwrap_or(1)
        .max(1);
    let gap = 5.0;
    let column_width =
        (plot_rect.width - gap * (groups.len().saturating_sub(1) as f32)) / groups.len() as f32;
    let maximum_depth = visible_depth.clamp(1, MAX_VISIBLE_DEPTH);
    let mut placements = Vec::new();
    let mut columns = Vec::new();
    for (index, (category, nodes, total)) in groups.into_iter().enumerate() {
        let ratio = total as f32 / global_maximum as f32;
        let height = (plot_rect.height * ratio).max(2.0);
        let column_rect = TreemapRect::new(
            plot_rect.x + index as f32 * (column_width.max(1.0) + gap),
            plot_rect.max_y() - height,
            column_width.max(1.0),
            height,
        );
        columns.push(TreemapColumn {
            category,
            byte_size: total,
            rect: column_rect,
        });
        let mut cursor_y = column_rect.y;
        let last = nodes.len().saturating_sub(1);
        for (child_index, child) in nodes.into_iter().enumerate() {
            let child_height = if child_index == last {
                (column_rect.max_y() - cursor_y).max(0.5)
            } else {
                (column_rect.height * child.byte_size as f32 / total as f32).max(0.5)
            };
            let child_rect =
                TreemapRect::new(column_rect.x, cursor_y, column_rect.width, child_height);
            cursor_y += child_height;
            placements.push(placement_for(&child, child_rect, 1));
            stack_type_column(&child, child_rect, 1, maximum_depth, &mut placements);
        }
    }
    placements.sort_by_key(|placement| placement.depth);
    TreemapRenderModel {
        placements,
        columns,
    }
}

fn stack_type_column(
    node: &ResourceNode,
    rect: TreemapRect,
    depth: usize,
    maximum_depth: usize,
    placements: &mut Vec<TreemapPlacement>,
) {
    if depth >= maximum_depth || !node.has_children() || rect.width <= 24.0 || rect.height <= 14.0 {
        return;
    }
    let header = if rect.height > 42.0 { 12.0 } else { 5.0 };
    let stack_rect = rect.inset(1.5, header + 1.0, 3.0);
    let eligible = layout_children(node, 24)
        .into_iter()
        .filter(|child| child.byte_size > 0)
        .collect::<Vec<_>>();
    if eligible.is_empty() {
        return;
    }
    let total = eligible
        .iter()
        .fold(0u64, |total, child| total.saturating_add(child.byte_size));
    if total == 0 {
        return;
    }
    let mut cursor_y = stack_rect.y;
    let last = eligible.len().saturating_sub(1);
    for (index, child) in eligible.into_iter().enumerate() {
        let child_height = if index == last {
            (stack_rect.max_y() - cursor_y).max(0.5)
        } else {
            (stack_rect.height * child.byte_size as f32 / total as f32).max(0.5)
        };
        let child_rect = TreemapRect::new(stack_rect.x, cursor_y, stack_rect.width, child_height);
        cursor_y += child_height;
        placements.push(placement_for(&child, child_rect, depth + 1));
        stack_type_column(&child, child_rect, depth + 1, maximum_depth, placements);
    }
}

fn placement_for(node: &ResourceNode, rect: TreemapRect, depth: usize) -> TreemapPlacement {
    TreemapPlacement {
        node_id: node.id.clone(),
        name: node.name.clone(),
        rect,
        depth,
        byte_size: node.byte_size,
        category: node.category,
        has_children: node.has_children(),
    }
}

fn layout_children(parent: &ResourceNode, limit: usize) -> Vec<ResourceNode> {
    let limit = limit.max(2);
    if parent.children.len() <= limit {
        return parent.children.clone();
    }
    let mut visible = parent
        .children
        .iter()
        .take(limit - 1)
        .cloned()
        .collect::<Vec<_>>();
    let remainder = &parent.children[limit - 1..];
    let byte_size = remainder
        .iter()
        .fold(0u64, |total, child| total.saturating_add(child.byte_size));
    let file_count = remainder
        .iter()
        .fold(0u64, |total, child| total.saturating_add(child.file_count));
    visible.push(ResourceNode {
        id: format!("{}::__other__", parent.id),
        path: parent.path.clone(),
        name: format!("其他 {} 项", remainder.len()),
        is_directory: false,
        byte_size,
        file_count,
        modified: None,
        category: ResourceCategory::Other,
        disposition: ResourceDisposition::Keep,
        children: Vec::new(),
    });
    visible
}

fn dominant_category(children: &[ResourceNode]) -> ResourceCategory {
    let mut totals = [0u64; 8];
    for child in children {
        let index = ResourceCategory::ALL
            .iter()
            .position(|category| *category == child.category)
            .unwrap_or(7);
        totals[index] = totals[index].saturating_add(child.byte_size.max(1));
    }
    let mut best = (ResourceCategory::Other, 0u64);
    for (index, category) in ResourceCategory::ALL.iter().enumerate() {
        if totals[index] > best.1 {
            best = (*category, totals[index]);
        }
    }
    best.0
}

fn should_skip_directory(root: &Path, path: &Path, name: &str) -> bool {
    if matches!(
        name,
        ".fseventsd"
            | ".Spotlight-V100"
            | ".DocumentRevisions-V100"
            | ".TemporaryItems"
            | ".Trashes"
            | ".vol"
    ) {
        return true;
    }
    if root == Path::new("/") {
        if matches!(
            path.to_str(),
            Some("/System/Volumes" | "/Volumes" | "/dev" | "/Network" | "/net")
        ) {
            return true;
        }
        // Disk-level scans should not block on per-user TCC consent sheets.
        // Opening a protected folder directly still scans it normally.
        let components = path
            .components()
            .filter_map(|component| match component {
                std::path::Component::Normal(value) => Some(value),
                _ => None,
            })
            .collect::<Vec<_>>();
        if components.len() >= 3
            && components[0] == "Users"
            && matches!(
                components[2].to_str(),
                Some(
                    "Desktop"
                        | "Documents"
                        | "Downloads"
                        | "Library"
                        | "Music"
                        | "Pictures"
                        | "Movies"
                )
            )
        {
            return true;
        }
    }
    false
}

fn classify_path(path: &Path, is_directory: bool) -> ResourceCategory {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if is_directory {
        if matches!(
            extension.as_str(),
            "app" | "framework" | "bundle" | "xpc" | "appex" | "kext" | "plugin"
        ) {
            return ResourceCategory::Applications;
        }
        if matches!(extension.as_str(), "xcodeproj" | "xcworkspace") {
            return ResourceCategory::CodeAndBuild;
        }
        return ResourceCategory::Other;
    }
    if contains_extension(
        &extension,
        &[
            "swift",
            "m",
            "mm",
            "h",
            "hpp",
            "c",
            "cc",
            "cpp",
            "cxx",
            "rs",
            "go",
            "py",
            "pyi",
            "rb",
            "php",
            "java",
            "kt",
            "kts",
            "scala",
            "cs",
            "fs",
            "js",
            "jsx",
            "mjs",
            "cjs",
            "ts",
            "tsx",
            "vue",
            "svelte",
            "dart",
            "lua",
            "sh",
            "zsh",
            "bash",
            "fish",
            "ps1",
            "sql",
            "html",
            "htm",
            "css",
            "scss",
            "less",
            "json",
            "jsonc",
            "yaml",
            "yml",
            "toml",
            "xml",
            "plist",
            "gradle",
            "lock",
            "pbxproj",
            "xcconfig",
            "entitlements",
            "modulemap",
            "strings",
            "metal",
            "glsl",
            "vert",
            "frag",
            "wasm",
            "o",
            "obj",
            "class",
            "pyc",
        ],
    ) {
        return ResourceCategory::CodeAndBuild;
    }
    if contains_extension(
        &extension,
        &[
            "png", "jpg", "jpeg", "gif", "heic", "heif", "webp", "tif", "tiff", "bmp", "svg",
            "ico", "icns", "psd", "ai", "sketch", "fig", "raw", "dng",
        ],
    ) {
        return ResourceCategory::Images;
    }
    if contains_extension(
        &extension,
        &[
            "md", "markdown", "txt", "rtf", "pdf", "doc", "docx", "pages", "odt", "csv", "tsv",
            "xls", "xlsx", "numbers", "ppt", "pptx", "key", "epub",
        ],
    ) {
        return ResourceCategory::Documents;
    }
    if contains_extension(
        &extension,
        &[
            "zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "dmg", "iso", "pkg", "xip",
        ],
    ) {
        return ResourceCategory::Archives;
    }
    if contains_extension(
        &extension,
        &[
            "exe", "msi", "dll", "so", "dylib", "bin", "appimage", "deb", "rpm", "app",
        ],
    ) {
        return ResourceCategory::Applications;
    }
    if contains_extension(
        &extension,
        &[
            "mp3", "wav", "wave", "aif", "aiff", "aac", "m4a", "flac", "ogg", "opus", "caf",
        ],
    ) {
        return ResourceCategory::Audio;
    }
    if contains_extension(
        &extension,
        &[
            "mp4", "mkv", "mov", "avi", "webm", "m4v", "wmv", "flv", "mpeg", "mpg", "3gp", "m2ts",
            "vob", "ogv",
        ],
    ) {
        return ResourceCategory::Video;
    }
    ResourceCategory::Other
}

fn classify_disposition(path: &Path, is_directory: bool) -> ResourceDisposition {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if is_directory {
        if matches!(
            name.as_str(),
            "tmp"
                | "temp"
                | "temporary"
                | "cache"
                | "caches"
                | "logs"
                | "log"
                | "crash reports"
                | "diagnostics"
                | "trash"
                | ".trash"
                | "downloads"
        ) || (name.starts_with('.') && name.contains("cache"))
        {
            return ResourceDisposition::Reclaimable;
        }
        if matches!(
            name.as_str(),
            "build"
                | ".build"
                | "deriveddata"
                | "target"
                | "dist"
                | "out"
                | "output"
                | "node_modules"
                | "vendor"
                | "pods"
                | ".gradle"
                | ".next"
                | ".nuxt"
                | ".cache"
                | ".swiftpm"
                | "coverage"
                | ".tox"
                | ".venv"
                | "venv"
                | "cmake-build-debug"
                | "cmake-build-release"
                | "generated"
                | "generated sources"
        ) {
            return ResourceDisposition::Renewable;
        }
        if matches!(
            name.as_str(),
            "screenshots"
                | "recordings"
                | "exports"
                | "backup"
                | "backups"
                | "archive"
                | "archives"
        ) {
            return ResourceDisposition::Review;
        }
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if contains_extension(&extension, &["tmp", "temp", "log", "crash", "diagnostic"]) {
        return ResourceDisposition::Reclaimable;
    }
    if contains_extension(&extension, &["pyc", "o", "obj", "class", "dsym"]) {
        return ResourceDisposition::Renewable;
    }
    ResourceDisposition::Keep
}

fn contains_extension(extension: &str, candidates: &[&str]) -> bool {
    candidates.contains(&extension)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, bytes: u64) -> ResourceNode {
        ResourceNode {
            id: format!("/tmp/{name}"),
            path: PathBuf::from(format!("/tmp/{name}")),
            name: name.to_string(),
            is_directory: false,
            byte_size: bytes,
            file_count: 1,
            modified: None,
            category: ResourceCategory::Other,
            disposition: ResourceDisposition::Keep,
            children: Vec::new(),
        }
    }

    #[test]
    fn squarified_placements_cover_the_plot_area() {
        let rect = TreemapRect::new(0.0, 0.0, 400.0, 240.0);
        let placed = place_squarified(&[node("a", 50), node("b", 30), node("c", 20)], rect);
        assert_eq!(placed.len(), 3);
        let area = placed
            .iter()
            .map(|item| item.rect.width * item.rect.height)
            .sum::<f32>();
        assert!((area - 96_000.0).abs() < 1.0);
        for item in placed {
            assert!(item.rect.width > 0.0);
            assert!(item.rect.height > 0.0);
            assert!(item.rect.x >= rect.x - 0.01);
            assert!(item.rect.x + item.rect.width <= rect.max_x() + 0.01);
            assert!(item.rect.y >= rect.y - 0.01);
            assert!(item.rect.max_y() <= rect.max_y() + 0.01);
        }
    }

    #[test]
    fn layout_children_aggregates_the_tail_without_losing_bytes() {
        let mut parent = node("parent", 0);
        parent.is_directory = true;
        parent.children = (1..=10)
            .map(|value| node(&format!("f{value}"), value))
            .collect();
        let total = parent
            .children
            .iter()
            .map(|child| child.byte_size)
            .sum::<u64>();
        let laid_out = layout_children(&parent, 6);
        assert_eq!(laid_out.len(), 6);
        assert_eq!(
            laid_out.iter().map(|child| child.byte_size).sum::<u64>(),
            total
        );
        assert!(laid_out.last().unwrap().name.starts_with("其他 "));
    }

    #[test]
    fn navigation_focus_and_back_preserve_the_hierarchy() {
        let child = ResourceNode {
            id: "/tmp/root/child".to_string(),
            children: vec![node("leaf", 4)],
            ..node("child", 4)
        };
        let mut root = node("root", 4);
        root.is_directory = true;
        root.children = vec![child];
        let mut navigation = TreemapNavigation::new(&root.id);
        let child = root.node("/tmp/root/child").unwrap();
        assert!(navigation.focus_node(child));
        assert_eq!(navigation.focus_id, "/tmp/root/child");
        assert_eq!(navigation.visible_depth(), 4);
        assert!(navigation.drill_up(&root));
        assert_eq!(navigation.focus_id, root.id);
    }
}
