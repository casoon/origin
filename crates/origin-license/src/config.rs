use std::time::Duration;

/// The license server CASOON's tools use.
pub const DEFAULT_SERVER: &str = "https://licenses.casoon.de";

/// What an application hardcodes about its license.
#[derive(Debug, Clone)]
pub struct LicenseConfig {
    /// The tool id at the license server, e.g. `avilo`; the document must name it.
    pub tool: String,
    /// Base URL of the license server; [`DEFAULT_SERVER`] unless changed.
    pub server: String,
    /// Public half of the server's Ed25519 signing key, 32 bytes base64url.
    pub public_key: String,
    /// Sent to the server with every call, shown in the workstation list.
    pub app_version: String,
    /// Days of full use without a license, counted from the first start; `None`: no trial,
    /// restricted until licensed.
    pub trial_days: Option<i64>,
    /// How often [`crate::run_sync_loop`] looks whether the document needs refreshing (the
    /// server is only asked when it does).
    pub check_interval: Duration,
    /// The few texts people see; German by default.
    pub texts: LicenseTexts,
}

impl LicenseConfig {
    pub fn new(
        tool: impl Into<String>,
        public_key: impl Into<String>,
        app_version: impl Into<String>,
    ) -> Self {
        Self {
            tool: tool.into(),
            server: DEFAULT_SERVER.to_owned(),
            public_key: public_key.into(),
            app_version: app_version.into(),
            trial_days: None,
            check_interval: Duration::from_secs(15 * 60),
            texts: LicenseTexts::default(),
        }
    }

    #[must_use]
    pub fn with_server(mut self, server: impl Into<String>) -> Self {
        self.server = server.into().trim_end_matches('/').to_owned();
        self
    }

    #[must_use]
    pub fn with_trial_days(mut self, days: i64) -> Self {
        self.trial_days = Some(days);
        self
    }

    #[must_use]
    pub fn with_check_interval(mut self, interval: Duration) -> Self {
        self.check_interval = interval;
        self
    }

    #[must_use]
    pub fn with_texts(mut self, texts: LicenseTexts) -> Self {
        self.texts = texts;
        self
    }
}

/// Messages for people. The server's refusals come with their own (German) message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenseTexts {
    pub empty_key: String,
    pub no_key: String,
    pub invalid_document: String,
    pub refused: String,
    /// Why [`crate::LicenseService::ensure_full`] refuses.
    pub restricted: String,
    /// Why [`crate::LicenseService::ensure_feature`] refuses.
    pub feature_missing: String,
    /// A license is present but does not cover this version; `{version}` is its highest one.
    pub version_not_covered: String,
    /// The system clock is earlier than a time this installation has already seen.
    pub clock_back: String,
}

impl Default for LicenseTexts {
    fn default() -> Self {
        Self::german()
    }
}

impl LicenseTexts {
    pub fn german() -> Self {
        Self {
            empty_key: "Bitte einen Lizenzschlüssel eingeben.".into(),
            no_key: "Es ist kein Lizenzschlüssel eingetragen.".into(),
            invalid_document: "Die Lizenzdatei ist ungültig.".into(),
            refused: "Der Lizenzserver lehnt den Schlüssel ab.".into(),
            restricted: "Ohne gültige Lizenz steht diese Funktion nicht zur Verfügung \
                         (Einstellungen → Lizenz)."
                .into(),
            feature_missing: "Diese Funktion ist in der Lizenz nicht enthalten.".into(),
            version_not_covered: "Die Lizenz gilt bis Version {version}; für diese Version \
                                  bitte ein Update erwerben."
                .into(),
            clock_back: "Die Uhrzeit des Computers liegt vor einer bereits gesehenen Zeit; \
                         bitte Datum und Uhrzeit prüfen."
                .into(),
        }
    }

    pub fn english() -> Self {
        Self {
            empty_key: "Please enter a license key.".into(),
            no_key: "No license key has been entered.".into(),
            invalid_document: "The license file is invalid.".into(),
            refused: "The license server refuses the key.".into(),
            restricted: "This needs a valid license (Settings → License).".into(),
            feature_missing: "This feature is not part of the license.".into(),
            version_not_covered: "The license covers versions up to {version}; \
                                  this version needs an upgrade."
                .into(),
            clock_back: "The computer's clock is earlier than a time already seen; \
                         please check date and time."
                .into(),
        }
    }
}
