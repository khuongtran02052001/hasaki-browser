# Windows source subset of Wry 0.57.0

Gió builds the Windows backend from [the published crate](https://crates.io/crates/wry/0.57.0).
The original crate SHA-256 is a819957a01b3119af85e638a38d242af76dbc87d130dca67bfd0441072e21ff0.
The original MIT and Apache licenses are included.

Only the shared and WebView2 sources are needed for this target. The upstream build
script configures other operating systems and is omitted along with examples.
Gió removes the fallback switches that disable SmartScreen and allow gesture-free
autoplay in src/webview2/mod.rs, and updates the corresponding documentation and
default autoplay value in src/lib.rs. Keep the proxy fallback and the upstream
API intact. Recheck the source and PE verification when updating Wry.
