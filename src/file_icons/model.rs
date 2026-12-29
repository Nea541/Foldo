use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) enum Source {
    Item(PathBuf, Option<SystemTime>),
    Association(String),
}

// Keep path-sensitive icons distinct. Look up ordinary associations with a
// synthetic name so scrolling a network share never probes individual files.
pub(super) fn source(
    path: &Path,
    directory: bool,
    extension: &str,
    modified: Option<SystemTime>,
) -> Option<Source> {
    let extension = if directory {
        String::new()
    } else {
        extension.to_ascii_lowercase()
    };
    let bytes = path.as_os_str().as_encoded_bytes();
    let local = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\');
    if directory
        || matches!(
            extension.as_str(),
            "exe" | "lnk" | "ico" | "cur" | "ani" | "url" | "scr" | "cpl" | "msc" | "appref-ms"
        )
    {
        return local.then(|| Source::Item(path.to_owned(), modified));
    }
    if extension.is_empty() || extension.len() > 48 || extension.contains(['/', '\\', ':', '\0']) {
        return None;
    }
    Some(Source::Association(extension))
}

// Reconstruct straight-alpha BGRA from two opaque backgrounds. This works
// for legacy AND masks as well as antialiased, premultiplied Windows icons.
pub(super) fn recover_alpha(black: &mut [u8], white: &[u8]) -> bool {
    let mut visible = false;
    for (b, w) in black
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(white.as_chunks::<4>().0)
    {
        let alpha = 255 - w[1].saturating_sub(b[1]);
        b[3] = alpha;
        if alpha > 0 {
            visible = true;
            for channel in &mut b[..3] {
                *channel = ((u16::from(*channel) * 255 + u16::from(alpha) / 2) / u16::from(alpha))
                    .min(255) as u8;
            }
        }
    }
    visible
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_preserve_identity_and_share_associations() {
        let key = |path: &str, ext| source(Path::new(path), false, ext, None);
        assert_eq!(key("C:/a.PDF", "PDF"), key("D:/b.pdf", "pdf"));
        for ext in ["exe", "lnk", "ico", "url", "cur"] {
            assert_ne!(key("C:/one", ext), key("C:/two", ext));
        }
        let path = Path::new("C:/work/item.exe");
        assert_ne!(
            source(path, false, "exe", Some(SystemTime::UNIX_EPOCH)),
            source(path, false, "exe", None)
        );
        assert_ne!(
            source(Path::new("C:/one"), true, "", None),
            source(Path::new("C:/two"), true, "", None)
        );
    }

    #[test]
    fn remote_and_virtual_items_do_not_trigger_path_lookups() {
        for path in [
            r"\\server\share\name",
            "shell:device",
            "::{wpd}",
            "relative",
        ] {
            assert!(source(Path::new(path), true, "", None).is_none());
            assert!(source(Path::new(path), false, "lnk", None).is_none());
            assert_eq!(
                source(Path::new(path), false, "PNG", None),
                Some(Source::Association("png".into()))
            );
        }
    }

    #[test]
    fn masks_and_antialiased_edges_keep_their_original_color() {
        let mut black = [0, 0, 0, 255, 10, 20, 30, 0, 128, 64, 0, 255];
        assert!(recover_alpha(
            &mut black,
            &[255, 255, 255, 255, 10, 20, 30, 0, 255, 191, 127, 255]
        ));
        assert_eq!(black, [0, 0, 0, 0, 10, 20, 30, 255, 255, 128, 0, 128]);
        assert!(!recover_alpha(&mut [0; 4], &[255; 4]));
    }
}
