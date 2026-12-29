//! A gesture owns only strip geometry. Swaps move the actual tabs, including
//! sleeping tabs, without selecting a different page or touching the renderer.
use super::{PIN_WIDTH, SLIDE_MS, StripLayout, TAB_START, ease_out};
use std::time::{Duration, Instant};

const THRESHOLD: i32 = 6;

struct Slide {
    from: i32,
    start: Instant,
}

impl Slide {
    fn offset(&self, now: Instant) -> i32 {
        let progress = ease_out(
            now.saturating_duration_since(self.start).as_millis() as u64,
            SLIDE_MS,
        );
        (self.from as f32 * (1. - progress)).round() as i32
    }
}

pub struct TabDrag {
    original: usize,
    index: usize,
    first: usize,
    last: usize,
    width: i32,
    down: i32,
    origin: i32,
    left: Option<i32>,
    pending: Option<i32>,
    sampled: Instant,
    slides: Vec<Option<Slide>>,
}

impl TabDrag {
    pub fn press(w: i32, count: usize, first: usize, index: usize, x: i32) -> Option<Box<Self>> {
        Self::press_in(StripLayout::new(w, count, 0), first, index, index, x)
    }
    pub fn press_in(
        layout: StripLayout,
        first: usize,
        active: usize,
        index: usize,
        x: i32,
    ) -> Option<Box<Self>> {
        let (first, end, width, origin) = if index < layout.pins {
            let start = layout.pin_start(active);
            (start, start + layout.pinned_slots, PIN_WIDTH, TAB_START)
        } else {
            let start = layout.pins + first.min(layout.count - layout.pins);
            (
                start,
                (start + layout.slots).min(layout.count),
                layout.width,
                TAB_START + layout.pinned_slots as i32 * PIN_WIDTH,
            )
        };
        if !(first..end).contains(&index) {
            return None;
        }
        Some(Box::new(Self {
            original: index,
            index,
            first,
            last: end - 1,
            width,
            origin,
            down: x,
            left: None,
            pending: None,
            sampled: Instant::now(),
            slides: Vec::new(),
        }))
    }

    fn slot(&self, i: usize) -> i32 {
        self.origin + (i - self.first) as i32 * self.width
    }

    pub fn tear_off(&self, y: i32, count: usize) -> Option<usize> {
        (count > 1 && !(-48..super::STRIP + 48).contains(&y)).then_some(self.original)
    }
    pub fn lifted(&self) -> Option<usize> {
        self.left.map(|_| self.index)
    }

    pub(super) fn position(&self, i: usize, x: i32) -> i32 {
        if i < self.first || i > self.last {
            return x;
        }
        if i == self.index {
            return self.left.unwrap_or(x);
        }
        x + self
            .slides
            .get(i.saturating_sub(self.first))
            .and_then(Option::as_ref)
            .map_or(0, |slide| slide.offset(self.sampled))
    }

    /// Only the latest pointer sample matters. Never do layout or paint here.
    pub fn queue(&mut self, x: i32) {
        if self.left.is_some() || x.abs_diff(self.down) > THRESHOLD as u32 {
            self.pending = Some(x);
        } else {
            self.pending = None;
        }
    }

    pub fn animating(&self) -> bool {
        self.pending.is_some() || self.slides.iter().any(Option::is_some)
    }

    /// Sample every neighbour at the same instant, including a reversal mid-slide.
    /// Keep a final frame scheduled until the exact destination has been drawn.
    pub fn frame<T>(&mut self, tabs: &mut [T], active: &mut usize, animate: bool) -> bool {
        self.sampled = Instant::now();
        let mut changed = false;
        for slide in &mut self.slides {
            if let Some(s) = slide {
                changed = true;
                if !animate
                    || self.sampled.duration_since(s.start) >= Duration::from_millis(SLIDE_MS)
                {
                    *slide = None;
                }
            }
        }
        if let Some(x) = self.pending.take() {
            changed |= self.apply(tabs, active, x, animate);
        }
        changed
    }

    pub fn move_to<T>(
        &mut self,
        tabs: &mut [T],
        active: &mut usize,
        x: i32,
        animate: bool,
    ) -> bool {
        self.queue(x);
        self.frame(tabs, active, animate)
    }

    fn swap<T>(&mut self, tabs: &mut [T], active: &mut usize, next: usize) {
        tabs.swap(self.index, next);
        if *active == self.index {
            *active = next;
        } else if *active == next {
            *active = self.index;
        }
        self.index = next;
    }

    fn apply<T>(&mut self, tabs: &mut [T], active: &mut usize, x: i32, animate: bool) -> bool {
        let dx = x.saturating_sub(self.down);
        if self.left.is_none() && dx.unsigned_abs() <= THRESHOLD as u32 {
            return false;
        }
        let left = self
            .slot(self.original)
            .saturating_add(dx)
            .clamp(self.origin, self.slot(self.last));
        if self.left == Some(left) {
            return false;
        }
        self.left = Some(left);
        // All slots have the same width. Comparing their left edges is the
        // same as comparing centres, including the two clamped end slots.
        loop {
            let next = if self.index < self.last && left >= self.slot(self.index + 1) {
                self.index + 1
            } else if self.index > self.first && left <= self.slot(self.index - 1) {
                self.index - 1
            } else {
                break;
            };
            if animate {
                if self.slides.is_empty() {
                    self.slides.resize_with(self.last - self.first + 1, || None);
                }
                let from = self.position(next, self.slot(next)) - self.slot(self.index);
                self.slides[next - self.first] = None;
                self.slides[self.index - self.first] = Some(Slide {
                    from,
                    start: self.sampled,
                });
            }
            self.swap(tabs, active, next);
        }
        true
    }

    /// Consume the gesture and all slide state. Only a plain click selects a tab.
    pub fn finish<T>(mut self, tabs: &mut [T], active: &mut usize, cancel: bool) -> Option<usize> {
        if !cancel {
            self.frame(tabs, active, false);
        } else {
            while self.index != self.original {
                let next = if self.index < self.original {
                    self.index + 1
                } else {
                    self.index - 1
                };
                self.swap(tabs, active, next);
            }
        }
        (!cancel && self.left.is_none()).then_some(self.index)
    }
}
