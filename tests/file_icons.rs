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
    let source = model::source(&icon, false, "ico", None).unwrap();
    for side in [16, 32, 48] {
        let pixels = shell::load(&source, side, &generic).expect("load Kite.ico");
        assert_eq!(pixels.len(), (side * side * 4) as usize);
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
    }
    let unknown = model::Source::Association("kite_unregistered_test_file".into());
    assert!(shell::load(&unknown, 32, &generic).is_none());
    unsafe { CoUninitialize() };
}
