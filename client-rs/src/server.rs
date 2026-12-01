//! Spawn a disposable Airbus daemon for integration tests.

use crate::binary::airbus_bin;
use crate::rpc::RpcClient;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::time::timeout;

const HTTP_PREFIX: &str = "http listening on ";

/// Guard that terminates the child process on drop.
pub struct ServerGuard {
    child: Child,
    pub client: RpcClient,
}

impl ServerGuard {
    pub fn client(&self) -> &RpcClient {
        &self.client
    }
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}

fn resources_dir() -> PathBuf {
    if let Ok(path) = std::env::var("AIRBUS_RESOURCES") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("resources")
        .join("ui")
}

/// Start Airbus with TCP + HTTP/WS; return an HTTP [`RpcClient`].
pub async fn start_server() -> Result<ServerGuard, Box<dyn std::error::Error + Send + Sync>> {
    start_server_with("127.0.0.1:0", "127.0.0.1:0", Duration::from_secs(2)).await
}

pub async fn start_server_with(
    bind: &str,
    http_bind: &str,
    wait: Duration,
) -> Result<ServerGuard, Box<dyn std::error::Error + Send + Sync>> {
    let resources = resources_dir();
    let mut child = Command::new(airbus_bin())
        .args([
            "--listen",
            bind,
            "--http",
            http_bind,
            "--resources",
            resources.to_str().ok_or("resources path")?,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;

    let stderr = child.stderr.take().ok_or("missing stderr")?;
    let (host, port) = timeout(wait, wait_for_http(stderr, &mut child))
        .await
        .map_err(|_| "timed out waiting for airbus http listen line")??;

    let client = RpcClient::new(host.clone(), port)
        .with_http_base(format!("http://{host}:{port}"))?
        .with_timeout(wait);

    Ok(ServerGuard { child, client })
}

async fn wait_for_http(
    stderr: impl tokio::io::AsyncRead + Unpin,
    child: &mut Child,
) -> Result<(String, u16), Box<dyn std::error::Error + Send + Sync>> {
    let mut lines = BufReader::new(stderr).lines();
    let mut buf = String::new();
    loop {
        if let Some(status) = child.try_wait()? {
            return Err(format!("airbus exited before listen ({status}): {buf}").into());
        }
        match lines.next_line().await? {
            Some(line) => {
                buf.push_str(&line);
                buf.push('\n');
                if let Some(rest) = line.strip_prefix(HTTP_PREFIX).or_else(|| {
                    line.find(HTTP_PREFIX)
                        .map(|i| &line[i + HTTP_PREFIX.len()..])
                }) {
                    let rest = rest.split_whitespace().next().unwrap_or(rest).trim();
                    if let Some((host, port_s)) = rest.rsplit_once(':') {
                        if let Ok(port) = port_s.parse::<u16>() {
                            return Ok((host.to_string(), port));
                        }
                    }
                }
            }
            None => {
                return Err(format!("timed out waiting for airbus http listen line: {buf:?}").into());
            }
        }
    }
}
