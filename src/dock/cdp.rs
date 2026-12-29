//! All COM objects live on the WebView STA. Callbacks enqueue data only and
//! never retain a controller, window, or inspection session.
use super::{Message, SendEvent};
use serde_json::{Value, json};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler as Completion,
    DevToolsProtocolEventReceivedEventHandler as Handler, GetProcessExtendedInfosCompletedHandler,
    Microsoft::Web::WebView2::Win32::*,
};
use windows_core::{BOOL, HSTRING, Interface, PWSTR, Result};
use wry::{WebView, WebViewExtWindows};

const EVENTS: &[&str] = &[
    "Network.requestWillBeSent",
    "Network.responseReceived",
    "Network.loadingFinished",
    "Network.loadingFailed",
    "Network.webSocketCreated",
    "Network.webSocketWillSendHandshakeRequest",
    "Network.webSocketHandshakeResponseReceived",
    "Network.webSocketFrameError",
    "Network.webSocketClosed",
    "Runtime.consoleAPICalled",
    "Runtime.exceptionThrown",
    "Log.entryAdded",
];
const DOMAINS: [&str; 4] = ["Network", "Runtime", "Log", "Performance"];

pub(super) struct Session {
    view: ICoreWebView2,
    env: Option<ICoreWebView2Environment13>,
    listeners: Vec<(ICoreWebView2DevToolsProtocolEventReceiver, i64)>,
    send: SendEvent,
}
#[derive(Clone)]
pub(crate) enum Reply {
    Body(u64),
    Storage(u64),
    Performance(u64),
    Timing(u64),
    Device(usize),
    Enable(&'static str),
}

impl Session {
    pub fn open(webview: &WebView, send: SendEvent) -> Result<Self> {
        let mut session = Self {
            view: crate::desktop::core(webview)?,
            env: webview.environment().cast().ok(),
            listeners: Vec::new(),
            send,
        };
        for &name in EVENTS {
            let send = session.send.clone();
            unsafe {
                let receiver = session
                    .view
                    .GetDevToolsProtocolEventReceiver(&HSTRING::from(name))?;
                let mut token = 0;
                receiver.add_DevToolsProtocolEventReceived(
                    &Handler::create(Box::new(move |_, args| {
                        if let Some(args) = args {
                            let mut raw = PWSTR::null();
                            args.ParameterObjectAsJson(&mut raw)?;
                            let text = webview2_com::take_pwstr(raw);
                            if text.len() <= 1024 * 1024 {
                                send(Message::Event(name, text));
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                session.listeners.push((receiver, token));
            }
        }
        for domain in DOMAINS {
            let options = if domain == "Network" {
                json!({"maxPostDataSize":32768,"maxResourceBufferSize":1048576,"maxTotalBufferSize":8388608})
            } else {
                json!({})
            };
            session.call(
                &format!("{domain}.enable"),
                options,
                Some(Reply::Enable(domain)),
            )?;
        }
        // Desktop starts at the host's native size. Zero disables fixed metrics.
        session.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":0,"height":0,"deviceScaleFactor":0,"mobile":false}),
            Some(Reply::Device(0)),
        )?;
        Ok(session)
    }

    fn call(&self, name: &str, options: Value, reply: Option<Reply>) -> Result<()> {
        let send = self.send.clone();
        let callback = Completion::create(Box::new(move |status, raw| {
            if let Some(reply) = reply {
                let result = status.ok().and_then(|_| serde_json::from_str(&raw).ok());
                send(Message::Reply(reply, result));
            }
            Ok(())
        }));
        unsafe {
            self.view.CallDevToolsProtocolMethod(
                &HSTRING::from(name),
                &HSTRING::from(options.to_string()),
                &callback,
            )
        }
    }

    fn request(&self, name: &str, options: Value, reply: Reply) {
        if self.call(name, options, Some(reply.clone())).is_err() {
            (self.send)(Message::Reply(reply, None));
        }
    }
    pub fn body(&self, id: &str, seq: u64) {
        self.request(
            "Network.getResponseBody",
            json!({"requestId":id}),
            Reply::Body(seq),
        );
    }
    pub fn storage(&self, kind: usize, url: &str, seq: u64) {
        let Ok(url) = url::Url::parse(url) else {
            (self.send)(Message::Reply(Reply::Storage(seq), None));
            return;
        };
        // Scope cookies to this page, never enumerate a profile-wide cookie jar.
        if kind == 0 {
            self.request(
                "Network.getCookies",
                json!({"urls":[url.as_str()]}),
                Reply::Storage(seq),
            );
        } else {
            self.request(
                "DOMStorage.getDOMStorageItems",
                json!({"storageId":{
                    "securityOrigin":url.origin().ascii_serialization(),"isLocalStorage":kind==1
                }}),
                Reply::Storage(seq),
            );
        }
    }
    pub fn device(&self, mode: usize) {
        if mode == 0 {
            self.request(
                "Emulation.clearDeviceMetricsOverride",
                json!({}),
                Reply::Device(0),
            );
        } else {
            let (width, height) = if mode == 1 { (768, 1024) } else { (390, 844) };
            self.request(
                "Emulation.setDeviceMetricsOverride",
                json!({
                    "width":width,"height":height,"deviceScaleFactor":1,"mobile":true
                }),
                Reply::Device(mode),
            );
        }
    }

    pub fn measure(&self, epoch: u64) {
        self.request(
            "Performance.getMetrics",
            json!({}),
            Reply::Performance(epoch),
        );
        self.request(
            "Runtime.evaluate",
            json!({
                "expression":include_str!("vitals.js"), "returnByValue":true,"awaitPromise":true,
                "silent":true, "timeout":1000
            }),
            Reply::Timing(epoch),
        );
        if self.memory(epoch).is_err() {
            (self.send)(Message::Memory(epoch, None));
        }
    }
    fn memory(&self, epoch: u64) -> Result<()> {
        let Some(env) = &self.env else {
            return Err(windows_core::Error::empty());
        };
        let mut frame = 0;
        let send = self.send.clone();
        unsafe {
            self.view.cast::<ICoreWebView2_20>()?.FrameId(&mut frame)?;
            env.GetProcessExtendedInfos(&GetProcessExtendedInfosCompletedHandler::create(Box::new(
                move |status, items| {
                    let mb = status.ok().and_then(|_| renderer_mb(&items?, frame));
                    send(Message::Memory(epoch, mb));
                    Ok(())
                },
            )))
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        for (receiver, token) in self.listeners.drain(..) {
            let _ = unsafe { receiver.remove_DevToolsProtocolEventReceived(token) };
        }
        let _ = self.call("Emulation.clearDeviceMetricsOverride", json!({}), None);
        for domain in DOMAINS {
            let _ = self.call(&format!("{domain}.disable"), json!({}), None);
        }
    }
}

// WebView2 can share a renderer across tabs. Report its private working set
// for this main frame, never the whole browser or an invented per-tab share.
fn renderer_mb(items: &ICoreWebView2ProcessExtendedInfoCollection, frame: u32) -> Option<usize> {
    unsafe {
        let mut n = 0;
        items.Count(&mut n).ok()?;
        for i in 0..n {
            let item = items.GetValueAtIndex(i).ok()?;
            let Ok(frames) = item.AssociatedFrameInfos() else {
                continue;
            };
            let iter = frames.GetIterator().ok()?;
            let mut more = BOOL(0);
            iter.HasCurrent(&mut more).ok()?;
            while more.as_bool() {
                let mut id = 0;
                iter.GetCurrent()
                    .ok()?
                    .cast::<ICoreWebView2FrameInfo2>()
                    .ok()?
                    .FrameId(&mut id)
                    .ok()?;
                if id == frame {
                    let mut pid = 0;
                    item.ProcessInfo().ok()?.ProcessId(&mut pid).ok()?;
                    let (resident, private) = crate::usage::usage(pid as u32)?;
                    return Some(private.unwrap_or(resident).div_ceil(1_000_000));
                }
                iter.MoveNext(&mut more).ok()?;
            }
        }
    }
    None
}
