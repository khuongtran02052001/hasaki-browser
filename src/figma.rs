//! Narrow policy for retaining Figma's Google sign-in popup relationship.
use crate::{origin, web};
use url::Url;

fn figma_origin(url: &str) -> bool {
    matches!(url, "https://www.figma.com" | "https://figma.com")
}

/// The caller must also check the initiating frame and user gesture. Figma
/// can open a blank window synchronously and navigate it after the click.
pub fn popup(opener: &str, target: &str) -> bool {
    origin(opener).as_deref().is_some_and(figma_origin) && sign_in_target(target)
}

pub fn sign_in_target(target: &str) -> bool {
    if matches!(target, "" | "about:blank") {
        return true;
    }
    let Some(url) = web(target) else { return false };
    let site = url.origin().ascii_serialization();
    if site == "https://accounts.google.com" {
        return true;
    }
    let path = url
        .path()
        .strip_prefix("/api/")
        .unwrap_or_else(|| url.path().trim_start_matches('/'));
    let entry = path.split('/').next().unwrap_or_default();
    figma_origin(&site)
        && (matches!(
            entry,
            "login" | "signup" | "auth" | "sso" | "oauth" | "google_sso" | "google"
        ) || entry.ends_with("_google_sso"))
}

pub fn callback(url: &str) -> bool {
    web(url).as_ref().is_some_and(is_callback)
}

pub(super) fn is_callback(url: &Url) -> bool {
    url.path().trim_end_matches('/') == "/finish_google_sso"
        && figma_origin(&url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{history_url, private_page, queue_url};

    const OPENER: &str = "https://www.figma.com/login";
    const GOOGLE: &str = "https://accounts.google.com/o/oauth2/v2/auth";

    #[test]
    fn popup_checks_both_origins_and_accepts_a_blank_first_step() {
        for opener in [OPENER, "https://figma.com/", "https://WWW.FIGMA.COM:443/"] {
            for target in [
                "",
                "about:blank",
                GOOGLE,
                OPENER,
                "https://figma.com/start_google_sso",
                "https://www.figma.com/api/google_sso",
            ] {
                assert!(popup(opener, target));
            }
        }
        for untrusted in [
            "http://www.figma.com/",
            "https://www.figma.com:444/",
            "https://www.figma.com.evil.test/",
            "https://www.figma.com@evil.test/",
            "https://user@www.figma.com/",
            "https://evil.test/?redirect_uri=https://www.figma.com/",
            "https://sub.figma.com/",
        ] {
            assert!(!popup(untrusted, GOOGLE));
            assert!(!popup(untrusted, "about:blank"));
            assert!(!popup(OPENER, untrusted));
        }
        for target in [
            "https://www.figma.com/design/file?next=/finish_google_sso",
            "https://www.figma.com/file/google_sso",
            "https://www.figma.com/",
            "https://accounts.google.com.evil.test/",
            "https://accounts.google.com:8443/",
            "https://user@accounts.google.com/",
            "https://evil.test/?continue=https://accounts.google.com/",
            "javascript:void(0)",
            "data:text/html,blank",
        ] {
            assert!(!popup(OPENER, target));
            assert!(!sign_in_target(target));
        }
        assert!(!popup(GOOGLE, OPENER));
    }

    #[test]
    fn callback_stays_out_of_history_recents_and_queue() {
        for url in [
            "https://www.figma.com/finish_google_sso?state=example&code=fake#fragment",
            "https://figma.com/finish_google_sso/",
            "https://www.figma.com/finish_google_sso#error",
        ] {
            assert!(callback(url));
            assert!(private_page(url));
            assert!(history_url(url).is_none());
            assert!(queue_url(url, std::iter::empty::<&str>()).is_none());
        }
        for url in [
            "https://www.figma.com/finish_google_sso_preview",
            "https://www.figma.com/design/file?redirect=/finish_google_sso",
            "https://www.figma.com.evil.test/finish_google_sso",
            "https://www.figma.com:444/finish_google_sso",
        ] {
            assert!(!callback(url));
        }
        assert!(!private_page("https://www.figma.com/design/file"));
    }
}
