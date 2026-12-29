// No downloads. Supply a public Chrome Web Store package to exercise verification.
#[test]
#[ignore = "set GIO_TEST_CRX to an official Urban VPN CRX3, not included"]
fn official_crx_and_corruption() {
    let mut bytes = std::fs::read(std::env::var_os("GIO_TEST_CRX").expect(
        "GIO_TEST_CRX must point to a local Urban VPN CRX3 for this ignored integration test",
    ))
    .unwrap();
    let tmp = std::env::temp_dir().join(format!("gio-urban-{}", std::process::id()));
    let ver = gio::urban::extract(&bytes, &tmp).expect("verified package");
    println!("Verified developer + store signatures, Urban {ver}");
    assert!(tmp.join("popup/index.html").is_file());
    assert!(!tmp.join("_metadata").exists());
    let m: serde_json::Value =
        serde_json::from_slice(&std::fs::read(tmp.join("manifest.json")).unwrap()).unwrap();
    assert!(m["key"].is_string() && m["update_url"].is_null());
    std::fs::remove_dir_all(&tmp).unwrap();
    for pos in [100usize, 480, 950, bytes.len() - 2] {
        bytes[pos] ^= 1;
        assert!(gio::urban::extract(&bytes, &tmp).is_err());
        assert!(!tmp.exists());
        bytes[pos] ^= 1;
    }
}
