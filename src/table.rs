use std::path::Path;
use std::sync::Arc;

use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableState};
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;

use crate::context_menu::{ContextMenuCapabilities, ContextMenuTarget, render_context_menu};
use crate::file_icons::FileIcon;
use crate::windows_capability_ui as ui_preferences;
use crate::windows_capability_ui::{
    FileEntry, FileVcsStatus as VcsStatus, SortKey, SortSpec, sort_entries_if_needed, worse_status,
};
use crate::windows_capability_ui::{VcsStatusSnapshot, apply_vcs_statuses};
use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;

pub struct FileTableDelegate {
    entries: Arc<Vec<FileEntry>>,
    sort: SortSpec,
    working_directory: std::path::PathBuf,
    loading: bool,
    can_paste: bool,
    git_available: bool,
    svn_available: bool,
    agent_available: bool,
    active_query: Option<String>,
    vcs_revision: u64,
}

impl FileTableDelegate {
    pub fn new(
        entries: impl Into<Arc<Vec<FileEntry>>>,
        sort: SortSpec,
        working_directory: std::path::PathBuf,
    ) -> Self {
        Self {
            entries: entries.into(),
            sort,
            working_directory,
            loading: false,
            can_paste: false,
            git_available: false,
            svn_available: false,
            agent_available: false,
            active_query: None,
            vcs_revision: 0,
        }
    }

    pub fn entries(&self) -> &[FileEntry] {
        self.entries.as_slice()
    }

    pub fn entry(&self, index: usize) -> Option<&FileEntry> {
        self.entries.get(index)
    }

    pub fn replace_entries(
        &mut self,
        entries: impl Into<Arc<Vec<FileEntry>>>,
        query: Option<String>,
    ) {
        self.replace_entries_inner(entries, query);
        sort_entries_if_needed(Arc::make_mut(&mut self.entries).as_mut_slice(), self.sort);
    }

    /// Replaces entries that were already sorted by `loaded_sort`. Avoids an O(n) sort-key scan
    /// when the table sort did not change while the background load was in flight.
    pub fn replace_entries_sorted(
        &mut self,
        entries: impl Into<Arc<Vec<FileEntry>>>,
        loaded_sort: SortSpec,
        query: Option<String>,
    ) {
        self.replace_entries_inner(entries, query);
        if self.sort != loaded_sort {
            sort_entries_if_needed(Arc::make_mut(&mut self.entries).as_mut_slice(), self.sort);
        }
    }

    fn replace_entries_inner(
        &mut self,
        entries: impl Into<Arc<Vec<FileEntry>>>,
        query: Option<String>,
    ) {
        self.entries = entries.into();
        self.active_query = query;
        self.loading = false;
        self.git_available = false;
        self.svn_available = false;
        self.vcs_revision = 0;
    }

    pub fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
    }

    pub fn set_can_paste(&mut self, can_paste: bool) {
        self.can_paste = can_paste;
    }

    pub fn set_agent_available(&mut self, available: bool) {
        self.agent_available = available;
    }

    pub fn set_working_directory(&mut self, working_directory: std::path::PathBuf) {
        self.working_directory = working_directory;
    }

    pub fn git_available(&self) -> bool {
        self.git_available
    }

    pub fn svn_available(&self) -> bool {
        self.svn_available
    }

    pub fn set_vcs_state(&mut self, revision: u64, git_available: bool, svn_available: bool) {
        self.vcs_revision = revision;
        self.git_available = git_available;
        self.svn_available = svn_available;
    }

    pub fn apply_vcs_statuses(
        &mut self,
        view_root: &std::path::Path,
        snapshot: &VcsStatusSnapshot,
    ) {
        if snapshot.revision() != 0 && snapshot.revision() == self.vcs_revision {
            return;
        }
        self.git_available = snapshot.git_available();
        self.svn_available = snapshot.svn_available();
        self.vcs_revision = snapshot.revision();
        let entries = Arc::make_mut(&mut self.entries);
        apply_vcs_statuses(entries.as_mut_slice(), view_root, snapshot);
        sort_entries_if_needed(entries.as_mut_slice(), self.sort);
    }

    pub fn directory_context_menu_target(&self) -> ContextMenuTarget {
        let title = if crate::shell_fs::is_shell_namespace_path(&self.working_directory) {
            crate::shell_fs::display_name(&self.working_directory)
        } else {
            self.working_directory
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        }
        .unwrap_or_else(|| self.working_directory.display().to_string());
        let capabilities = ContextMenuCapabilities::for_path(
            &self.working_directory,
            self.loading,
            self.can_paste,
            self.git_available,
            self.svn_available,
        );
        let surface = if self.active_query.is_some() {
            kite_core::context_menu_model::ContextSurface::SearchResults
        } else {
            kite_core::context_menu_model::ContextSurface::Background
        };
        ContextMenuTarget::directory(self.working_directory.clone(), title, capabilities)
            .with_agent_available(self.agent_available)
            .with_surface(surface)
    }

    pub fn clear_entries(&mut self) {
        Arc::make_mut(&mut self.entries).clear();
        self.active_query = None;
    }

    pub fn sort_spec(&self) -> SortSpec {
        self.sort
    }

    fn set_sort(&mut self, key: SortKey, ascending: bool) {
        self.sort = SortSpec { key, ascending };
        sort_entries_if_needed(Arc::make_mut(&mut self.entries).as_mut_slice(), self.sort);
    }
}

impl TableDelegate for FileTableDelegate {
    fn columns_count(&self, _: &App) -> usize {
        4
    }

    fn rows_count(&self, _: &App) -> usize {
        self.entries.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        let initial_sort = |key: SortKey| -> ColumnSort {
            if self.sort.key == key {
                if self.sort.ascending {
                    ColumnSort::Ascending
                } else {
                    ColumnSort::Descending
                }
            } else {
                ColumnSort::Default
            }
        };
        match col_ix {
            0 => Column::new("name", "名称")
                .width(px(320.))
                .min_width(px(200.))
                .fixed_left()
                .sortable()
                .sort(initial_sort(SortKey::Name)),
            1 => Column::new("modified", "修改日期")
                .width(px(140.))
                .min_width(px(120.))
                .sortable()
                .sort(initial_sort(SortKey::Modified)),
            2 => Column::new("kind", "类型")
                .width(px(120.))
                .min_width(px(100.))
                .sortable()
                .sort(initial_sort(SortKey::Kind)),
            3 => Column::new("size", "大小")
                .width(px(90.))
                .min_width(px(76.))
                .text_right()
                .sortable()
                .sort(initial_sort(SortKey::Size)),
            _ => Column::new("unknown", ""),
        }
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        let key = match col_ix {
            0 => SortKey::Name,
            1 => SortKey::Modified,
            2 => SortKey::Kind,
            3 => SortKey::Size,
            _ => return,
        };
        match sort {
            ColumnSort::Ascending => self.set_sort(key, true),
            ColumnSort::Descending => self.set_sort(key, false),
            ColumnSort::Default => self.set_sort(SortKey::Name, true),
        }
        if let Err(error) = ui_preferences::save_default_column_sort(self.sort) {
            eprintln!("failed to persist sort order: {error}");
        }
        cx.notify();
    }

    fn context_menu(
        &mut self,
        row_ix: usize,
        menu: PopupMenu,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        let Some(entry) = self.entries.get(row_ix) else {
            return menu;
        };
        let capabilities = ContextMenuCapabilities::for_path(
            &entry.path,
            self.loading,
            self.can_paste,
            self.git_available,
            self.svn_available,
        );
        let target = ContextMenuTarget::entry(
            entry.path.clone(),
            entry.name.clone(),
            entry.is_dir(),
            self.working_directory.clone(),
            capabilities,
        )
        .with_agent_available(self.agent_available)
        .with_surface(if self.active_query.is_some() {
            kite_core::context_menu_model::ContextSurface::SearchResults
        } else {
            kite_core::context_menu_model::ContextSurface::BrowserList
        });
        let action_context = cx.entity().read(cx).focus_handle(cx);
        render_context_menu(menu, &target, action_context, window, cx)
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(entry) = self.entries.get(row_ix) else {
            return div();
        };

        let base = div()
            .w_full()
            .h_full()
            .min_w_0()
            .flex()
            .items_center()
            .overflow_hidden();

        match col_ix {
            0 => {
                let icon_status = worse_status(entry.git_status, entry.svn_status);
                let icon_status_is_svn = match (entry.git_status, entry.svn_status) {
                    (Some(git), Some(svn)) => svn.rank() > git.rank(),
                    (None, Some(_)) => true,
                    _ => false,
                };
                base.child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .items_center()
                        .child(
                            h_flex()
                                .relative()
                                .size(px(26.))
                                .flex_shrink_0()
                                .items_center()
                                .justify_center()
                                .child(FileIcon::entry(entry, 22., cx))
                                .when_some(icon_status, |this, status| {
                                    this.child(vcs_icon_badge(status, icon_status_is_svn, cx))
                                }),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_sm()
                                .child(entry.name.clone()),
                        ),
                )
            }
            1 => base.child(
                div()
                    .truncate()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(entry.modified_label()),
            ),
            2 => base.child(
                div()
                    .truncate()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(entry.type_label()),
            ),
            3 => base.child(
                div()
                    .w_full()
                    .truncate()
                    .text_sm()
                    .text_right()
                    .text_color(cx.theme().muted_foreground)
                    .child(entry.size_label()),
            ),
            _ => base,
        }
    }

    fn cell_text(&self, row_ix: usize, col_ix: usize, _: &App) -> String {
        let Some(entry) = self.entries.get(row_ix) else {
            return String::new();
        };
        match col_ix {
            0 => entry.name.clone(),
            1 => entry.modified_label(),
            2 => entry.type_label(),
            3 => entry.size_label(),
            _ => String::new(),
        }
    }

    fn loading(&self, _: &App) -> bool {
        self.loading
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let (icon, title, detail) = if let Some(query) = &self.active_query {
            (
                Icon::new(IconName::Search),
                format!("没有匹配“{query}”的项目"),
                "尝试更短的关键词，或按 Esc 返回目录。",
            )
        } else {
            (
                Icon::new(FileIconKind::Folder),
                "此文件夹为空".to_string(),
                "右键可新建文件或文件夹。",
            )
        };

        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .text_center()
            .child(
                icon.size_10()
                    .text_color(cx.theme().muted_foreground.opacity(0.55)),
            )
            .child(div().text_sm().font_medium().child(title))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(detail),
            )
    }
}

const FOLDER_ICON: &[u8] = include_bytes!("../assets/file-icons/folder.svg");
const GENERIC_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file.svg");
const IMAGE_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-image.svg");
const AUDIO_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-audio.svg");
const VIDEO_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-video.svg");
const ARCHIVE_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-archive.svg");
const CODE_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-code.svg");
const TEXT_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-text.svg");
const PDF_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-pdf.svg");
const DOCUMENT_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-document.svg");
const SPREADSHEET_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-spreadsheet.svg");
const PRESENTATION_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-presentation.svg");
const MARKDOWN_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-markdown.svg");
const MINDMAP_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-mindmap.svg");
const EXECUTABLE_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-executable.svg");
const SHORTCUT_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-shortcut.svg");
const CONFIG_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-config.svg");
const FONT_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-font.svg");
const DATABASE_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-database.svg");
const DESIGN_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-design.svg");
const THREE_D_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-3d.svg");
const DISK_IMAGE_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-disk-image.svg");
const CERTIFICATE_FILE_ICON: &[u8] = include_bytes!("../assets/file-icons/file-certificate.svg");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileIconKind {
    Folder,
    GenericFile,
    Image,
    Audio,
    Video,
    Archive,
    Code,
    Text,
    Pdf,
    Document,
    Spreadsheet,
    Presentation,
    Markdown,
    Mindmap,
    Executable,
    Shortcut,
    Config,
    Font,
    Database,
    Design,
    ThreeD,
    DiskImage,
    Certificate,
}

impl FileIconKind {
    pub(crate) fn for_entry(entry: &FileEntry) -> Self {
        if entry.is_dir() {
            Self::Folder
        } else {
            Self::for_file(&entry.path, &entry.extension)
        }
    }

    fn for_file(path: &Path, extension: &str) -> Self {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if name.starts_with('.') || extension.is_empty() {
            let name = name.to_ascii_lowercase();
            match name.as_str() {
                ".gitignore" | ".gitattributes" | ".gitmodules" | ".editorconfig" | ".npmrc"
                | ".dockerignore" | ".env" | ".prettierrc" | ".eslintrc" => return Self::Config,
                "makefile" | "dockerfile" | "rakefile" | "justfile" | "jenkinsfile" => {
                    return Self::Code;
                }
                "license" | "copying" | "changelog" | "authors" => return Self::Text,
                _ => {}
            }
            if name.starts_with(".env.") {
                return Self::Config;
            }
        }
        Self::for_extension(extension)
    }

    fn for_extension(extension: &str) -> Self {
        match extension {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "avif" | "heic"
            | "tif" | "tiff" | "raw" | "cr2" | "cr3" | "nef" | "arw" | "dng" => Self::Image,
            "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "opus" | "wma" | "ape" | "aiff"
            | "aif" | "alac" | "mid" | "midi" => Self::Audio,
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "m4v" | "wmv" | "flv" | "mpeg" | "mpg"
            | "3gp" | "m2ts" | "vob" | "ogv" => Self::Video,
            "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" | "zst" | "tgz" | "apk" | "aab"
            | "hap" | "hsp" | "ipa" | "bz" | "z" | "zstd" | "tbz" | "tbz2" | "txz" | "cab"
            | "jar" | "war" | "ear" | "nupkg" | "vsix" | "xpi" | "crx" | "whl" => Self::Archive,
            "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "mjs" | "cjs" | "mts" | "cts" | "html"
            | "css" | "scss" | "sass" | "less" | "c" | "cpp" | "cc" | "h" | "hpp" | "cs"
            | "java" | "go" | "kt" | "sh" | "bash" | "zsh" | "ps1" | "bat" | "cmd" | "swift"
            | "rb" | "php" | "lua" | "r" | "dart" | "vue" | "svelte" | "xml" => Self::Code,
            "lock" | "json5" | "json" | "jsonc" | "toml" | "yaml" | "yml" | "ini" | "cfg"
            | "conf" | "env" | "properties" | "plist" | "prefs" | "reg" => Self::Config,
            "pdf" => Self::Pdf,
            "doc" | "docx" | "odt" | "rtf" | "pages" | "wps" | "epub" | "mobi" | "azw3" => {
                Self::Document
            }
            "xls" | "xlsx" | "xlsm" | "xlsb" | "ods" | "numbers" | "csv" | "tsv" | "gnumeric" => {
                Self::Spreadsheet
            }
            "ppt" | "pptx" | "pps" | "ppsx" | "odp" | "key" | "show" => Self::Presentation,
            "md" | "markdown" | "mdx" | "mdown" | "mkd" => Self::Markdown,
            "xmind" | "mm" | "freemind" | "opml" | "opmlm" | "mmp" | "xmindzen" => Self::Mindmap,
            "exe" | "msi" | "dll" | "so" | "dylib" | "bin" | "pkg" | "appimage" | "deb" | "rpm"
            | "app" | "com" | "msix" | "appx" | "msixbundle" | "appxbundle" => Self::Executable,
            "lnk" | "url" | "appref-ms" | "webloc" | "desktop" => Self::Shortcut,
            "ttf" | "otf" | "ttc" | "woff" | "woff2" | "eot" | "fon" | "pfb" | "pfa" => Self::Font,
            "db" | "db3" | "sqlite" | "sqlite3" | "mdb" | "accdb" | "dbf" | "realm" | "sql" => {
                Self::Database
            }
            "psd" | "psb" | "ai" | "eps" | "sketch" | "fig" | "xd" | "indd" | "idml"
            | "afdesign" | "afphoto" | "procreate" | "cdr" => Self::Design,
            "obj" | "fbx" | "stl" | "glb" | "gltf" | "blend" | "dae" | "3ds" | "ply" | "usd"
            | "usdz" | "3mf" => Self::ThreeD,
            "iso" | "img" | "dmg" | "vhd" | "vhdx" | "vmdk" | "qcow2" | "toast" | "vdi" => {
                Self::DiskImage
            }
            "pem" | "crt" | "cer" | "der" | "p12" | "pfx" | "gpg" | "pgp" | "asc" | "kdbx"
            | "jks" | "keystore" => Self::Certificate,
            "txt" | "log" | "tex" | "rst" | "adoc" | "nfo" | "sub" | "srt" | "vtt" | "ass"
            | "ssa" => Self::Text,
            _ => Self::GenericFile,
        }
    }

    pub(crate) fn svg(self) -> &'static [u8] {
        match self {
            Self::Folder => FOLDER_ICON,
            Self::GenericFile => GENERIC_FILE_ICON,
            Self::Image => IMAGE_FILE_ICON,
            Self::Audio => AUDIO_FILE_ICON,
            Self::Video => VIDEO_FILE_ICON,
            Self::Archive => ARCHIVE_FILE_ICON,
            Self::Code => CODE_FILE_ICON,
            Self::Text => TEXT_FILE_ICON,
            Self::Pdf => PDF_FILE_ICON,
            Self::Document => DOCUMENT_FILE_ICON,
            Self::Spreadsheet => SPREADSHEET_FILE_ICON,
            Self::Presentation => PRESENTATION_FILE_ICON,
            Self::Markdown => MARKDOWN_FILE_ICON,
            Self::Mindmap => MINDMAP_FILE_ICON,
            Self::Executable => EXECUTABLE_FILE_ICON,
            Self::Shortcut => SHORTCUT_FILE_ICON,
            Self::Config => CONFIG_FILE_ICON,
            Self::Font => FONT_FILE_ICON,
            Self::Database => DATABASE_FILE_ICON,
            Self::Design => DESIGN_FILE_ICON,
            Self::ThreeD => THREE_D_FILE_ICON,
            Self::DiskImage => DISK_IMAGE_FILE_ICON,
            Self::Certificate => CERTIFICATE_FILE_ICON,
        }
    }
}

impl From<FileIconKind> for Icon {
    fn from(kind: FileIconKind) -> Self {
        Icon::default().data(kind.svg())
    }
}

pub(crate) fn icon_kind_for_path(path: &Path, is_dir: bool) -> FileIconKind {
    if is_dir {
        return FileIconKind::Folder;
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    FileIconKind::for_file(path, &extension)
}

pub(crate) fn folder_icon_color(cx: &App) -> Hsla {
    crate::gpui_theme::folder_icon_color(cx)
}

pub(crate) fn icon_color_for_kind(kind: FileIconKind, cx: &App) -> Hsla {
    if kind == FileIconKind::GenericFile {
        return cx.theme().muted_foreground;
    }
    if cx.theme().mode.is_dark() {
        match kind {
            FileIconKind::Folder => folder_icon_color(cx),
            FileIconKind::Image => rgb(0x64b5ff).into(),
            FileIconKind::Audio => rgb(0xd78cff).into(),
            FileIconKind::Video => rgb(0xff8791).into(),
            FileIconKind::Archive => rgb(0xf1a85b).into(),
            FileIconKind::Code => rgb(0x67d391).into(),
            FileIconKind::Text => rgb(0xa3aebe).into(),
            FileIconKind::Pdf => rgb(0xff7a7f).into(),
            FileIconKind::Document => rgb(0x70b4ff).into(),
            FileIconKind::Spreadsheet => rgb(0x69d89a).into(),
            FileIconKind::Presentation => rgb(0xffb25f).into(),
            FileIconKind::Markdown => rgb(0xb49aff).into(),
            FileIconKind::Mindmap => rgb(0x50c8e8).into(),
            FileIconKind::Executable => rgb(0xc59bff).into(),
            FileIconKind::Shortcut => rgb(0x85baff).into(),
            FileIconKind::Config => rgb(0x8ea7c7).into(),
            FileIconKind::Font => rgb(0xf28ad0).into(),
            FileIconKind::Database => rgb(0x52c7d6).into(),
            FileIconKind::Design => rgb(0xf27aa8).into(),
            FileIconKind::ThreeD => rgb(0x9b9cff).into(),
            FileIconKind::DiskImage => rgb(0x78a9e8).into(),
            FileIconKind::Certificate => rgb(0x6bd6ad).into(),
            FileIconKind::GenericFile => unreachable!(),
        }
    } else {
        match kind {
            FileIconKind::Folder => folder_icon_color(cx),
            FileIconKind::Image => rgb(0x2563eb).into(),
            FileIconKind::Audio => rgb(0x9333ea).into(),
            FileIconKind::Video => rgb(0xe11d48).into(),
            FileIconKind::Archive => rgb(0xb45309).into(),
            FileIconKind::Code => rgb(0x15803d).into(),
            FileIconKind::Text => rgb(0x64748b).into(),
            FileIconKind::Pdf => rgb(0xd9303e).into(),
            FileIconKind::Document => rgb(0x3b82f6).into(),
            FileIconKind::Spreadsheet => rgb(0x0f8a5f).into(),
            FileIconKind::Presentation => rgb(0xc76a13).into(),
            FileIconKind::Markdown => rgb(0x6d4ae0).into(),
            FileIconKind::Mindmap => rgb(0x0891b2).into(),
            FileIconKind::Executable => rgb(0x7c3aed).into(),
            FileIconKind::Shortcut => rgb(0x326ad1).into(),
            FileIconKind::Config => rgb(0x4f6b8a).into(),
            FileIconKind::Font => rgb(0xb83b93).into(),
            FileIconKind::Database => rgb(0x0b7a8c).into(),
            FileIconKind::Design => rgb(0xb83c72).into(),
            FileIconKind::ThreeD => rgb(0x4f46e5).into(),
            FileIconKind::DiskImage => rgb(0x3b6ea8).into(),
            FileIconKind::Certificate => rgb(0x1f8a70).into(),
            FileIconKind::GenericFile => unreachable!(),
        }
    }
}

pub(crate) fn vcs_icon_badge(status: VcsStatus, is_svn: bool, cx: &App) -> AnyElement {
    let color = vcs_status_color(status);
    let base = div()
        .absolute()
        .right(px(-2.))
        .bottom(px(-2.))
        .flex()
        .items_center()
        .justify_center()
        .size(px(12.))
        .bg(cx.theme().background)
        .border_1()
        .border_color(color)
        .text_size(px(8.))
        .font_medium()
        .text_color(color);
    let badge = if is_svn {
        base.rounded_sm()
    } else {
        base.rounded_full()
    };
    badge.child(status.code()).into_any_element()
}
pub(crate) fn vcs_status_color(status: VcsStatus) -> Hsla {
    match status {
        VcsStatus::Modified | VcsStatus::PropertyModified => rgb(0xe5a84b).into(),
        VcsStatus::Added | VcsStatus::Renamed => rgb(0x55b978).into(),
        VcsStatus::Deleted | VcsStatus::Conflicted | VcsStatus::Missing => rgb(0xef6b73).into(),
        VcsStatus::Untracked => rgb(0x4cc9c0).into(),
        VcsStatus::Ignored | VcsStatus::External => rgb(0x8a96a8).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{FileIconKind, FileTableDelegate};
    use crate::windows_capability_ui::SortSpec;
    use std::path::{Path, PathBuf};

    #[test]
    fn column_icon_kinds_distinguish_common_file_types() {
        assert_eq!(FileIconKind::for_extension("jpg"), FileIconKind::Image);
        assert_eq!(FileIconKind::for_extension("flac"), FileIconKind::Audio);
        assert_eq!(FileIconKind::for_extension("mp4"), FileIconKind::Video);
        assert_eq!(FileIconKind::for_extension("hap"), FileIconKind::Archive);
        assert_eq!(FileIconKind::for_extension("rs"), FileIconKind::Code);
        assert_eq!(FileIconKind::for_extension("json"), FileIconKind::Config);
        assert_eq!(FileIconKind::for_extension("md"), FileIconKind::Markdown);
        assert_eq!(FileIconKind::for_extension("pdf"), FileIconKind::Pdf);
        assert_eq!(FileIconKind::for_extension("docx"), FileIconKind::Document);
        assert_eq!(
            FileIconKind::for_extension("xlsx"),
            FileIconKind::Spreadsheet
        );
        assert_eq!(
            FileIconKind::for_extension("pptx"),
            FileIconKind::Presentation
        );
        assert_eq!(FileIconKind::for_extension("xmind"), FileIconKind::Mindmap);
        assert_eq!(FileIconKind::for_extension("exe"), FileIconKind::Executable);
        assert_eq!(FileIconKind::for_extension("woff2"), FileIconKind::Font);
        assert_eq!(
            FileIconKind::for_extension("sqlite3"),
            FileIconKind::Database
        );
        assert_eq!(FileIconKind::for_extension("sketch"), FileIconKind::Design);
        assert_eq!(FileIconKind::for_extension("glb"), FileIconKind::ThreeD);
        assert_eq!(FileIconKind::for_extension("iso"), FileIconKind::DiskImage);
        assert_eq!(
            FileIconKind::for_extension("pem"),
            FileIconKind::Certificate
        );
        assert_eq!(FileIconKind::for_extension(""), FileIconKind::GenericFile);
    }

    #[test]
    fn path_icon_kinds_match_entry_icons() {
        assert_eq!(
            super::icon_kind_for_path(Path::new("/repo/docs"), true),
            FileIconKind::Folder
        );
        assert_eq!(
            super::icon_kind_for_path(Path::new("/repo/photo.PNG"), false),
            FileIconKind::Image
        );
        assert_eq!(
            super::icon_kind_for_path(Path::new("/repo/main.rs"), false),
            FileIconKind::Code
        );
        assert_eq!(
            super::icon_kind_for_path(Path::new("/repo/README"), false),
            FileIconKind::GenericFile
        );
    }

    #[test]
    fn special_names_keep_their_file_meaning() {
        for (name, kind) in [
            (".gitignore", FileIconKind::Config),
            (".env.local", FileIconKind::Config),
            ("Dockerfile", FileIconKind::Code),
            ("Makefile", FileIconKind::Code),
            ("LICENSE", FileIconKind::Text),
            ("APP.MSIX", FileIconKind::Executable),
            ("Kite.LNK", FileIconKind::Shortcut),
        ] {
            assert_eq!(super::icon_kind_for_path(Path::new(name), false), kind);
            assert_eq!(
                super::icon_kind_for_path(Path::new(name), true),
                FileIconKind::Folder
            );
        }
    }

    #[test]
    fn column_icon_kinds_use_distinct_artwork() {
        let kinds = [
            FileIconKind::Folder,
            FileIconKind::GenericFile,
            FileIconKind::Image,
            FileIconKind::Audio,
            FileIconKind::Video,
            FileIconKind::Archive,
            FileIconKind::Code,
            FileIconKind::Text,
            FileIconKind::Pdf,
            FileIconKind::Document,
            FileIconKind::Spreadsheet,
            FileIconKind::Presentation,
            FileIconKind::Markdown,
            FileIconKind::Mindmap,
            FileIconKind::Executable,
            FileIconKind::Shortcut,
            FileIconKind::Config,
            FileIconKind::Font,
            FileIconKind::Database,
            FileIconKind::Design,
            FileIconKind::ThreeD,
            FileIconKind::DiskImage,
            FileIconKind::Certificate,
        ];

        for (index, left) in kinds.iter().enumerate() {
            for right in &kinds[index + 1..] {
                assert_ne!(left.svg(), right.svg());
            }
        }
    }

    #[test]
    fn directory_context_menu_target_uses_the_view_directory() {
        let root = PathBuf::from("C:/repo/src");
        let mut delegate = FileTableDelegate::new(Vec::new(), SortSpec::default(), root.clone());
        delegate.set_can_paste(true);

        let target = delegate.directory_context_menu_target();

        assert_eq!(target.path, root);
        assert_eq!(target.working_directory, target.path);
        assert!(target.is_dir);
        assert!(target.can_paste);
        assert!(target.supports_transfer_ops);
        assert!(target.supports_cut);
        assert!(target.supports_rename);
        assert!(target.supports_delete);
        assert!(target.supports_favorite);
        assert!(target.paths.is_empty());
        assert!(target.container_is_primary_target);
    }
}
