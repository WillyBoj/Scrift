//! The version from the Microsoft Store. It is the same program as the one
//! on GitHub, put in a Store package, so it finds out when it runs whether it
//! was installed from one.

/// Whether this Scrift runs from a Store package. The Store then updates it,
/// and Scrift doesn't look for new versions itself.
#[tauri::command]
pub fn from_store() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
        use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
        let mut length = 0;
        // Without a buffer it only tells the length, or that there is none.
        unsafe { GetCurrentPackageFullName(&mut length, None) != APPMODEL_ERROR_NO_PACKAGE }
    }
    #[cfg(not(windows))]
    false
}

/// Whether Windows has WebView2, which draws Scrift's window. Windows 11 and
/// an updated Windows 10 do, and the installer from GitHub adds it, but a
/// Store package can't. If it is missing, this says so.
pub fn has_webview() -> bool {
    #[cfg(windows)]
    if tauri::webview_version().is_err() {
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        use windows::core::w;
        unsafe {
            MessageBoxW(
                None,
                w!(
                    "Scrift needs Microsoft Edge WebView2, which is missing on this PC.\n\nRun Windows Update, or install the \"Evergreen\" WebView2 Runtime from Microsoft:\nhttps://developer.microsoft.com/microsoft-edge/webview2/"
                ),
                w!("Scrift"),
                MB_OK | MB_ICONERROR,
            );
        }
        return false;
    }
    true
}
