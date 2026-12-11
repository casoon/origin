use async_trait::async_trait;
use origin_domain::{AppError, Result};
use origin_http::{HttpClient, HttpRequest};
use serde::{Deserialize, Serialize};
use std::fmt::Debug;
use std::sync::Arc;

/// The calls of the license protocol, version 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// Take a seat with the key; answers a document.
    Activate,
    /// A fresh document for an activated workstation.
    Refresh,
    /// Give this workstation's seat back.
    Deactivate,
    /// Remove another workstation (`ServerRequest::workstation`) from the license.
    Release,
}

impl Call {
    pub fn name(self) -> &'static str {
        match self {
            Self::Activate => "activate",
            Self::Refresh => "refresh",
            Self::Deactivate => "deactivate",
            Self::Release => "release",
        }
    }
}

/// The body of every call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerRequest {
    pub tool: String,
    pub key: String,
    pub device_id: String,
    pub device_name: Option<String>,
    pub app_version: Option<String>,
    pub workstation: Option<String>,
}

/// One workstation of the license, as the server lists it (unsigned, only for showing).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workstation {
    pub id: String,
    pub name: Option<String>,
    pub app_version: Option<String>,
    pub activated_at: String,
    pub last_seen_at: String,
    /// Beyond the seats until then; `None`: holds a seat.
    pub overbooked_until: Option<String>,
    /// This workstation.
    pub this: bool,
}

/// The server's answer. No answer at all (offline, 5xx) is an `Err`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Granted {
        document: Option<String>,
        workstations: Option<Vec<Workstation>>,
    },
    /// The key, the license or this workstation is not (or no longer) good.
    Refused {
        /// `unknown_key`, `revoked`, `expired`, `seats_exhausted`, `not_activated`, …
        code: Option<String>,
        /// For people.
        message: Option<String>,
        workstations: Option<Vec<Workstation>>,
    },
}

impl Reply {
    pub fn workstations(&self) -> Option<&Vec<Workstation>> {
        match self {
            Self::Granted { workstations, .. } | Self::Refused { workstations, .. } => {
                workstations.as_ref()
            }
        }
    }
}

/// Where licenses are activated. Swap it to move the server or to test without one.
#[async_trait]
pub trait LicenseServer: Debug + Send + Sync + 'static {
    async fn send(&self, call: Call, request: &ServerRequest) -> Result<Reply>;
}

/// The license protocol over HTTP: `POST {base}/v1/{call}` with [`ServerRequest`] as JSON.
#[derive(Debug, Clone)]
pub struct HttpLicenseServer {
    http: Arc<dyn HttpClient>,
    base: String,
}

impl HttpLicenseServer {
    pub fn new(http: Arc<dyn HttpClient>, base: impl Into<String>) -> Self {
        Self {
            http,
            base: base.into().trim_end_matches('/').to_owned(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct Answer {
    document: Option<String>,
    error: Option<String>,
    message: Option<String>,
    workstations: Option<Vec<Workstation>>,
}

#[async_trait]
impl LicenseServer for HttpLicenseServer {
    async fn send(&self, call: Call, request: &ServerRequest) -> Result<Reply> {
        let http = HttpRequest::post(format!("{}/v1/{}", self.base, call.name()))
            .header("accept", "application/json")
            .json(request)?;
        let response = self.http.send(http).await?;
        if response.status >= 500 {
            return Err(AppError::ExternalService(format!(
                "license server answered {}",
                response.status
            )));
        }
        if response.is_success() {
            let answer = response.json::<Answer>()?;
            return Ok(Reply::Granted {
                document: answer.document,
                workstations: answer.workstations,
            });
        }
        let answer = response.json::<Answer>().unwrap_or_default();
        Ok(Reply::Refused {
            code: answer.error,
            message: answer.message,
            workstations: answer.workstations,
        })
    }
}
