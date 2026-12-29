// Input for the portable engine experiment. Use the real browser's selection policy.
use gio::{Page, candidates};
fn main() {
    let pages = (0..20)
        .map(|id| Page {
            id,
            live: true,
            protected: false,
            inactive_secs: 60 - id,
        })
        .collect::<Vec<_>>();
    println!("{:?}", candidates(&pages, 19, 3, false));
}
