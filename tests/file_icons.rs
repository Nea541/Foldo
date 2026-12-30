// Test the icon adapter without compiling the full GPUI application harness.
#[path = "../src/file_icons/model.rs"]
mod model;
#[cfg(windows)]
#[path = "../src/file_icons/shell.rs"]
mod shell;

#[cfg(windows)]
#[test]
fn windows_shell_returns_the_embedded_ico_and_rejects_generic_paper() {
    use std::path::Path;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    let generic = shell::generic_indices();
    let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/kite.ico");
    assert!(icon.is_file(), "missing ICO fixture: {}", icon.display());
    let source = model::source(&icon, false, "ico", None).unwrap();
    for side in [16, 32, 48] {
        let pixels = shell::load(&source, side, &generic)
            .unwrap_or_else(|| panic!("could not load {side}px icon from {}", icon.display()));
        assert_eq!(pixels.len(), (side * side * 4) as usize);
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
    }
    let unknown = model::Source::Association("kite_unregistered_test_file".into());
    assert!(shell::load(&unknown, 32, &generic).is_none());
    unsafe { CoUninitialize() };
}

#[cfg(feature = "gpui-preview")]
#[test]
fn full_color_file_artwork_renders_at_every_cache_size() {
    use gpui_kit::{DevicePixels, SvgRenderer, SvgSize, size};
    use std::{collections::HashSet, fs, path::Path, sync::Arc};

    let renderer = SvgRenderer::new(Arc::new(()));
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/file-icons");
    let mut small_icons = HashSet::new();
    for file in fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "svg") {
            continue;
        }
        let svg = renderer.parse_svg(&fs::read(&path).unwrap()).unwrap();
        for side in [32, 64, 128] {
            let bounds = size(DevicePixels(side), DevicePixels(side));
            let frame = renderer.render_parsed(&svg, SvgSize::Size(bounds)).unwrap();
            assert_eq!(frame.size(0), bounds);
            let pixels = frame.as_bytes(0).unwrap().as_chunks::<4>().0;
            assert!(pixels.iter().any(|p| p[3] == 0), "{path:?}");
            assert!(
                pixels.iter().any(|p| p[3] == 255 && p[0] != p[2]),
                "{path:?}"
            );
            if side == 32 {
                assert!(
                    small_icons.insert(frame.as_bytes(0).unwrap().to_vec()),
                    "{path:?}"
                );
            }
        }
    }
    assert_eq!(small_icons.len(), 23);
}
