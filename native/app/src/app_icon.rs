pub fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/app.png"))
        .expect("embedded application icon must be valid PNG")
}

#[cfg(windows)]
pub fn install_taskbar_icon(owner: isize) {
    use windows_sys::Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{ICON_BIG, LoadIconW, SendMessageW, WM_SETICON},
    };

    // The viewport's window icon sets ICON_SMALL. Use the shared EXE resource for ICON_BIG.
    const ICON_RESOURCE_ID: usize = 1;
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let icon = LoadIconW(module, ICON_RESOURCE_ID as *const u16);
        if !icon.is_null() {
            SendMessageW(owner as _, WM_SETICON, ICON_BIG as usize, icon as isize);
        }
    }
}
