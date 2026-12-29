// WebView2 asks synchronously before dispatch. A synthetic empty response
// prevents network access without redirecting to a replacement URL.
use gio::filtering::{Decision, Guard};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use webview2_com::{
    Microsoft::Web::WebView2::Win32::*, WebResourceRequestedEventHandler, take_pwstr,
};
use windows_core::{HSTRING, Interface, PWSTR};
use wry::{WebView, WebViewExtWindows};
pub fn attach(
    view: &WebView,
    guard: Rc<Guard>,
    page: Rc<RefCell<String>>,
    plain: Rc<RefCell<Option<String>>>,
    count: Rc<Cell<u32>>,
    notify: impl Fn() + 'static,
) -> windows_core::Result<()> {
    let core = crate::desktop::core(view)?;
    let env = view.environment();
    unsafe {
        let policy = guard.clone();
        let initial = page.borrow().clone();
        let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let req = args.Request()?;
            let mut ptr = PWSTR::null();
            req.Uri(&mut ptr)?;
            let url = take_pwstr(ptr);
            if gio::filtering::extension_url(&url) || gio::filtering::extension_url(&page.borrow())
            {
                return Ok(());
            }
            let mut method = PWSTR::null();
            req.Method(&mut method)?;
            let method = take_pwstr(method);
            let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER;
            args.ResourceContext(&mut context)?;
            let kind = match context {
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "document",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH
                | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST => "xmlhttprequest",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
                _ => "other",
            };
            let decision = guard.decide(
                &page.borrow(),
                &url,
                kind,
                &method,
                plain.borrow().as_deref(),
            );
            if decision != Decision::Allow {
                let response = env.CreateWebResourceResponse(
                    None,
                    403,
                    &HSTRING::from("Blocked"),
                    &HSTRING::from("Cache-Control: no-store\r\nContent-Length: 0"),
                )?;
                args.SetResponse(&response)?;
                if decision == Decision::Block {
                    count.set(count.get().saturating_add(1));
                    notify();
                }
            }
            Ok(())
        }));
        let active = Cell::new(None);
        let sync = move |view: &ICoreWebView2, url: &str| -> windows_core::Result<()> {
            let enabled = gio::filtering::site(url).is_none_or(|h| policy.enabled(&h));
            if enabled == active.get().is_some() {
                return Ok(());
            }
            if enabled {
                let mut token = 0;
                view.add_WebResourceRequested(&handler, &mut token)?;
                active.set(Some(token));
            } else if let Some(token) = active.take() {
                view.remove_WebResourceRequested(token)?;
            }
            for pattern in ["https://*", "http://*"] {
                let p = HSTRING::from(pattern);
                let all = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
                let kinds = COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL;
                if let Ok(v) = view.cast::<ICoreWebView2_22>() {
                    if enabled {
                        v.AddWebResourceRequestedFilterWithRequestSourceKinds(&p, all, kinds)?
                    } else {
                        v.RemoveWebResourceRequestedFilterWithRequestSourceKinds(&p, all, kinds)?
                    }
                } else if enabled {
                    view.AddWebResourceRequestedFilter(&p, all)?
                } else {
                    view.RemoveWebResourceRequestedFilter(&p, all)?
                }
            }
            Ok(())
        };
        sync(&core, &initial)?;
        let sync = Rc::new(sync);
        let landed = sync.clone();
        let mut completed = 0;
        core.add_NavigationCompleted(
            &webview2_com::NavigationCompletedEventHandler::create(Box::new(move |view, _| {
                if let Some(view) = view {
                    let mut raw = PWSTR::null();
                    view.Source(&mut raw)?;
                    landed(&view, &take_pwstr(raw))?;
                }
                Ok(())
            })),
            &mut completed,
        )?;
        let mut token = 0;
        core.add_NavigationStarting(
            &webview2_com::NavigationStartingEventHandler::create(Box::new(move |view, args| {
                if let (Some(view), Some(a)) = (view, args) {
                    let mut canceled = windows_core::BOOL(0);
                    a.Cancel(&mut canceled)?;
                    if !canceled.as_bool() {
                        let mut raw = PWSTR::null();
                        a.Uri(&mut raw)?;
                        if sync(&view, &take_pwstr(raw)).is_err() {
                            a.SetCancel(true)?;
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use gio::{filtering::intercept_view, urban::PANEL};
    #[test]
    fn skip_entire_urban_environment_and_extension_panels() {
        for u in [PANEL, "https://example.org/", "http://example.com/"] {
            assert!(!intercept_view(true, u));
        }
        assert!(!intercept_view(false, PANEL));
        assert!(intercept_view(false, "https://example.org/"));
    }
}
