use crate::{desktop::core, vault};
use gio::{Entry, history_url, origin};
use std::{fs, path::Path};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows_core::{BOOL, Interface, PWSTR};
use wry::WebView;
use wry::WebViewExtWindows;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn attach(v: &WebView) -> windows_core::Result<()> {
    let c = core(v)?;
    let mut parent = windows::Win32::Foundation::HWND::default();
    unsafe {
        v.controller().ParentWindow(&mut parent)?;
    }
    let owner = parent.0;
    let mut token = 0;
    unsafe {
        let settings = c.Settings()?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsWebMessageEnabled(false)?;
        let f = settings.cast::<ICoreWebView2Settings4>()?;
        f.SetIsGeneralAutofillEnabled(false)?;
        f.SetIsPasswordAutosaveEnabled(false)?;
        c.cast::<ICoreWebView2_14>()?
            .add_ServerCertificateErrorDetected(
                &webview2_com::ServerCertificateErrorDetectedEventHandler::create(Box::new(
                    move |_, args| {
                        if let Some(a) = args {
                            a.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)?;
                            let mut uri=PWSTR::null(); a.RequestUri(&mut uri)?;
                            let url=webview2_com::take_pwstr(uri);
                            if let Some(host)=gio::filtering::site(&url).filter(|h|matches!(h.as_str(),"localhost"|"127.0.0.1"|"[::1]"))
                            && url.starts_with("https://") && !crate::desktop::ai_enabled()
                            && crate::ui::ask(owner,&format!("Chứng chỉ HTTPS không hợp lệ trên {host}. Chấp nhận chứng chỉ này trong phiên WebView2 hiện tại?")) {
                                a.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW)?;
                            }
                        }
                        Ok(())
                    },
                )),
                &mut token,
            )?;
        c.cast::<ICoreWebView2_18>()?
            .add_LaunchingExternalUriScheme(
                &webview2_com::LaunchingExternalUriSchemeEventHandler::create(Box::new(
                    move |_, args| {
                        if let Some(a) = args {
                            a.SetCancel(true)?;
                            let mut gesture = BOOL(0);
                            a.IsUserInitiated(&mut gesture)?;
                            let mut uri = PWSTR::null();
                            a.Uri(&mut uri)?;
                            let uri = webview2_com::take_pwstr(uri);
                            if gesture.as_bool()
                                && !crate::desktop::ai_enabled()
                                && let Some((app, _)) = uri.split_once("://")
                                && matches!(app, "vscode" | "cursor" | "figma")
                                && !uri.chars().any(char::is_control)
                                && crate::ui::ask(owner, &format!("Mở ứng dụng bên ngoài?\n{uri}"))
                            {
                                a.SetCancel(false)?;
                            }
                        }
                        Ok(())
                    },
                )),
                &mut token,
            )?;
        c.add_PermissionRequested(
            &webview2_com::PermissionRequestedEventHandler::create(Box::new(|sender, args| {
                if let Some(a) = args {
                    if let Ok(extra) = a.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                        extra.SetSavesInProfile(false)?;
                    }
                    let mut kind = COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION;
                    a.PermissionKind(&mut kind)?;
                    let deny = match kind {
                        COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ
                        | COREWEBVIEW2_PERMISSION_KIND_CAMERA
                        | COREWEBVIEW2_PERMISSION_KIND_MICROPHONE
                        | COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => {
                            let mut gesture = BOOL(0);
                            a.IsUserInitiated(&mut gesture)?;
                            let mut source = PWSTR::null();
                            a.Uri(&mut source)?;
                            let allowed = permission_origin(&webview2_com::take_pwstr(source));
                            let mut current = PWSTR::null();
                            if let Some(view) = sender {
                                view.Source(&mut current)?;
                            }
                            let main = if current.is_null() {
                                None
                            } else {
                                permission_origin(&webview2_com::take_pwstr(current))
                            };
                            let deny = crate::desktop::ai_enabled()
                                || !gesture.as_bool()
                                || allowed.is_none()
                                || allowed != main;
                            if !deny
                                && kind == COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ
                                && a.cast::<ICoreWebView2PermissionRequestedEventArgs3>()
                                    .is_ok()
                            {
                                a.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
                            }
                            deny
                        }
                        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS
                        | COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE
                        | COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => true,
                        // Leave storage, authentication and future prompts to WebView2.
                        // DEFAULT is distinct from granting the request.
                        _ => false,
                    };
                    if deny {
                        a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}
pub fn clear(v: &WebView) -> Result<()> {
    let profile = unsafe {
        core(v)?
            .cast::<ICoreWebView2_13>()?
            .Profile()?
            .cast::<ICoreWebView2Profile2>()?
    };
    webview2_com::ClearBrowsingDataCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| {
            unsafe {
                profile.ClearBrowsingDataAll(&cb)?;
            }
            Ok(())
        }),
        Box::new(|status| status),
    )?;
    Ok(())
}
pub fn persist(dir: &Path, rows: &[Entry]) -> Result<()> {
    let mut body = String::new();
    for r in rows.iter().rev().take(500).rev() {
        if let Some(s) = history_url(&r.url) {
            body.push_str(&format!("{}\t{s}\n", r.ts));
        }
    }
    let path = dir.join("history.dpapi");
    if body.is_empty() {
        if path.exists() {
            fs::remove_file(path)?;
        }
    } else {
        gio::replace(&path, &vault::protect(body.as_bytes(), true)?)?;
    }
    Ok(())
}
pub fn recent(dir: &Path) -> gio::suggest::RecentFile {
    gio::suggest::RecentFile::new(dir, |bytes, seal| {
        vault::protect(bytes, seal).map_err(std::io::Error::other)
    })
}

pub fn clear_history(dir: &Path) -> Result<()> {
    let cleared = recent(dir).clear();
    persist(dir, &[])?;
    cleared?;
    Ok(())
}

pub fn history(dir: &Path) -> Vec<Entry> {
    let path = dir.join("history.dpapi");
    if !fs::metadata(&path).is_ok_and(|m| m.len() < 1024 * 1024) {
        return vec![];
    }
    let Ok(data) = fs::read(path) else {
        return vec![];
    };
    let Ok(bytes) = vault::protect(&data, false) else {
        return vec![];
    };
    String::from_utf8_lossy(&bytes)
        .lines()
        .filter_map(|s| {
            let (stamp, raw) = s.split_once('\t')?;
            let url = history_url(raw)?;
            Some(Entry {
                ts: stamp.parse().ok()?,
                title: origin(&url)?,
                url,
            })
        })
        .take(500)
        .collect()
}

fn permission_origin(url: &str) -> Option<String> {
    origin(url).or_else(|| {
        let u = url::Url::parse(url).ok()?;
        (u.scheme() == "http" && gio::filtering::local(u.host_str()?))
            .then(|| u.origin().ascii_serialization())
    })
}

#[test]
fn recent_is_dpapi_protected_and_cleared_with_or_without_opt_in_history() {
    let dir = std::env::temp_dir().join(format!("hasaki-recent-dpapi-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let url = "https://facebook.com/";
    for remember in [false, true] {
        if remember {
            persist(
                &dir,
                &[Entry {
                    ts: 1,
                    url: url.into(),
                    title: String::new(),
                }],
            )
            .unwrap();
        }
        recent(&dir).navigation(None, url, "Facebook").unwrap();
        let sealed = fs::read(dir.join("recent.dpapi")).unwrap();
        assert!(!String::from_utf8_lossy(&sealed).contains("facebook.com"));
        let plain = vault::protect(&sealed, false).unwrap();
        assert!(String::from_utf8_lossy(&plain).contains(url));
        assert_eq!(
            recent(&dir).load().unwrap().suggest("f", &[], &[])[0].title,
            "Facebook"
        );
        clear_history(&dir).unwrap();
        assert!(!recent(&dir).exists() && !dir.join("history.dpapi").exists());
    }
    fs::remove_dir_all(dir).unwrap();
}
