//! Extension operations are scoped to the WebView2 profile of the supplied view.
use crate::desktop::core;
use std::{cell::RefCell, fs, path::Path, rc::Rc};
use webview2_com::{
    BrowserExtensionEnableCompletedHandler, BrowserExtensionRemoveCompletedHandler,
    Microsoft::Web::WebView2::Win32::*, ProfileAddBrowserExtensionCompletedHandler,
    ProfileGetBrowserExtensionsCompletedHandler,
};
use windows_core::{BOOL, HSTRING, Interface, PWSTR};
use wry::WebView;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn profile(view: &WebView) -> windows_core::Result<ICoreWebView2Profile7> {
    unsafe { core(view)?.cast::<ICoreWebView2_13>()?.Profile()?.cast() }
}

fn runtime_id(ext: &ICoreWebView2BrowserExtension) -> windows_core::Result<String> {
    let mut id = PWSTR::null();
    unsafe { ext.Id(&mut id)? };
    Ok(webview2_com::take_pwstr(id))
}

fn set_enabled(ext: ICoreWebView2BrowserExtension, enabled: bool) -> Result<()> {
    let mut current = BOOL(0);
    unsafe { ext.IsEnabled(&mut current)? };
    if current.as_bool() != enabled {
        BrowserExtensionEnableCompletedHandler::wait_for_async_operation(
            Box::new(move |cb| {
                unsafe { ext.Enable(enabled, &cb)? };
                Ok(())
            }),
            Box::new(|status| status),
        )?;
    }
    Ok(())
}

pub fn add(v: &WebView, path: &Path) -> Result<String> {
    let profile = profile(v)?;
    let path = HSTRING::from(path);
    let result = Rc::new(RefCell::new(None));
    let target = result.clone();
    ProfileAddBrowserExtensionCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| {
            unsafe { profile.AddBrowserExtension(&path, &cb)? };
            Ok(())
        }),
        Box::new(move |status, ext| {
            status?;
            target.replace(ext);
            Ok(())
        }),
    )?;
    let ext = result
        .take()
        .ok_or("Không đăng ký được tiện ích với WebView2.")?;
    let id = runtime_id(&ext)?;
    if id.is_empty() {
        return Err("ID tiện ích WebView2 không hợp lệ.".into());
    }
    set_enabled(ext, true)?;
    Ok(id)
}
pub fn translate(v: &WebView, dir: &Path) -> Result<String> {
    // Content and data are part of the executable. Touch dictionary pages on first setup only.
    // Both profiles can load their first page at once. Do not expose a half-written index.
    let guard = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("translation-setup.lock"))?;
    guard.lock()?;
    let path = dir.join("GioTranslate3");
    let marker = dir.join("lex-version");
    if fs::read_to_string(&marker).as_deref().ok() != Some(LEX_VERSION)
        || !path.join("lex/index.json").is_file()
    {
        fs::create_dir_all(path.join("lex"))?;
        for &(name, data) in LEX {
            fs::write(path.join("lex").join(name), data)?;
        }
        fs::write(marker, LEX_VERSION)?;
    }
    for (name, text) in [
        (
            "manifest.json",
            include_str!("../extension/translate/manifest.json"),
        ),
        (
            "translate.js",
            include_str!("../extension/translate/translate.js"),
        ),
        (
            "worker.js",
            include_str!("../extension/translate/worker.js"),
        ),
        (
            "ATTRIBUTION.txt",
            include_str!("../extension/translate/ATTRIBUTION.txt"),
        ),
    ] {
        let file = path.join(name);
        if fs::read_to_string(&file).as_deref().ok() != Some(text) {
            fs::write(file, text)?
        }
    }
    drop(guard);
    add(v, &path)
}
include!(concat!(env!("OUT_DIR"), "/lex.rs"));

fn find(view: &WebView, id: &str) -> Result<Option<ICoreWebView2BrowserExtension>> {
    let profile = profile(view)?;
    let matching = Rc::new(RefCell::new(None));
    let result = matching.clone();
    let id = id.to_owned();
    ProfileGetBrowserExtensionsCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| {
            unsafe { profile.GetBrowserExtensions(&cb)? };
            Ok(())
        }),
        Box::new(move |status, list| {
            status?;
            let list = list.ok_or_else(windows_core::Error::empty)?;
            unsafe {
                let mut len = 0;
                list.Count(&mut len)?;
                for i in 0..len {
                    let ext = list.GetValueAtIndex(i)?;
                    if runtime_id(&ext)? == id {
                        result.replace(Some(ext));
                        break;
                    }
                }
            }
            Ok(())
        }),
    )?;
    Ok(matching.take())
}

// WebView2 persists both registration and enabled state. Re-adding an
// installed extension reinstalls it, so only add missing registrations.
pub fn enable(view: &WebView, id: &str, path: &Path) -> Result<String> {
    if let Some(ext) = find(view, id)? {
        set_enabled(ext, true)?;
        return Ok(id.to_owned());
    }
    add(view, path)
}

pub fn disable(view: &WebView, id: &str) -> Result<()> {
    if let Some(ext) = find(view, id)? {
        set_enabled(ext, false)?;
    }
    Ok(())
}

pub fn remove(view: &WebView, id: &str) -> Result<()> {
    if let Some(ext) = find(view, id)? {
        BrowserExtensionRemoveCompletedHandler::wait_for_async_operation(
            Box::new(move |cb| {
                unsafe { ext.Remove(&cb)? };
                Ok(())
            }),
            Box::new(|status| status),
        )?;
    }
    Ok(())
}
pub fn pick(
    owner: windows_sys::Win32::Foundation::HWND,
    folder: bool,
) -> Result<Option<std::path::PathBuf>> {
    use windows::Win32::{Foundation::HWND, System::Com::*, UI::Shell::*};
    use windows_core::w;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        struct Com;
        impl Drop for Com {
            fn drop(&mut self) {
                unsafe { CoUninitialize() }
            }
        }
        let _guard = Com;
        let picker: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let mut flags = picker.GetOptions()?
            | FOS_FORCEFILESYSTEM
            | FOS_NOCHANGEDIR
            | FOS_PATHMUSTEXIST
            | FOS_DONTADDTORECENT
            | FOS_NODEREFERENCELINKS;
        if folder {
            flags |= FOS_PICKFOLDERS;
            picker.SetTitle(w!("Chọn thư mục chứa manifest.json"))?;
        } else {
            flags |= FOS_FILEMUSTEXIST;
            picker.SetFileTypes(&[Common::COMDLG_FILTERSPEC {
                pszName: w!("Tiện ích ZIP"),
                pszSpec: w!("*.zip"),
            }])?;
        }
        picker.SetOptions(flags)?;
        if let Err(e) = picker.Show(Some(HWND(owner))) {
            if e.code() == windows_core::HRESULT::from_win32(1223) {
                return Ok(None);
            }
            return Err(e.into());
        }
        let path = picker.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        Ok(Some(webview2_com::take_pwstr(path).into()))
    }
}
