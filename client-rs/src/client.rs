//! Public Airbus connection context.
//!
//! Owns the private RPC/WebSocket transport. Applications use [`Client`] and
//! [`crate::Queue`]; raw [`crate::rpc::RpcClient`] stays SDK-internal.

use crate::config::{configured_timeout, resolve_http_base};
use crate::payloads::{
    AddParams, AddResult, CreateQueueParams, CreateQueueResult, DeleteQueueParams,
    DeleteQueueResult, ListListenersParams, ListListenersResult, ListQueuesResult,
    PeekEventsParams, PeekEventsResult, PingResult, PostEventParams, PostEventResult,
    QueueReadyParams, QueueReadyResult,
};
use crate::rpc::{Batch, ClientError, RpcClient};
use std::time::Duration;

/// Connection to one Airbus daemon (HTTP RPC + derived WebSocket push).
#[derive(Clone, Debug)]
pub struct Client {
    pub(crate) inner: RpcClient,
}

impl Client {
    pub fn from_env() -> Result<Self, ClientError> {
        let base = resolve_http_base(None).map_err(ClientError::Other)?;
        let timeout = configured_timeout(Duration::from_secs(2));
        Ok(Self {
            inner: RpcClient::new("127.0.0.1", 0)
                .with_http_base(base)?
                .with_timeout(timeout),
        })
    }

    pub fn from_url(url: &str) -> Result<Self, ClientError> {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(ClientError::Other(format!(
                "Airbus URL must be http(s)://… (got {url:?}); example: http://127.0.0.1:9098"
            )));
        }
        let timeout = configured_timeout(Duration::from_secs(2));
        Ok(Self {
            inner: RpcClient::new("127.0.0.1", 0)
                .with_http_base(url)?
                .with_timeout(timeout),
        })
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.inner = self.inner.with_timeout(timeout);
        self
    }

    pub fn http_base(&self) -> Option<&str> {
        self.inner.http_base.as_deref()
    }

    /// Internal transport (protocol tests / SDK). Not part of the app-facing API.
    #[doc(hidden)]
    pub fn rpc(&self) -> &RpcClient {
        &self.inner
    }

    pub fn batch(&self) -> Batch {
        self.inner.batch()
    }

    pub async fn ping(&self) -> Result<PingResult, ClientError> {
        self.inner.ping().await
    }

    pub async fn add(&self, params: AddParams) -> Result<AddResult, ClientError> {
        self.inner.add(params).await
    }

    pub async fn create_queue(
        &self,
        params: &CreateQueueParams,
    ) -> Result<CreateQueueResult, ClientError> {
        self.inner.create_queue(params).await
    }

    pub async fn delete_queue(
        &self,
        params: &DeleteQueueParams,
    ) -> Result<DeleteQueueResult, ClientError> {
        self.inner.delete_queue(params).await
    }

    pub async fn post_event(
        &self,
        params: &PostEventParams,
    ) -> Result<PostEventResult, ClientError> {
        self.inner.post_event(params).await
    }

    pub async fn list_queues(&self) -> Result<ListQueuesResult, ClientError> {
        self.inner.list_queues().await
    }

    pub async fn peek_events(
        &self,
        params: &PeekEventsParams,
    ) -> Result<PeekEventsResult, ClientError> {
        self.inner.peek_events(params).await
    }

    pub async fn list_listeners(
        &self,
        params: Option<&ListListenersParams>,
    ) -> Result<ListListenersResult, ClientError> {
        self.inner.list_listeners(params).await
    }

    pub async fn queue_ready(
        &self,
        params: &QueueReadyParams,
    ) -> Result<QueueReadyResult, ClientError> {
        self.inner.queue_ready(params).await
    }
}
