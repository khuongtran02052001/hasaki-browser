//! WebKit's declarative subset of our compact network list.
use serde_json::json;
pub fn rules() -> String {
    let mut rules = Vec::new();
    for row in include_str!("../../assets/network.txt")
        .lines()
        .filter_map(|l| l.trim().strip_prefix("||"))
    {
        let third = row.ends_with("$third-party");
        let rule = row.trim_end_matches("$third-party");
        let end = rule.find(['^', '/']).unwrap_or(rule.len());
        let domain = rule[..end].replace('.', r"\.");
        let tail = rule[end..]
            .trim_start_matches('^')
            .replace('.', r"\.")
            .replace('*', ".*");
        let mut trigger = json!({"url-filter":format!(r"^https?://([^/]+\.)?{domain}(:[0-9]+)?/{}",tail.trim_start_matches('/')),
 "unless-domain":["localhost","127.0.0.1","[::1]","challenges.cloudflare.com","*recaptcha.net","*hcaptcha.com","*arkoselabs.com","*funcaptcha.com"]});
        if third {
            trigger["load-type"] = json!(["third-party"])
        }
        rules.push(json!({"trigger":trigger,"action":{"type":"block"}}));
    }
    // WKContentRuleList rejects the entire list if a URL filter uses alternation.
    for pattern in [
        r"^https?://localhost[:/]",
        r"^https?://127\.0\.0\.1[:/]",
        r"^https?://\[::1\][:/]",
        r"^https://([^/]+\.)?google\.com/recaptcha/",
        r"^https://([^/]+\.)?gstatic\.com/recaptcha/",
        r"^https://([^/]+\.)?challenges\.cloudflare\.com/",
        r"^https://([^/]+\.)?recaptcha\.net/",
        r"^https://([^/]+\.)?hcaptcha\.com/",
        r"^https://([^/]+\.)?arkoselabs\.com/",
        r"^https://([^/]+\.)?funcaptcha\.com/",
    ] {
        rules.push(
            json!({"trigger":{"url-filter":pattern},"action":{"type":"ignore-previous-rules"}}),
        )
    }
    json!(rules).to_string()
}
pub fn store_id(name: &str) -> [u8; 16] {
    let key = format!("HasakiBrowser/profile/{}", name.to_ascii_lowercase());
    let mut id: [u8; 16] = ring::digest::digest(&ring::digest::SHA256, key.as_bytes()).as_ref()
        [..16]
        .try_into()
        .unwrap();
    id[6] = (id[6] & 15) | 0x80;
    id[8] = (id[8] & 63) | 0x80;
    id
}
#[test]
fn isolation_and_exceptions() {
    assert_ne!(store_id("Default"), store_id("Dev"));
    assert_eq!(store_id("DEV"), store_id("dev"));
    let list: serde_json::Value = serde_json::from_str(&rules()).unwrap();
    let rules = list.as_array().unwrap();
    for rule in rules {
        let pattern = rule["trigger"]["url-filter"].as_str().unwrap();
        assert!(
            !pattern.contains('|'),
            "Unsupported WebKit filter: {pattern}"
        );
    }
    assert_eq!(
        rules
            .iter()
            .filter(|r| r["action"]["type"] == "ignore-previous-rules")
            .count(),
        10
    );
    let blocks: Vec<_> = rules
        .iter()
        .filter(|r| r["action"]["type"] == "block")
        .collect();
    assert!(blocks.len() > 20);
    assert!(
        blocks
            .iter()
            .all(|r| r["trigger"]["unless-domain"][0] == "localhost"
                && r["trigger"]["unless-domain"][3] == "challenges.cloudflare.com")
    );
}
