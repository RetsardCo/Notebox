use notebox_lib::vault::win32::{
    detect_webview2_runtime_version, format_missing_webview2_message, format_runtime_startup_error,
    parse_webview2_version, WEBVIEW2_DOWNLOAD_URL,
};
use serde_json::Value;
use std::path::Path;

#[test]
fn test_parse_webview2_version_filters_sentinels_and_empty() {
    assert_eq!(parse_webview2_version(None), None);
    assert_eq!(parse_webview2_version(Some("")), None);
    assert_eq!(parse_webview2_version(Some("   \0 ")), None);
    assert_eq!(parse_webview2_version(Some("0.0.0.0")), None);
    assert_eq!(
        parse_webview2_version(Some(" 158.0.4370.61\0 ")),
        Some("158.0.4370.61".to_string())
    );
}

#[test]
fn test_detect_webview2_runtime_version_reads_live_registration() {
    let ver = detect_webview2_runtime_version();
    assert!(
        ver.is_some(),
        "Expected WebView2 Runtime version on Windows test host"
    );
    assert_ne!(ver.as_deref(), Some("0.0.0.0"));
}

#[test]
fn test_missing_webview2_and_startup_error_messages_are_actionable() {
    let installed_msg = format_missing_webview2_message(false);
    assert!(installed_msg.contains("Microsoft Edge WebView2 Runtime"));
    assert!(installed_msg.contains(WEBVIEW2_DOWNLOAD_URL));

    let portable_msg = format_missing_webview2_message(true);
    assert!(portable_msg.contains("Portable Notebox"));
    assert!(portable_msg.contains(WEBVIEW2_DOWNLOAD_URL));

    let wv2_err = format_runtime_startup_error(
        "WebView2Error(WindowsError(HRESULT(0x80070002)))",
        true,
    );
    assert!(wv2_err.contains("Microsoft Edge WebView2 Runtime"));
    assert!(wv2_err.contains(WEBVIEW2_DOWNLOAD_URL));
    assert!(wv2_err.contains("0x80070002"));

    let generic_err = format_runtime_startup_error("unexpected window failure", false);
    assert!(generic_err.contains("unexpected window failure"));
    assert!(generic_err.contains(WEBVIEW2_DOWNLOAD_URL));
}

#[test]
fn test_tauri_conf_and_nsis_phase41_packaging_invariants() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let conf_raw = std::fs::read_to_string(manifest_dir.join("tauri.conf.json")).unwrap();
    let conf: Value = serde_json::from_str(&conf_raw).unwrap();

    assert_eq!(conf["productName"].as_str(), Some("Notebox"));
    assert_eq!(conf["identifier"].as_str(), Some("com.notebox.app"));

    let bundle = &conf["bundle"];
    assert_eq!(bundle["publisher"].as_str(), Some("RetsardCo"));
    assert!(
        bundle.get("copyright").is_none(),
        "Must not invent legal copyright holder"
    );
    let targets = bundle["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].as_str(), Some("nsis"));

    assert_eq!(
        bundle["windows"]["allowDowngrades"].as_bool(),
        Some(false)
    );
    assert_eq!(
        bundle["windows"]["webviewInstallMode"]["type"].as_str(),
        Some("downloadBootstrapper")
    );
    assert_eq!(
        bundle["windows"]["nsis"]["installMode"].as_str(),
        Some("currentUser")
    );

    let english_nsh = std::fs::read_to_string(manifest_dir.join("nsis/English.nsh")).unwrap();
    assert!(english_nsh.contains("BrandingText \"Notebox by RetsardCo\""));
    assert!(english_nsh.contains("your Notebox notes vault will be kept"));
    assert!(english_nsh.contains("portableFolderConflict"));

    let hooks_nsh = std::fs::read_to_string(manifest_dir.join("nsis/hooks.nsh")).unwrap();
    assert!(hooks_nsh.contains("NSIS_HOOK_PREINSTALL"));
    assert!(hooks_nsh.contains("$INSTDIR\\portable.flag"));
}
