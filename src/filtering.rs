//! One lazily built network engine per process, shared by tabs on the UI thread.
use adblock::{Engine, request::Request};
use std::{
    cell::{OnceCell, RefCell},
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};
use url::Url;
fn engine() -> Engine {
    let mut engine = Engine::default();
    engine
        .deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/network.dat")))
        .expect("embedded network rules");
    engine
}
pub fn local(host: &str) -> bool {
    matches!(
        host.trim_end_matches('.'),
        "localhost" | "127.0.0.1" | "[::1]"
    )
}
pub fn site(page: &str) -> Option<String> {
    let u = crate::web(page)?;
    Some(u.host_str()?.trim_end_matches('.').to_owned())
}
pub fn extension_url(value: &str) -> bool {
    value
        .get(.."chrome-extension://".len())
        .is_some_and(|s| s.eq_ignore_ascii_case("chrome-extension://"))
}
pub fn intercept_view(urban: bool, source: &str) -> bool {
    !urban && !extension_url(source)
}
fn captcha(url: &Url) -> bool {
    let Some(host) = url.host_str().map(|s| s.trim_end_matches('.')) else {
        return false;
    };
    let domain =
        |base: &str| host == base || host.strip_suffix(base).is_some_and(|s| s.ends_with('.'));
    url.scheme() == "https"
        && (host == "challenges.cloudflare.com"
            || [
                "recaptcha.net",
                "hcaptcha.com",
                "arkoselabs.com",
                "funcaptcha.com",
            ]
            .into_iter()
            .any(domain)
            || ((domain("google.com") || domain("gstatic.com"))
                && (url.path() == "/recaptcha" || url.path().starts_with("/recaptcha/"))))
}
fn plain_allowed(dest: &Url, plain: Option<&str>) -> bool {
    let Some(allowed) = plain.and_then(|s| Url::parse(s).ok()) else {
        return false;
    };
    allowed.scheme() == "http"
        && dest.scheme() == "http"
        && allowed.host_str().is_some()
        && allowed.host_str() == dest.host_str()
}
pub struct Guard {
    engine: OnceCell<Engine>,
    allowed: RefCell<BTreeSet<String>>,
    path: PathBuf,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Block,
    Insecure,
}
impl Guard {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("allowed-sites.txt");
        let allowed = fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .take(4096)
            .map(str::to_string)
            .collect();
        Self {
            path,
            allowed: RefCell::new(allowed),
            engine: OnceCell::new(),
        }
    }
    pub fn enabled(&self, host: &str) -> bool {
        !local(host) && !self.allowed.borrow().contains(host)
    }
    pub fn toggle(&self, page: &str) -> std::io::Result<()> {
        let Some(host) = site(page).filter(|h| !local(h)) else {
            return Ok(());
        };
        let mut list = self.allowed.borrow().clone();
        if !list.remove(&host) {
            list.insert(host);
        }
        crate::replace(
            &self.path,
            list.iter()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
                .as_bytes(),
        )?;
        self.allowed.replace(list);
        Ok(())
    }
    pub fn decide(
        &self,
        page: &str,
        url: &str,
        kind: &str,
        method: &str,
        plain: Option<&str>,
    ) -> Decision {
        if extension_url(page) || extension_url(url) {
            return Decision::Allow;
        }
        let Ok(dest) = Url::parse(url) else {
            return Decision::Insecure;
        };
        if dest.host_str().is_some_and(local) {
            return Decision::Allow;
        }
        if dest.scheme() == "http" && !plain_allowed(&dest, plain) {
            return Decision::Insecure;
        }
        if captcha(&dest)
            || !matches!(dest.scheme(), "http" | "https")
            || !site(page).is_some_and(|s| self.enabled(&s))
        {
            return Decision::Allow;
        }
        let Ok(request) = Request::new(url, page, kind, method) else {
            return Decision::Allow;
        };
        if self
            .engine
            .get_or_init(engine)
            .check_network_request(&request)
            .should_block()
        {
            Decision::Block
        } else {
            Decision::Allow
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captcha_bypasses_rules_only_at_provider_boundaries() {
        let guard = Guard::load(Path::new("."));
        let check =
            |url: &str| guard.decide("https://login.example.org", url, "sub_frame", "GET", None);
        for path in [
            "challenges.cloudflare.com/turnstile/v0/api.js",
            "www.recaptcha.net/recaptcha/api.js",
            "www.google.com/recaptcha/api2/anchor",
            "www.gstatic.com/recaptcha/releases/a.js",
            "hcaptcha.com",
            "js.hcaptcha.com/1/api.js",
            "newassets.hcaptcha.com/captcha",
            "client-api.arkoselabs.com/fc/api",
            "funcaptcha.com/",
        ] {
            assert_eq!(check(&format!("https://{path}")), Decision::Allow);
        }
        assert!(guard.engine.get().is_none());
        assert_eq!(check("http://js.hcaptcha.com/"), Decision::Insecure);
        for path in [
            "fakehcaptcha.com",
            "recaptcha.net.attacker.org",
            "challenges.cloudflare.com.evil.com",
            "google.com/recaptcha-ads",
            "gstatic.com/ads?x=/recaptcha/",
            "google.com/recaptcha/../ads",
        ] {
            assert!(!captcha(&Url::parse(&format!("https://{path}")).unwrap()));
        }
    }
    #[test]
    fn extensions_and_urban_never_reach_the_engine() {
        let guard = Guard::load(Path::new("."));
        for (page, resource) in [
            (crate::urban::PANEL, "http://ad.doubleclick.net/x"),
            ("https://test.org", "CHROME-EXTENSION://abc/app.js"),
            (crate::urban::PANEL, "https://ad.doubleclick.net/test"),
        ] {
            assert_eq!(
                guard.decide(page, resource, "script", "GET", None),
                Decision::Allow
            );
        }
        assert!(!intercept_view(true, "https://test.org"));
        assert!(!intercept_view(false, crate::urban::PANEL));
        assert!(intercept_view(
            false,
            "https://test.org/chrome-extension://"
        ));
        assert!(guard.engine.get().is_none());
    }
    #[test]
    fn loopback_bypasses_source_and_destination_without_engine() {
        let guard = Guard::load(Path::new("."));
        for host in ["localhost", "127.0.0.1", "[::1]"] {
            let local = format!("http://{host}:5173/");
            assert_eq!(
                guard.decide(
                    &local,
                    "https://doubleclick.net/ad.js",
                    "script",
                    "GET",
                    None
                ),
                Decision::Allow
            );
            assert_eq!(
                guard.decide("https://site.test/", &local, "xmlhttprequest", "GET", None),
                Decision::Allow
            );
        }
        assert!(guard.engine.get().is_none());
    }
    #[test]
    fn network_rules_and_profile_allowlist_do_not_weaken_transport() {
        let dir = std::env::temp_dir().join(format!("gio-test-filter-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let guard = Guard::load(&dir);
        let page = "https://docs.example.org/a";
        let check = |guard: &Guard, source, url| guard.decide(source, url, "script", "GET", None);
        for ad in [
            "https://www.google-analytics.com/analytics.js",
            "https://ad.doubleclick.net/x",
        ] {
            assert_eq!(check(&guard, page, ad), Decision::Block);
            assert_eq!(
                check(&guard, "https://localhost.evil.com", ad),
                Decision::Block
            );
            assert_eq!(
                check(&guard, page, "https://docs.example.org/app.js"),
                Decision::Allow
            );
        }
        guard.toggle(page).unwrap();
        let loaded = Guard::load(&dir);
        assert_eq!(
            check(&loaded, page, "https://ad.doubleclick.net/x"),
            Decision::Allow
        );
        assert_eq!(check(&loaded, page, "http://bad.test/"), Decision::Insecure);
        assert_eq!(
            loaded.decide(
                page,
                "http://bad.test/a",
                "script",
                "GET",
                Some("http://bad.test")
            ),
            Decision::Allow
        );
        assert_eq!(
            loaded.decide(
                page,
                "http://bad.test:500/a",
                "script",
                "GET",
                Some("http://bad.test")
            ),
            Decision::Allow
        );
        assert_eq!(
            loaded.decide(
                "http://13.209.218.138:30000/",
                "http://13.209.218.138:30183/api/public/captcha/image",
                "xmlhttprequest",
                "GET",
                Some("http://13.209.218.138:30000")
            ),
            Decision::Allow
        );
        assert_eq!(
            loaded.decide(
                page,
                "http://other.test/a",
                "script",
                "GET",
                Some("http://bad.test")
            ),
            Decision::Insecure
        );
        assert!(loaded.enabled("other.example.org"));
        loaded.toggle(page).unwrap();
        assert!(loaded.enabled("docs.example.org"));
        fs::remove_dir_all(dir).unwrap();
    }
}
