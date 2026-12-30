//! Synchronous Windows Shell adapter. Caller must initialize COM on the worker thread.
use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    GdiFlush, SelectObject,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::{
    SHFILEINFOW, SHGFI_ICON, SHGFI_LINKOVERLAY, SHGFI_SMALLICON, SHGFI_SYSICONINDEX,
    SHGFI_USEFILEATTRIBUTES, SHGSI_SYSICONINDEX, SHGetFileInfoW, SHGetImageList,
    SHGetStockIconInfo, SHIL_EXTRALARGE, SHSTOCKICONID, SHSTOCKICONINFO, SIID_DOCASSOC,
    SIID_DOCNOASSOC, SIID_FOLDER,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DI_NORMAL, DrawIconEx, HICON, IMAGE_ICON, LR_LOADFROMFILE, LoadImageW,
};
use windows::core::{HSTRING, Owned, PCWSTR};

use super::model::{Source, recover_alpha};

fn stock_index(id: SHSTOCKICONID) -> Option<i32> {
    let mut info = SHSTOCKICONINFO {
        cbSize: size_of::<SHSTOCKICONINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHGetStockIconInfo(id, SHGSI_SYSICONINDEX, &mut info).ok()? };
    Some(info.iSysImageIndex)
}

pub(super) fn generic_indices() -> [Option<i32>; 3] {
    [SIID_DOCNOASSOC, SIID_DOCASSOC, SIID_FOLDER].map(stock_index)
}

pub(super) fn load(source: &Source, pixels: i32, generic: &[Option<i32>]) -> Option<Vec<u8>> {
    let mut flags = SHGFI_ICON | SHGFI_SYSICONINDEX;
    if pixels == 16 {
        flags |= SHGFI_SMALLICON;
    }
    let mut shortcut = false;
    let name = match source {
        Source::Association(extension) => {
            flags |= SHGFI_USEFILEATTRIBUTES;
            HSTRING::from(format!("file.{extension}"))
        }
        Source::Item(path, _) => {
            shortcut = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"));
            if shortcut {
                flags |= SHGFI_LINKOVERLAY;
            }
            // Win32 Shell handlers expect native separators, including for
            // paths assembled from a Windows root and a slash-delimited suffix.
            let native = std::path::absolute(path).ok()?;
            let name = HSTRING::from(native.as_os_str());
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ico"))
                && let Some(image) = load_ico(&name, pixels)
            {
                return Some(image);
            }
            name
        }
    };
    let mut info = SHFILEINFOW::default();
    // SHGFI_ICON returns a caller-owned HICON, unlike the shared system image list.
    unsafe {
        if SHGetFileInfoW(
            PCWSTR(name.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            flags,
        ) == 0
            || info.hIcon.is_invalid()
        {
            return None;
        }
        let icon = Owned::new(info.hIcon);
        if !shortcut && generic.contains(&Some(info.iIcon)) {
            return None;
        }
        if pixels > 32
            && !shortcut
            && let Ok(list) = SHGetImageList::<IImageList>(SHIL_EXTRALARGE as i32)
            && let Ok(large) = list.GetIcon(info.iIcon, ILD_TRANSPARENT.0)
        {
            let large = Owned::new(large);
            if let Some(image) = rasterize(*large, pixels) {
                return Some(image);
            }
        }
        rasterize(*icon, pixels)
    }
}

// Ask the ICO itself for the closest frame. Shell associations may return
// a generic placeholder even when the file contains a valid multi-size icon.
fn load_ico(name: &HSTRING, side: i32) -> Option<Vec<u8>> {
    // IMAGE_ICON without LR_SHARED returns a caller-owned HICON.
    let icon = unsafe {
        let handle = LoadImageW(
            None,
            PCWSTR(name.as_ptr()),
            IMAGE_ICON,
            side,
            side,
            LR_LOADFROMFILE,
        )
        .ok()?;
        Owned::new(HICON(handle.0))
    };
    rasterize(*icon, side)
}

fn rasterize(icon: HICON, side: i32) -> Option<Vec<u8>> {
    if !matches!(side, 16 | 32 | 48) {
        return None;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -2 * side, // top-down: black background followed by white
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let len = (side * side * 4) as usize;
    let mut bits = std::ptr::null_mut();
    // The 32-bit DIB has no stride padding. Restore its previous selection and
    // release the DC before accessing the pixels, while the bitmap is still alive.
    unsafe {
        let bitmap =
            Owned::new(CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?);
        if bits.is_null() {
            return None;
        }
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let previous = SelectObject(dc, (*bitmap).into());
        let bits = bits.cast::<u8>();
        bits.write_bytes(0, len);
        bits.add(len).write_bytes(255, len);
        let ok = !previous.is_invalid()
            && DrawIconEx(dc, 0, 0, icon, side, side, 0, None, DI_NORMAL).is_ok()
            && DrawIconEx(dc, 0, side, icon, side, side, 0, None, DI_NORMAL).is_ok();
        let flushed = GdiFlush().as_bool();
        if !previous.is_invalid() {
            SelectObject(dc, previous);
        }
        let _ = DeleteDC(dc);
        if !ok || !flushed {
            return None;
        }
        let (black, white) = std::slice::from_raw_parts_mut(bits, len * 2).split_at_mut(len);
        if !recover_alpha(black, white) {
            return None;
        }
        Some(black.to_vec())
    }
}
