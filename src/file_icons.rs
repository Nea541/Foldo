//! One fixed-size slot for Explorer rows, search results and previews.
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use gpui_kit::*;

use crate::table::{FileIconKind, icon_kind_for_path};
use crate::windows_capability_ui::FileEntry;

#[cfg(windows)]
mod model;
#[cfg(windows)]
mod shell;
#[cfg(windows)]
mod windows;

#[derive(Clone, IntoElement)]
pub(crate) struct FileIcon {
    kind: FileIconKind,
    size: f32,
    #[cfg(windows)]
    source: Option<model::Source>,
}

impl FileIcon {
    pub(crate) fn entry(entry: &FileEntry, size: f32) -> Self {
        let kind = FileIconKind::for_entry(entry);
        Self {
            kind,
            size,
            #[cfg(windows)]
            source: model::source(
                &entry.path,
                entry.is_dir(),
                &entry.extension,
                entry.modified,
            ),
        }
    }

    pub(crate) fn path(path: &Path, is_dir: bool, size: f32) -> Self {
        let kind = icon_kind_for_path(path, is_dir);
        Self::with_kind(path, kind, size)
    }

    pub(crate) fn with_kind(_path: &Path, kind: FileIconKind, size: f32) -> Self {
        Self {
            kind,
            size,
            #[cfg(windows)]
            source: model::source(
                _path,
                kind == FileIconKind::Folder,
                _path
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default(),
                None,
            ),
        }
    }
}

// GPUI's svg() element applies a monochrome mask. Keep full-color artwork in
// the same image pipeline as Shell icons and share the raster across all rows.
#[derive(Default)]
struct CategoryIcons(HashMap<(FileIconKind, i32), Arc<RenderImage>>);

impl Global for CategoryIcons {}

fn category_image(
    kind: FileIconKind,
    physical_size: f32,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let side = if physical_size <= 32. {
        32
    } else if physical_size <= 64. {
        64
    } else {
        128
    };
    let key = (kind, side);
    if let Some(image) = cx
        .try_global::<CategoryIcons>()
        .and_then(|cache| cache.0.get(&key))
    {
        return Some(image.clone());
    }
    let renderer = cx.svg_renderer();
    let artwork = renderer.parse_svg(kind.svg()).ok()?;
    let image = renderer
        .render_parsed(
            &artwork,
            SvgSize::Size(size(DevicePixels(side), DevicePixels(side))),
        )
        .ok()?;
    cx.default_global::<CategoryIcons>()
        .0
        .insert(key, image.clone());
    Some(image)
}

impl RenderOnce for FileIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        #[cfg(windows)]
        let native = self
            .source
            .and_then(|source| windows::lookup(source, self.size, window, cx));
        #[cfg(not(windows))]
        let native = None;
        let side = px(self.size);
        if let Some(image) =
            native.or_else(|| category_image(self.kind, self.size * window.scale_factor(), cx))
        {
            return img(image)
                .size(side)
                .flex_shrink_0()
                .object_fit(ObjectFit::Contain)
                .into_any_element();
        }
        // Preserve the slot even if an embedded asset cannot be decoded.
        div().size(side).flex_shrink_0().into_any_element()
    }
}
