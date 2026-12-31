#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS,
        FileOpenDialog, FileSaveDialog, IFileOpenDialog, IFileSaveDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PCWSTR};

    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    fn init_com() -> Option<ComGuard> {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let should_uninit = hr == S_OK || hr == S_FALSE;
        if !should_uninit && hr != RPC_E_CHANGED_MODE {
            return None;
        }
        Some(ComGuard(should_uninit))
    }

    pub fn pick_file(title: &str, filter_name: &str, filter_pattern: &str) -> Option<String> {
        let _com = init_com()?;
        let dialog: IFileOpenDialog =
            unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;

        unsafe {
            let options = dialog.GetOptions().ok()?;
            dialog
                .SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)
                .ok()?;

            let htitle = HSTRING::from(title);
            let _ = dialog.SetTitle(&htitle);

            let hname = HSTRING::from(filter_name);
            let hpattern = HSTRING::from(filter_pattern);
            let spec = [COMDLG_FILTERSPEC {
                pszName: PCWSTR(hname.as_ptr()),
                pszSpec: PCWSTR(hpattern.as_ptr()),
            }];
            let _ = dialog.SetFileTypes(&spec);

            dialog.Show(None).ok()?;
            let item = dialog.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = pwstr.to_string().ok();
            CoTaskMemFree(Some(pwstr.as_ptr() as *const _));
            path
        }
    }

    pub fn save_file(
        title: &str,
        default_name: &str,
        default_ext: &str,
        filter_name: &str,
        filter_pattern: &str,
    ) -> Option<String> {
        let _com = init_com()?;
        let dialog: IFileSaveDialog =
            unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;

        unsafe {
            let options = dialog.GetOptions().ok()?;
            dialog
                .SetOptions(options | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT)
                .ok()?;

            let htitle = HSTRING::from(title);
            let _ = dialog.SetTitle(&htitle);

            let hdefault_name = HSTRING::from(default_name);
            let _ = dialog.SetFileName(&hdefault_name);

            let hext = HSTRING::from(default_ext);
            let _ = dialog.SetDefaultExtension(&hext);

            let hname = HSTRING::from(filter_name);
            let hpattern = HSTRING::from(filter_pattern);
            let spec = [COMDLG_FILTERSPEC {
                pszName: PCWSTR(hname.as_ptr()),
                pszSpec: PCWSTR(hpattern.as_ptr()),
            }];
            let _ = dialog.SetFileTypes(&spec);

            dialog.Show(None).ok()?;
            let item = dialog.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = pwstr.to_string().ok();
            CoTaskMemFree(Some(pwstr.as_ptr() as *const _));
            path
        }
    }

    pub fn pick_folder(title: &str) -> Option<String> {
        let _com = init_com()?;
        let dialog: IFileOpenDialog =
            unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;

        unsafe {
            let options = dialog.GetOptions().ok()?;
            dialog
                .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                .ok()?;

            let htitle = HSTRING::from(title);
            let _ = dialog.SetTitle(&htitle);

            dialog.Show(None).ok()?;
            let item = dialog.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = pwstr.to_string().ok();
            CoTaskMemFree(Some(pwstr.as_ptr() as *const _));
            path
        }
    }
}

pub fn pick_file(title: &str, filter_name: &str, filter_pattern: &str) -> Option<String> {
    #[cfg(windows)]
    {
        win::pick_file(title, filter_name, filter_pattern)
    }
    #[cfg(not(windows))]
    {
        let _ = (title, filter_name, filter_pattern);
        None
    }
}

pub fn save_file(
    title: &str,
    default_name: &str,
    default_ext: &str,
    filter_name: &str,
    filter_pattern: &str,
) -> Option<String> {
    #[cfg(windows)]
    {
        win::save_file(title, default_name, default_ext, filter_name, filter_pattern)
    }
    #[cfg(not(windows))]
    {
        let _ = (title, default_name, default_ext, filter_name, filter_pattern);
        None
    }
}

pub fn pick_folder(title: &str) -> Option<String> {
    #[cfg(windows)]
    {
        win::pick_folder(title)
    }
    #[cfg(not(windows))]
    {
        let _ = title;
        None
    }
}
