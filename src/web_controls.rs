fn background(dark: bool) -> (u8, u8, u8, u8) {
    let [_, r, g, b] = scene::palette(dark).side.to_be_bytes();
    (r, g, b, 255)
}

fn set_background(view: &WebView, dark: bool) {
    if let Ok(controller) = view.controller().cast::<ICoreWebView2Controller2>() {
        let (r, g, b, a) = background(dark);
        unsafe {
            let _ = controller.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                R: r,
                G: g,
                B: b,
                A: a,
            });
        }
    }
}

fn watch_controls(view: &WebView, id: Id, events: EventLoopProxy<Ev>) -> windows_core::Result<()> {
    let audio = core(view)?.cast::<ICoreWebView2_8>()?;
    let mut token = 0;
    unsafe {
        let p = events.clone();
        audio.add_IsDocumentPlayingAudioChanged(
            &webview2_com::IsDocumentPlayingAudioChangedEventHandler::create(Box::new(
                move |_, _| {
                    let _ = p.send_event(Ev::Audio(id));
                    Ok(())
                },
            )),
            &mut token,
        )?;
        let p = events.clone();
        audio.add_IsMutedChanged(
            &webview2_com::IsMutedChangedEventHandler::create(Box::new(move |_, _| {
                let _ = p.send_event(Ev::Audio(id));
                Ok(())
            })),
            &mut token,
        )?;
        view.controller().add_ZoomFactorChanged(
            &webview2_com::ZoomFactorChangedEventHandler::create(Box::new(move |controller, _| {
                if let Some(c) = controller {
                    let mut factor = 1.;
                    c.ZoomFactor(&mut factor)?;
                    let _ = events.send_event(Ev::Zoom(id, (factor * 100.).round() as u32));
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}

fn show_find(view: &WebView) -> windows_core::Result<()> {
    unsafe {
        let find = core(view)?.cast::<ICoreWebView2_28>()?.Find()?;
        let options = view
            .environment()
            .cast::<ICoreWebView2Environment15>()?
            .CreateFindOptions()?;
        options.SetFindTerm(&windows_core::HSTRING::new())?;
        options.SetShouldHighlightAllMatches(true)?;
        options.SetSuppressDefaultFindDialog(false)?;
        find.Start(
            &options,
            &webview2_com::FindStartCompletedHandler::create(Box::new(|result| result)),
        )
    }
}

impl App {
    fn update_audio(&mut self, id: Id) {
        let Some(i) = self.idx(id) else { return };
        let tab = &mut self.tabs[i];
        if let Some(v) = &tab.view
            && let Ok(audio) = core(v).and_then(|c| c.cast::<ICoreWebView2_8>())
        {
            let (mut muted, mut audible) = (BOOL(0), BOOL(0));
            unsafe {
                if audio.IsMuted(&mut muted).is_ok() {
                    tab.muted = muted.as_bool()
                }
                if audio.IsDocumentPlayingAudio(&mut audible).is_ok() {
                    tab.audible = audible.as_bool()
                }
            }
            self.repaint_strip(false);
        }
    }
    fn toggle_mute(&mut self, i: usize) {
        let Some(tab) = self.tabs.get_mut(i) else {
            return;
        };
        let muted = !tab.muted;
        if let Some(v) = &tab.view
            && core(v)
                .and_then(|c| unsafe { c.cast::<ICoreWebView2_8>()?.SetIsMuted(muted) })
                .is_err()
        {
            info(
                self.hwnd(),
                "Không đổi được âm thanh. Hãy cập nhật WebView2 Evergreen.",
            );
            return;
        }
        tab.muted = muted;
        if self.active == i
            && let Some(view) = &self.dual
        {
            let _ =
                core(view).and_then(|c| unsafe { c.cast::<ICoreWebView2_8>()?.SetIsMuted(muted) });
        }
        self.repaint_strip(false);
    }
    fn zoom_by(&self, delta: i32) {
        if let Some(v) = self.view() {
            let percent = session::zoom_step(self.tab().zoom, delta);
            unsafe {
                let _ = v.controller().SetZoomFactor(f64::from(percent) / 100.);
            }
        }
    }
}
