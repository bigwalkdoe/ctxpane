#[test]
fn denylisted_app_is_dropped() {
    let cfg = ctxpane::config::Config::default();
    let event =
        ctxpane::model::ClipboardEvent::text("com.1password.1password", "1Password", "secret");
    let d = ctxpane::privacy::PrivacyPipeline::new(&cfg).evaluate_clipboard(&event);
    assert!(matches!(d, ctxpane::privacy::PrivacyDecision::Drop(_)));
}

#[test]
fn github_pat_is_masked_by_default() {
    let cfg = ctxpane::config::Config::default();
    let event = ctxpane::model::ClipboardEvent::text(
        "com.mitchellh.ghostty",
        "zsh",
        "token ghp_abcdefghijklmnopqrstuvwxyzABCDEFGHIJ",
    );
    let d = ctxpane::privacy::PrivacyPipeline::new(&cfg).evaluate_clipboard(&event);
    match d {
        ctxpane::privacy::PrivacyDecision::Redact(text) => {
            assert!(text.contains("[REDACTED_SECRET]") && !text.contains("ghp_"))
        }
        other => panic!("unexpected {other:?}"),
    }
}
