//! One fixed-size slot for Explorer rows, search results and previews.
use std::path::Path;

use gpui_kit::*;

use crate::table::{FileIconKind, icon_color_for_kind, icon_kind_for_path};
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
    tint: Hsla,
    #[cfg(windows)]
    source: Option<model::Source>,
}

impl FileIcon {
    pub(crate) fn entry(entry: &FileEntry, size: f32, cx: &App) -> Self {
        let kind = FileIconKind::for_entry(entry);
        Self {
            kind,
            size,
            tint: icon_color_for_kind(kind, cx),
            #[cfg(windows)]
            source: model::source(
                &entry.path,
                entry.is_dir(),
                &entry.extension,
                entry.modified,
            ),
        }
    }

    pub(crate) fn path(path: &Path, is_dir: bool, size: f32, cx: &App) -> Self {
        let kind = icon_kind_for_path(path, is_dir);
        Self::with_kind(path, kind, size, cx)
    }

    pub(crate) fn with_kind(_path: &Path, kind: FileIconKind, size: f32, cx: &App) -> Self {
        Self {
            kind,
            size,
            tint: icon_color_for_kind(kind, cx),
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

    pub(crate) fn selected(mut self, selected: bool) -> Self {
        if selected {
            self.tint = rgb(0xffffff).into();
        }
        self
    }
}

impl RenderOnce for FileIcon {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        #[cfg(windows)]
        if let Some(source) = self.source
            && let Some(image) = windows::lookup(source, self.size, _window, _cx)
        {
            return img(image)
                .size(px(self.size))
                .flex_shrink_0()
                .object_fit(ObjectFit::Contain)
                .into_any_element();
        }
        svg()
            .data(self.kind.svg())
            .flex_shrink_0()
            .size(px(self.size))
            .text_color(self.tint)
            .into_any_element()
    }
}
