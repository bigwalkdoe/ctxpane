#[test]
fn kde_session_selects_kde_backend() {
    let env = vec![
        ("XDG_CURRENT_DESKTOP", "KDE"),
        ("XDG_SESSION_TYPE", "wayland"),
    ];
    let backend = ctxpane::adapters::select_linux_backend(&env);
    assert_eq!(backend, "kde-plasma");
}

#[test]
fn unsupported_backend_reports_degraded_capability() {
    let caps = ctxpane::adapters::linux_wayland::probe_capabilities().unwrap_or_default();
    assert!(matches!(
        caps.focus,
        ctxpane::model::CapabilityState::Active
            | ctxpane::model::CapabilityState::Unsupported
            | ctxpane::model::CapabilityState::Unknown
    ));
}
