use ctxpane::config::Config;
use ctxpane::model::ClipboardEvent;
use ctxpane::privacy::{PrivacyDecision, PrivacyPipeline};

#[test]
fn concealed_helper_detects_kde_hint() {
    let types = "text/plain\ntext/plain;charset=utf-8\nx-kde-passwordManagerHint\n";
    assert!(ctxpane::adapters::linux_wayland::clipboard_types_include_concealed(types));
}

#[test]
fn concealed_helper_ignores_normal_types() {
    let types = "text/plain\ntext/plain;charset=utf-8\nUTF8_STRING\n";
    assert!(!ctxpane::adapters::linux_wayland::clipboard_types_include_concealed(types));
}

#[test]
fn concealed_helper_false_for_empty() {
    assert!(!ctxpane::adapters::linux_wayland::clipboard_types_include_concealed(""));
}

#[test]
fn concealed_event_is_dropped_by_pipeline() {
    let cfg = Config::default();
    let ev = ClipboardEvent {
        source_app: "org.kde.konsole".to_string(),
        window_title: "secret".to_string(),
        mime_type: "text/plain".to_string(),
        content: Some("not secret but concealed".to_string()),
        concealed: true,
        incognito: false,
    };
    match PrivacyPipeline::new(&cfg).evaluate_clipboard(&ev) {
        PrivacyDecision::Drop(_) => {}
        other => panic!("expected Drop, got {other:?}"),
    }
}
