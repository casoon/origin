use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use origin_domain::{AppError, Result};
use serde::Deserialize;
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime};

/// The signed payload of a license document (version 1):
/// `base64url(JSON).base64url(Ed25519 signature over the JSON bytes)`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LicenseDocument {
    pub license_id: String,
    pub tool: String,
    pub customer: String,
    pub device_id: String,
    pub seats: Option<i64>,
    /// Last day of use, `YYYY-MM-DD`.
    pub expires_on: Option<String>,
    /// Releases dated later are not offered, `YYYY-MM-DD`.
    pub updates_until: Option<String>,
    /// The highest application version the license covers: `"1"` is every 1.x.y, `"1.4"` up to
    /// 1.4.x; `None`: every version.
    #[serde(default)]
    pub max_version: Option<String>,
    pub refresh_after: String,
    pub valid_until: String,
    /// Set while this workstation is beyond the license's seats.
    #[serde(default)]
    pub overbooked_until: Option<String>,
    /// What the license unlocks; `None`: everything.
    #[serde(default)]
    pub features: Option<Vec<String>>,
}

impl LicenseDocument {
    /// The payload if `raw` is signed by `key`. Tool, workstation and time are the caller's
    /// to judge.
    pub fn verify(raw: &str, key: &VerifyingKey) -> Option<Self> {
        let (body, signature) = raw.trim().split_once('.')?;
        let body = URL_SAFE_NO_PAD.decode(body).ok()?;
        let signature: [u8; 64] = URL_SAFE_NO_PAD.decode(signature).ok()?.try_into().ok()?;
        key.verify(&body, &Signature::from_bytes(&signature)).ok()?;
        serde_json::from_slice(&body).ok()
    }

    /// Within its validity and not past the last day of use.
    pub fn usable_at(&self, now: OffsetDateTime) -> bool {
        let in_time = instant(&self.valid_until).is_some_and(|until| until > now);
        let not_expired = self
            .expires_on
            .as_deref()
            .and_then(day)
            .is_none_or(|last| last >= now.date());
        in_time && not_expired
    }

    /// Whether the license covers `app_version`. A version that is not numeric (a development
    /// build) is covered; the cap only ever restricts a version it can compare.
    pub fn covers_version(&self, app_version: &str) -> bool {
        let (Some(cap), Some(app)) = (
            self.max_version.as_deref().and_then(numbers),
            numbers(app_version),
        ) else {
            return true;
        };
        let mut app = app;
        app.resize(cap.len().max(app.len()), 0);
        app[..cap.len()] <= cap[..]
    }

    /// Time to ask the server for a fresh document.
    pub fn refresh_due(&self, now: OffsetDateTime) -> bool {
        instant(&self.refresh_after).is_none_or(|after| after <= now)
    }

    /// Whether the license unlocks `feature` (a license without a list unlocks everything).
    pub fn unlocks(&self, feature: &str) -> bool {
        self.features
            .as_ref()
            .is_none_or(|features| features.iter().any(|entry| entry == feature))
    }
}

/// `1.4.2-beta+7` as `[1, 4, 2]`; `None` if any part is not a number.
fn numbers(version: &str) -> Option<Vec<u64>> {
    let core = version.split(['-', '+']).next()?;
    core.split('.').map(|part| part.parse().ok()).collect()
}

pub(crate) fn verifying_key(encoded: &str) -> Result<VerifyingKey> {
    let bytes: [u8; 32] = URL_SAFE_NO_PAD
        .decode(encoded)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| AppError::internal("public license key is not 32 bytes"))?;
    VerifyingKey::from_bytes(&bytes).map_err(|error| AppError::internal(error.to_string()))
}

pub(crate) fn instant(value: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(value, &Rfc3339).ok()
}

pub(crate) fn day(value: &str) -> Option<Date> {
    Date::parse(
        value,
        &time::macros::format_description!("[year]-[month]-[day]"),
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::numbers;

    #[test]
    fn versions_are_read_without_pre_release_or_build() {
        assert_eq!(numbers("1.4.2-beta+7"), Some(vec![1, 4, 2]));
        assert_eq!(numbers("2"), Some(vec![2]));
        assert_eq!(numbers("dev"), None);
        assert_eq!(numbers("1."), None);
    }
}
