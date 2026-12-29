pub(crate) const FRAME_TIMER: usize = 0x61a1;
fn stop_frame_timer(hwnd: HWND, timer: &mut bool) {
    if std::mem::take(timer) {
        unsafe {
            KillTimer(hwnd, FRAME_TIMER);
        }
    }
}

fn release_drag(hwnd: HWND, timer: &mut bool) {
    unsafe {
        if GetCapture() == hwnd {
            ReleaseCapture();
        }
    }
    stop_frame_timer(hwnd, timer);
}
struct Motion {
    started: Instant,
    closing: bool,
    initial: f32,
}
impl Motion {
    fn fraction(&self) -> f32 {
        let progress =
            scene::motion_fraction(self.started.elapsed().as_millis() as u64, self.closing);
        if self.closing {
            self.initial * progress
        } else {
            progress
        }
    }
    fn done(&self) -> bool {
        self.started.elapsed()
            >= Duration::from_millis(if self.closing {
                scene::CLOSE_MS
            } else {
                scene::OPEN_MS
            })
    }
}
impl Tab {
    pub fn fraction(&self) -> f32 {
        self.motion.as_ref().map_or(1., Motion::fraction)
    }
    fn closing(&self) -> bool {
        self.motion.as_ref().is_some_and(|m| m.closing)
    }
}
impl App {
    fn begin_drag(&mut self, i: usize) -> bool {
        if self.tabs.iter().any(Tab::closing) {
            return false;
        }
        self.drag = scene::TabDrag::press_in(
            self.strip_layout(),
            self.first,
            self.active,
            i,
            self.mouse.0,
        );
        if self.drag.is_none() {
            return false;
        }
        // Tao normally captures on WM_LBUTTONDOWN. Do not steal another window's capture.
        unsafe {
            if GetCapture().is_null() {
                SetCapture(self.hwnd());
            }
            if GetCapture() != self.hwnd() {
                self.drag = None;
                return false;
            }
        }
        self.dropdown.hide();
        true
    }
    fn advance_drag(&mut self, finish: bool) {
        let Some(drag) = &mut self.drag else { return };
        let starting = drag.lifted().is_none();
        if !drag.frame(
            &mut self.tabs,
            &mut self.active,
            !finish && animations_enabled(),
        ) {
            return;
        }
        if starting {
            // Finish any opening widths before comparing/drawing equal slots.
            for tab in &mut self.tabs {
                tab.motion = None;
            }
            self.sliding = None;
            self.hover_start = None;
            self.previous_mouse = (-1, -1);
        }
    }
    fn finish_drag(&mut self, cancel: bool) {
        let Some(drag) = self.drag.take() else { return };
        // A fast drag can start and end between two timer ticks.
        let click = drag.finish(&mut self.tabs, &mut self.active, cancel);
        release_drag(self.hwnd(), &mut self.timer);
        if let Some(i) = click {
            self.select(i);
        } else {
            self.repaint_strip(false);
        }
    }
    fn repaint_strip(&mut self, toolbar: bool) {
        let bottom = if toolbar { scene::BAR } else { scene::STRIP };
        self.hits.retain(|h| h.0.1 >= bottom);
        self.hits.extend(paint_strip(self, toolbar));
    }
    fn hover(&mut self, next: (i32, i32)) {
        let hit = |xy| self.hits.iter().rev().position(|h| h.has(xy));
        if hit(next) != hit(self.mouse) {
            if [next.1, self.mouse.1]
                .into_iter()
                .any(|y| (0..scene::BAR).contains(&y))
                && animations_enabled()
            {
                self.previous_mouse = self.mouse;
                self.hover_start = Some(Instant::now());
            }
            let old = self.mouse;
            self.mouse = next;
            if [old.1, next.1].into_iter().all(|y| y < scene::STRIP) {
                self.repaint_strip(false);
            } else if [old.1, next.1].into_iter().all(|y| y < scene::BAR) {
                self.repaint_strip(true);
            } else {
                self.redraw();
            }
        }
        self.mouse = next;
    }
    pub fn hover_level(&self) -> u8 {
        self.hover_start.map_or(255, |start| {
            (start.elapsed().as_millis().min(scene::HOVER_MS as u128) * 255
                / scene::HOVER_MS as u128) as u8
        })
    }
    fn stripe_origin(&self) -> Option<(i32, Instant)> {
        if !animations_enabled() {
            return None;
        }
        let id = format!("tab:{}", self.active);
        let x = self.hits.iter().find(|h| h.1 == id)?.0.0;
        let from = self.stripe().map_or(x, |(old, progress)| {
            old + ((x - old) as f32 * progress).round() as i32
        });
        Some((from, Instant::now()))
    }
    pub fn stripe(&self) -> Option<(i32, f32)> {
        self.sliding.map(|(x, start)| {
            (
                x,
                scene::ease_out(start.elapsed().as_millis() as u64, scene::SLIDE_MS),
            )
        })
    }
    fn begin_open(&mut self) {
        if animations_enabled()
            && let Some(t) = self.tabs.last_mut()
        {
            t.motion = Some(Motion {
                started: Instant::now(),
                closing: false,
                initial: 0.,
            });
        }
    }
    fn stop_frames(&mut self) {
        stop_frame_timer(self.hwnd(), &mut self.timer);
    }
    fn sync_frames(&mut self) -> bool {
        if self.drag.as_ref().is_some_and(|d| d.animating()) && self.timer {
            return true;
        }
        let moving = self.tabs.iter().any(|t| t.motion.is_some());
        let visible = !self.window.is_minimized();
        let spinner = self
            .strip_layout()
            .indices(self.active, self.first)
            .any(|i| self.tabs[i].loading);
        if scene::needs_frames(
            visible,
            spinner,
            moving,
            self.hover_start.is_some(),
            self.sliding.is_some() || self.drag.as_ref().is_some_and(|d| d.animating()),
        ) {
            if !self.timer {
                self.timer = unsafe { SetTimer(self.hwnd(), FRAME_TIMER, 16, None) != 0 };
                // A failed OS timer must never strand a tab in the closing state.
                if !self.timer {
                    return self.advance_frames(true);
                }
            }
        } else {
            self.stop_frames();
        }
        true
    }
    fn advance_frames(&mut self, finish: bool) -> bool {
        if !finish && !self.timer {
            return true; // a WM_TIMER already queued when capture was released
        }
        self.advance_drag(finish);
        let mut removed = false;
        for i in (0..self.tabs.len()).rev() {
            if self.tabs[i]
                .motion
                .as_ref()
                .is_some_and(|m| finish || m.done())
            {
                if self.tabs[i].closing() {
                    if self.tabs.len() == 1 {
                        return false;
                    }
                    self.remove_tab(i);
                    removed = true;
                } else {
                    self.tabs[i].motion = None;
                }
            }
        }
        if removed {
            self.layout();
        }
        let toolbar = self.hover_start.is_some()
            && [self.previous_mouse.1, self.mouse.1]
                .into_iter()
                .any(|y| (scene::STRIP..scene::BAR).contains(&y));
        if finish || self.hover_level() == 255 {
            self.hover_start = None;
            self.previous_mouse = (-1, -1);
        }
        if finish
            || self
                .sliding
                .is_some_and(|(_, t)| t.elapsed() >= Duration::from_millis(scene::SLIDE_MS))
        {
            self.sliding = None;
        }
        if !self.window.is_minimized() {
            self.repaint_strip(toolbar);
        }
        true
    }
}

#[test]
fn tab_drag_releases_real_win32_capture_and_frame_timer() {
    use std::ptr::null_mut;
    unsafe {
        let window = || {
            CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                std::ptr::null(),
            )
        };
        let hwnd = window();
        let other = window();
        assert!(!hwnd.is_null() && !other.is_null());
        for owner in [hwnd, other] {
            SetCapture(owner);
            assert_eq!(GetCapture(), owner);
            let mut timer = SetTimer(hwnd, FRAME_TIMER, 16, None) != 0;
            assert!(timer);
            release_drag(hwnd, &mut timer);
            assert!(!timer);
            assert_eq!(KillTimer(hwnd, FRAME_TIMER), 0);
            assert_eq!(GetCapture(), if owner == hwnd { null_mut() } else { other });
        }
        ReleaseCapture();
        DestroyWindow(other);
        DestroyWindow(hwnd);
    }
}
