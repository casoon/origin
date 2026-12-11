//! Licensing for Origin applications (ADR-0035).
//!
//! An application hardcodes a [`LicenseConfig`] — its tool id, the license server's public
//! key, whether it has a trial — and gets a [`LicenseService`] that answers one question
//! everywhere: what may this installation do right now ([`Access`])?
//!
//! - A **license key** is entered once (settings → license) and kept by the application's
//!   [`LicenseStore`] (a file, or a shared database for several workstations).
//! - The workstation **activates** itself with the key at the license server and keeps the
//!   **signed license document** it gets back. The document is checked offline — signature,
//!   tool, this workstation, time — so the application works without internet until the
//!   document's `valid_until`; from `refresh_after` on it asks for a fresh one.
//! - Without a usable document the application runs as a **trial** for a number of days
//!   (optional) and then **restricted**: what that means is the application's decision —
//!   [`LicenseService::ensure_full`] and [`LicenseService::unlocks`] are the checks.
//!
//! The server is a port ([`LicenseServer`]); [`HttpLicenseServer`] speaks the fixed
//! protocol (`/v1/activate`, `/v1/refresh`, `/v1/deactivate`, `/v1/release`) at any
//! address, by default `https://licenses.casoon.de`.

mod config;
mod document;
mod local;
mod module;
mod server;
mod service;
mod store;

pub use config::{DEFAULT_SERVER, LicenseConfig, LicenseTexts};
pub use document::LicenseDocument;
pub use module::LicenseModule;
pub use server::{Call, HttpLicenseServer, LicenseServer, Reply, ServerRequest, Workstation};
pub use service::{Access, LicenseService, LicenseStatus, device_name, run_sync_loop};
pub use store::{FileLicenseStore, LicenseChange, LicenseStore, StoredLicense};
