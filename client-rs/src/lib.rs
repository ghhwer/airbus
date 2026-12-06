//! Async Tokio client for the Airbus JSON-RPC event bus.
//!
//! Configure once via `AIRBUS_URL` or [`configure`], then use [`Client`] / [`Queue`].
//! The SDK owns HTTP `POST /rpc` and WebSocket `/rpc/ws` (including session setup).
//!
//! Wire `*Params` / `*Result` types live under [`payloads`]. Envelope helpers are in
//! [`protocol`]. Prefer [`Queue::connect`] for attach/post; do not drive `session_id`
//! or raw attach yourself.

pub mod binary;
pub mod client;
pub mod config;
pub mod endpoint;
mod methods;
pub mod payloads;
pub mod protocol;
pub mod queue;
pub mod rpc;
pub mod server;

pub use client::Client;
pub use config::{configure, reset_configure};
pub use payloads::{DispatchStrategy, DuplexSide, ListenerEventParams, QueueMode};
pub use protocol::RpcError;
pub use queue::Queue;
pub use rpc::{ClientError, EventListener, Pending};
pub use server::{start_server, ServerGuard};
