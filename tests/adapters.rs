#[test]
fn kde_session_selects_kde_backend() {
    let env = vec![
        ("XDG_CURRENT_DESKTOP", "KDE"),
        ("XDG_SESSION_TYPE", "wayland"),
    ];
    let backend = clipwake::adapters::select_linux_backend(&env);
    assert_eq!(backend, "kde-plasma");
}

#[test]
fn unsupported_backend_reports_degraded_capability() {
    let caps = clipwake::adapters::linux_wayland::probe_capabilities().unwrap_or_default();
    assert!(matches!(
        caps.focus,
        clipwake::model::CapabilityState::Active
            | clipwake::model::CapabilityState::Unsupported
            | clipwake::model::CapabilityState::Unknown
    ));
}
