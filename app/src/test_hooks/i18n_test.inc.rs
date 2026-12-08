#[cfg(feature = "test-hooks")]
if std::env::var_os("TERMUST_I18N_TEST").is_some() {
    eprintln!(
        "termust-i18n-test: preferencias={:?} panel={:?}",
        i18n::tr("Preferences"),
        i18n::tr("File panel")
    );
    app.quit();
    return window;
}
