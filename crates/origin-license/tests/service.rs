use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signer, SigningKey};
use origin_domain::{AppError, Result};
use origin_http::testing::MockHttpClient;
use origin_license::{
    Access, FileLicenseStore, HttpLicenseServer, LicenseChange, LicenseConfig, LicenseService,
    LicenseStore, StoredLicense,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use time::{Duration, OffsetDateTime};

const SECRET: [u8; 32] = [7; 32];
const TRIAL: i64 = 30;

fn public_key() -> String {
    URL_SAFE_NO_PAD.encode(SigningKey::from_bytes(&SECRET).verifying_key().as_bytes())
}

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("origin-license-{}", uuid::Uuid::new_v4()))
}

/// As the license server writes it (`Date.toISOString()`): milliseconds and `Z`.
fn instant_in(offset: Duration) -> String {
    (OffsetDateTime::now_utc() + offset)
        .format(time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z"
        ))
        .unwrap()
}

fn sign(payload: &serde_json::Value, secret: [u8; 32]) -> String {
    let payload = payload.to_string();
    let signature = SigningKey::from_bytes(&secret).sign(payload.as_bytes());
    format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(payload),
        URL_SAFE_NO_PAD.encode(signature.to_bytes())
    )
}

fn payload(device: &str, refresh_after: Duration) -> serde_json::Value {
    serde_json::json!({
        "v": 1,
        "license_id": "lic-1",
        "tool": "demo",
        "customer": "Beispiel GmbH",
        "device_id": device,
        "seats": 3,
        "expires_on": null,
        "updates_until": "2027-12-31",
        "issued_at": instant_in(Duration::ZERO),
        "refresh_after": instant_in(refresh_after),
        "valid_until": instant_in(Duration::days(30)),
    })
}

fn document(device: &str) -> String {
    sign(&payload(device, Duration::days(7)), SECRET)
}

fn answer(document: &str) -> String {
    serde_json::json!({ "document": document }).to_string()
}

/// A shared store in memory, recording what was recorded.
#[derive(Debug, Default)]
struct MemoryStore {
    stored: Mutex<StoredLicense>,
    changes: Mutex<Vec<LicenseChange>>,
}

#[async_trait]
impl LicenseStore for MemoryStore {
    async fn load(&self) -> Result<StoredLicense> {
        let mut stored = self.stored.lock().unwrap();
        stored
            .trial_started
            .get_or_insert_with(OffsetDateTime::now_utc);
        Ok(stored.clone())
    }

    async fn save_key(&self, key: Option<&str>) -> Result<()> {
        self.stored.lock().unwrap().key = key.map(str::to_owned);
        Ok(())
    }

    async fn record(&self, change: LicenseChange, _actor: &str) -> Result<()> {
        self.changes.lock().unwrap().push(change);
        Ok(())
    }
}

struct Setup {
    store: Arc<MemoryStore>,
    http: Arc<MockHttpClient>,
    dir: PathBuf,
    service: LicenseService,
}

fn config() -> LicenseConfig {
    LicenseConfig::new("demo", public_key(), "1.2.3")
        .with_server("https://licenses.test/")
        .with_trial_days(TRIAL)
}

async fn setup() -> Setup {
    let store = Arc::new(MemoryStore::default());
    let http = Arc::new(MockHttpClient::new());
    let dir = temp_dir();
    let service = open(&store, &http, &dir, config()).await;
    Setup {
        store,
        http,
        dir,
        service,
    }
}

async fn open(
    store: &Arc<MemoryStore>,
    http: &Arc<MockHttpClient>,
    dir: &std::path::Path,
    config: LicenseConfig,
) -> LicenseService {
    let server = Arc::new(HttpLicenseServer::new(http.clone(), &config.server));
    let service = LicenseService::new(config, store.clone(), server, dir.to_path_buf()).unwrap();
    service.load().await.unwrap();
    service
}

fn device(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("device-id")).unwrap()
}

async fn licensed() -> Setup {
    let s = setup().await;
    // The device id is made on the first call; ask once to learn it.
    s.http
        .push_json(404, r#"{"error":"unknown_key","message":"Unbekannt."}"#);
    let _ = s.service.set_key("x", "admin").await;
    s.http.push_json(200, &answer(&document(&device(&s.dir))));
    s.service.set_key("demo-aaaa bbbb", "admin").await.unwrap();
    s
}

#[tokio::test]
async fn a_new_installation_starts_its_trial() {
    let s = setup().await;
    let status = s.service.status();
    assert_eq!(status.access, Access::Trial);
    assert_eq!(status.trial_days_left, Some(TRIAL));
    assert!(s.service.ensure_full().is_ok());
    assert!(s.service.unlocks("pro"));
    assert!(s.service.update_credential().is_none());
}

#[tokio::test]
async fn without_a_trial_it_is_restricted_from_the_start() {
    let store = Arc::new(MemoryStore::default());
    let http = Arc::new(MockHttpClient::new());
    let config = LicenseConfig::new("demo", public_key(), "1.2.3");
    let service = open(&store, &http, &temp_dir(), config).await;
    assert_eq!(service.access(), Access::Restricted);
    assert!(matches!(
        service.ensure_full(),
        Err(AppError::Permission(_))
    ));
    assert!(!service.unlocks("pro"));
}

#[tokio::test]
async fn after_the_trial_it_is_restricted() {
    let s = setup().await;
    s.store.stored.lock().unwrap().trial_started =
        Some(OffsetDateTime::now_utc() - Duration::days(TRIAL));
    // A fresh workstation directory: only the shared start counts.
    let other = open(&s.store, &s.http, &temp_dir(), config()).await;
    assert_eq!(other.access(), Access::Restricted);
    assert_eq!(other.status().trial_days_left, Some(0));
    assert!(other.ensure_full().is_err());
}

#[tokio::test]
async fn emptying_the_shared_store_does_not_start_a_new_trial() {
    let s = setup().await;
    let early = OffsetDateTime::now_utc() - Duration::days(TRIAL);
    std::fs::write(
        s.dir.join("trial"),
        early
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap(),
    )
    .unwrap();
    s.store.stored.lock().unwrap().trial_started = None;
    let again = open(&s.store, &s.http, &s.dir, config()).await;
    assert_eq!(again.access(), Access::Restricted);
}

#[tokio::test]
async fn a_key_licenses_the_workstation_and_is_kept() {
    let s = licensed().await;
    let status = s.service.status();
    assert_eq!(status.access, Access::Licensed);
    assert_eq!(status.customer.as_deref(), Some("Beispiel GmbH"));
    assert_eq!(status.features, None);
    assert!(s.service.unlocks("anything"));
    assert!(s.service.update_credential().is_some());
    assert_eq!(
        s.store.stored.lock().unwrap().key.as_deref(),
        Some("DEMO-AAAABBBB")
    );
    assert!(
        s.store
            .changes
            .lock()
            .unwrap()
            .contains(&LicenseChange::KeySet)
    );
    let request = s.http.last_request().unwrap();
    assert_eq!(request.url, "https://licenses.test/v1/activate");
    let body: serde_json::Value = serde_json::from_slice(request.body.as_deref().unwrap()).unwrap();
    assert_eq!(body["tool"], "demo");
    assert_eq!(body["app_version"], "1.2.3");
    // A restart keeps the license offline.
    let again = open(&s.store, &s.http, &s.dir, config()).await;
    assert_eq!(again.access(), Access::Licensed);
}

#[tokio::test]
async fn features_limit_what_a_license_unlocks() {
    let s = setup().await;
    s.http.push_json(404, r#"{"error":"unknown_key"}"#);
    let _ = s.service.set_key("x", "admin").await;
    let mut body = payload(&device(&s.dir), Duration::days(7));
    body["features"] = serde_json::json!(["export"]);
    s.http.push_json(200, &answer(&sign(&body, SECRET)));
    s.service.set_key("DEMO-1", "admin").await.unwrap();
    assert!(s.service.unlocks("export"));
    assert!(!s.service.unlocks("pro"));
    assert!(s.service.ensure_feature("export").is_ok());
    assert!(matches!(
        s.service.ensure_feature("pro"),
        Err(AppError::Permission(_))
    ));
}

#[tokio::test]
async fn a_document_signed_by_someone_else_is_refused() {
    let s = setup().await;
    s.http.push_json(404, r#"{"error":"unknown_key"}"#);
    let _ = s.service.set_key("x", "admin").await;
    let forged = sign(&payload(&device(&s.dir), Duration::days(7)), [9; 32]);
    s.http.push_json(200, &answer(&forged));
    assert!(s.service.set_key("DEMO-1", "admin").await.is_err());
    assert_eq!(s.service.access(), Access::Trial);
    assert_eq!(s.store.stored.lock().unwrap().key, None);
}

#[tokio::test]
async fn a_document_for_another_workstation_or_tool_is_refused() {
    let s = setup().await;
    s.http.push_json(200, &answer(&document("someone-else")));
    assert!(s.service.set_key("DEMO-1", "admin").await.is_err());
    let mut body = payload(&device(&s.dir), Duration::days(7));
    body["tool"] = "other".into();
    s.http.push_json(200, &answer(&sign(&body, SECRET)));
    assert!(s.service.set_key("DEMO-1", "admin").await.is_err());
    assert_eq!(s.service.access(), Access::Trial);
}

#[tokio::test]
async fn a_refused_key_is_not_kept_and_says_why() {
    let s = setup().await;
    s.http.push_json(
        403,
        r#"{"error":"revoked","message":"Diese Lizenz wurde widerrufen."}"#,
    );
    let error = s.service.set_key("DEMO-1", "admin").await.unwrap_err();
    assert!(
        matches!(error, AppError::Permission(message) if message == "Diese Lizenz wurde widerrufen.")
    );
    assert_eq!(s.store.stored.lock().unwrap().key, None);
    assert_eq!(
        s.service.status().problem.as_deref(),
        Some("Diese Lizenz wurde widerrufen.")
    );
}

#[tokio::test]
async fn sync_refreshes_when_due_and_a_revoked_license_ends_here() {
    let s = licensed().await;
    // Not due: no call.
    s.service.sync().await.unwrap();
    s.http.assert_all_consumed();
    let due = sign(&payload(&device(&s.dir), Duration::days(-1)), SECRET);
    std::fs::write(s.dir.join("license.txt"), &due).unwrap();
    let again = open(&s.store, &s.http, &s.dir, config()).await;
    s.http
        .push_json(403, r#"{"error":"revoked","message":"Widerrufen."}"#);
    s.http
        .push_json(403, r#"{"error":"revoked","message":"Widerrufen."}"#);
    assert!(again.sync().await.is_err());
    assert_eq!(again.access(), Access::Trial);
    assert!(!s.dir.join("license.txt").exists());
}

#[tokio::test]
async fn without_an_answer_the_document_keeps_counting() {
    let s = licensed().await;
    let due = sign(&payload(&device(&s.dir), Duration::days(-1)), SECRET);
    std::fs::write(s.dir.join("license.txt"), &due).unwrap();
    let again = open(&s.store, &s.http, &s.dir, config()).await;
    s.http.push_error(AppError::Offline("no network".into()));
    assert!(again.sync().await.is_err());
    assert_eq!(again.access(), Access::Licensed);
}

#[tokio::test]
async fn a_clock_turned_back_ends_trial_and_license_until_corrected() {
    let s = licensed().await;
    let future = OffsetDateTime::now_utc() + Duration::days(10);
    std::fs::write(
        s.dir.join("seen"),
        future
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap(),
    )
    .unwrap();
    let again = open(&s.store, &s.http, &s.dir, config()).await;
    let status = again.status();
    assert_eq!(status.access, Access::Restricted);
    assert!(status.problem.is_some());
}

#[tokio::test]
async fn removing_the_key_gives_the_seat_back() {
    let s = licensed().await;
    s.http.push_json(200, r#"{"ok":true}"#);
    s.service.remove_key("admin").await.unwrap();
    assert_eq!(
        s.http.last_request().unwrap().url,
        "https://licenses.test/v1/deactivate"
    );
    assert_eq!(s.service.access(), Access::Trial);
    assert_eq!(s.store.stored.lock().unwrap().key, None);
    assert!(!s.dir.join("license.txt").exists());
}

fn workstation(id: &str, this: bool) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "name": format!("PC {id}"),
        "app_version": "1.2.3",
        "activated_at": instant_in(Duration::days(-3)),
        "last_seen_at": instant_in(Duration::ZERO),
        "overbooked_until": null,
        "this": this,
    })
}

#[tokio::test]
async fn workstations_are_listed_and_one_can_be_released() {
    let s = licensed().await;
    let list = serde_json::json!([workstation("a", true), workstation("b", false)]);
    s.http.push_json(
        200,
        &serde_json::json!({ "document": document(&device(&s.dir)), "workstations": list })
            .to_string(),
    );
    let listed = s.service.workstations().await.unwrap();
    assert_eq!(listed.len(), 2);
    s.http.push_json(
        200,
        &serde_json::json!({ "workstations": [workstation("a", true)] }).to_string(),
    );
    let after = s.service.release("b", "admin").await.unwrap();
    assert_eq!(after.len(), 1);
    assert!(
        s.store
            .changes
            .lock()
            .unwrap()
            .contains(&LicenseChange::WorkstationReleased {
                name: "PC b".into()
            })
    );
}

#[tokio::test]
async fn a_refusal_for_want_of_seats_still_lists_the_workstations() {
    let s = setup().await;
    s.http.push_json(
        409,
        &serde_json::json!({
            "error": "seats_exhausted",
            "message": "Alle Arbeitsplätze belegt.",
            "workstations": [workstation("a", false)],
        })
        .to_string(),
    );
    assert!(s.service.set_key("DEMO-1", "admin").await.is_err());
    s.store.stored.lock().unwrap().key = Some("DEMO-1".into());
    s.http.push_json(
        409,
        &serde_json::json!({
            "error": "seats_exhausted",
            "message": "Alle Arbeitsplätze belegt.",
            "workstations": [workstation("a", false)],
        })
        .to_string(),
    );
    let listed = s.service.workstations().await.unwrap();
    assert_eq!(listed.len(), 1);
}

#[tokio::test]
async fn the_file_store_keeps_key_and_trial() {
    let path = temp_dir().join("license.json");
    let store = FileLicenseStore::new(&path);
    let first = store.load().await.unwrap();
    assert!(first.trial_started.is_some());
    store.save_key(Some("DEMO-1")).await.unwrap();
    let again = FileLicenseStore::new(&path).load().await.unwrap();
    assert_eq!(again.key.as_deref(), Some("DEMO-1"));
    assert_eq!(again.trial_started, first.trial_started);
}

async fn licensed_with(extra: serde_json::Value) -> Setup {
    let s = setup().await;
    s.http.push_json(404, r#"{"error":"unknown_key"}"#);
    let _ = s.service.set_key("x", "admin").await;
    let mut body = payload(&device(&s.dir), Duration::days(7));
    for (name, value) in extra.as_object().unwrap() {
        body[name] = value.clone();
    }
    s.http.push_json(200, &answer(&sign(&body, SECRET)));
    s.service.set_key("DEMO-1", "admin").await.unwrap();
    s
}

#[tokio::test]
async fn a_license_covers_the_versions_up_to_its_cap() {
    // The application is 1.2.3.
    for cap in ["1", "1.2", "1.2.3", "2", "1.9"] {
        let s = licensed_with(serde_json::json!({ "max_version": cap })).await;
        assert!(s.service.is_licensed(), "cap {cap}");
        assert_eq!(s.service.status().max_version.as_deref(), Some(cap));
    }
}

#[tokio::test]
async fn a_newer_version_than_the_cap_falls_back_to_the_trial_and_says_why() {
    for cap in ["0", "1.1", "1.2.2"] {
        let s = licensed_with(serde_json::json!({ "max_version": cap })).await;
        let status = s.service.status();
        assert_eq!(status.access, Access::Trial, "cap {cap}");
        assert!(
            status.problem.unwrap().contains(cap),
            "the message names the cap {cap}"
        );
        assert!(
            s.service.unlocks("anything"),
            "the trial unlocks everything"
        );
    }
}

#[tokio::test]
async fn the_status_counts_the_days_to_the_end_of_the_license() {
    let in_ten_days = (OffsetDateTime::now_utc() + Duration::days(10))
        .date()
        .to_string();
    let s = licensed_with(serde_json::json!({ "expires_on": in_ten_days })).await;
    assert_eq!(s.service.status().expires_in_days, Some(10));
    let s = licensed().await;
    assert_eq!(s.service.status().expires_in_days, None);
}
