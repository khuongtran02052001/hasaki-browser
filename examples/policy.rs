// Consumed by tests/measure_policy.py to exercise the shipped Rust policy.
use gio::{Page, candidates};
fn main() {
    let pages: Vec<_> = (0..12)
        .map(|id| Page {
            id,
            inactive_secs: 60 - id,
            live: true,
            protected: false,
        })
        .collect();
    println!("{:?}", candidates(&pages, 11, 3, false));
}
