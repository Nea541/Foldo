//! Toolbar glyphs tuned to Kite's macOS-inspired GPUI visual language.
//!
//! GPUI's stock Lucide panel icons use open/close chevrons and sharp polygonal
//! trays. These local assets keep the same controls legible across macOS and
//! Windows while using the rounded geometry, optical weight, and state
//! language of modern macOS toolbar symbols.

use gpui_kit::component::Icon;

const GIT_BRANCH_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/git-branch.svg");
const DOCUMENT_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/document.svg");
const AGENT_SPARKLES_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/agent-sparkles.svg");
const OPEN_FOLDER_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/open-folder.svg");
const STAR_PLUS_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/star-plus.svg");
const STAR_MINUS_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/star-minus.svg");
const SLIDERS_HORIZONTAL_SVG: &[u8] =
    include_bytes!("../assets/toolbar-icons/sliders-horizontal.svg");
const GRID_2X2_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/grid-2x2.svg");
const SIDEBAR_LEFT_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/sidebar-left.svg");
const SIDEBAR_RIGHT_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/sidebar-right.svg");
const VERTICAL_SPLIT_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/vertical-split.svg");
const VERTICAL_SPLIT_ACTIVE_SVG: &[u8] =
    include_bytes!("../assets/toolbar-icons/vertical-split-active.svg");
const TRAY_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/tray.svg");
const TRAY_FULL_SVG: &[u8] = include_bytes!("../assets/toolbar-icons/tray-full.svg");

pub(crate) fn git_branch() -> Icon {
    Icon::default().data(GIT_BRANCH_SVG)
}

pub(crate) fn document() -> Icon {
    Icon::default().data(DOCUMENT_SVG)
}

pub(crate) fn agent_sparkles() -> Icon {
    Icon::default().data(AGENT_SPARKLES_SVG)
}

pub(crate) fn open_folder() -> Icon {
    Icon::default().data(OPEN_FOLDER_SVG)
}

pub(crate) fn favorite(active: bool) -> Icon {
    Icon::default().data(if active {
        STAR_MINUS_SVG
    } else {
        STAR_PLUS_SVG
    })
}

pub(crate) fn sliders_horizontal() -> Icon {
    Icon::default().data(SLIDERS_HORIZONTAL_SVG)
}

pub(crate) fn grid_2x2() -> Icon {
    Icon::default().data(GRID_2X2_SVG)
}

pub(crate) fn sidebar_left() -> Icon {
    Icon::default().data(SIDEBAR_LEFT_SVG)
}

pub(crate) fn sidebar_right() -> Icon {
    Icon::default().data(SIDEBAR_RIGHT_SVG)
}

pub(crate) fn vertical_split(active: bool) -> Icon {
    Icon::default().data(if active {
        VERTICAL_SPLIT_ACTIVE_SVG
    } else {
        VERTICAL_SPLIT_SVG
    })
}

pub(crate) fn tray(full: bool) -> Icon {
    Icon::default().data(if full { TRAY_FULL_SVG } else { TRAY_SVG })
}
