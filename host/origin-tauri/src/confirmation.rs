//! Native confirmation dialog adapter for [`ConfirmationService`] (ADR-0029, #56).
//!
//! Used whenever a mutating action — notably an MCP tool at the `Commit` or `Delete`
//! permission level — requires explicit human approval.
//!
//! Fails closed in every ambiguous case:
//! - no open webview window → [`ConfirmationDecision::Denied`]
//! - user cancels or closes the dialog → [`ConfirmationDecision::Denied`]
//! - dialog callback drops without answering → [`ConfirmationDecision::Denied`]
//! - dialog does not answer within the configured timeout → [`ConfirmationDecision::Denied`]

use async_trait::async_trait;
use origin_domain::Result;
use origin_platform::{ConfirmationDecision, ConfirmationRequest, ConfirmationService};
use std::fmt;
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tokio::sync::oneshot;

/// Default maximum time to wait for a human response before failing closed.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

/// Native OS confirmation dialog backed by `tauri-plugin-dialog`.
///
/// Requires no frontend capability grant: dialogs are invoked strictly from Rust.
pub struct TauriConfirmationService<R: Runtime = tauri::Wry> {
    app: AppHandle<R>,
    timeout: Duration,
}

impl<R: Runtime> fmt::Debug for TauriConfirmationService<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TauriConfirmationService")
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

impl<R: Runtime> TauriConfirmationService<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self {
            app,
            timeout: DEFAULT_TIMEOUT,
        }
    }

    /// Override how long a dialog may stay unanswered before failing closed.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

#[async_trait]
impl<R: Runtime> ConfirmationService for TauriConfirmationService<R> {
    async fn confirm(&self, request: ConfirmationRequest) -> Result<ConfirmationDecision> {
        if self.app.webview_windows().is_empty() {
            tracing::info!(
                title = %request.title,
                "confirmation denied — no open window to show dialog"
            );
            return Ok(ConfirmationDecision::Denied);
        }

        let (tx, rx) = oneshot::channel();
        let title = request.title.clone();

        self.app
            .dialog()
            .message(request.body)
            .title(request.title)
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "Allow".to_owned(),
                "Deny".to_owned(),
            ))
            .show(move |confirmed| {
                let _ = tx.send(confirmed);
            });

        Ok(await_decision(&title, self.timeout, rx).await)
    }
}

async fn await_decision(
    title: &str,
    timeout: Duration,
    rx: oneshot::Receiver<bool>,
) -> ConfirmationDecision {
    match tokio::time::timeout(timeout, rx).await {
        Ok(Ok(true)) => {
            tracing::info!(%title, "confirmation approved by user");
            ConfirmationDecision::Approved
        }
        Ok(Ok(false)) => {
            tracing::info!(%title, "confirmation denied by user");
            ConfirmationDecision::Denied
        }
        Ok(Err(_)) => {
            tracing::warn!(%title, "confirmation denied — dialog closed without response");
            ConfirmationDecision::Denied
        }
        Err(_) => {
            tracing::warn!(
                %title,
                timeout_secs = timeout.as_secs(),
                "confirmation denied — dialog timed out"
            );
            ConfirmationDecision::Denied
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn approved_response_returns_approved() {
        let (tx, rx) = oneshot::channel();
        tx.send(true).expect("send");
        assert_eq!(
            await_decision("Allow?", Duration::from_secs(1), rx).await,
            ConfirmationDecision::Approved
        );
    }

    #[tokio::test]
    async fn denied_response_returns_denied() {
        let (tx, rx) = oneshot::channel();
        tx.send(false).expect("send");
        assert_eq!(
            await_decision("Allow?", Duration::from_secs(1), rx).await,
            ConfirmationDecision::Denied
        );
    }

    #[tokio::test]
    async fn dropped_channel_fails_closed() {
        let (tx, rx) = oneshot::channel::<bool>();
        drop(tx);
        assert_eq!(
            await_decision("Allow?", Duration::from_secs(1), rx).await,
            ConfirmationDecision::Denied
        );
    }

    #[tokio::test]
    async fn timeout_fails_closed() {
        let (_tx, rx) = oneshot::channel::<bool>();
        assert_eq!(
            await_decision("Allow?", Duration::from_millis(20), rx).await,
            ConfirmationDecision::Denied
        );
    }

    #[cfg(not(windows))]
    #[tokio::test]
    async fn no_open_window_denies_immediately() {
        let app = tauri::test::mock_app();
        let service = TauriConfirmationService::new(app.handle().clone())
            .with_timeout(Duration::from_millis(50));

        let decision = service
            .confirm(ConfirmationRequest::new(
                "Run `demo.threshold.set`?",
                "Sets the critical threshold to 42 %.",
            ))
            .await
            .expect("confirm");

        assert_eq!(decision, ConfirmationDecision::Denied);
    }
}
