//! Async Tokio client for the Airbus JSON-RPC event bus.
//!
//! Wire `*Params` / `*Result` types live under [`payloads`]. Envelope helpers are in
//! [`protocol`]. Prefer an HTTP(S) `AIRBUS_URL` (`http://host:9098`) for `POST /rpc`
//! plus WebSocket push on `/ws`. Legacy TCP `host:port` remains for raw RPC only.
//! Prefer [`Queue::connect`] which ensures the queue (pass `Some(client)` to reuse an
//! [`RpcClient`]).

pub mod binary;
pub mod endpoint;
pub mod payloads;
pub mod protocol;
pub mod queue;
pub mod rpc;
pub mod server;

pub use payloads::{DispatchStrategy, DuplexSide, ListenerEventParams, QueueMode};
pub use queue::Queue;
pub use rpc::{ClientError, EventListener, Pending, RpcClient};
pub use protocol::RpcError;
pub use server::{start_server, ServerGuard};
