use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
#[cfg(not(windows))]
use std::path::PathBuf;

use interprocess::local_socket::{prelude::*, ListenerOptions, Name, Stream};
#[cfg(not(windows))]
use interprocess::local_socket::GenericFilePath;
#[cfg(windows)]
use interprocess::local_socket::GenericNamespaced;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IpcRequest {
    pub paths: Vec<String>,
    pub new_window: bool,
}

fn sanitize(value: &str) -> String {
    value
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') { ch } else { '_' })
        .collect()
}

#[cfg(windows)]
fn socket_name() -> std::io::Result<Name<'static>> {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".to_owned());
    Ok(format!("soon-player-{}", sanitize(&user))
        .to_ns_name::<GenericNamespaced>()?
        .into_owned())
}

#[cfg(not(windows))]
fn socket_file_path() -> PathBuf {
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_owned());
    std::env::var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/tmp"))
        .join(format!("soon-player-{}.sock", sanitize(&user)))
}

#[cfg(not(windows))]
fn socket_name() -> std::io::Result<Name<'static>> {
    Ok(socket_file_path()
        .to_fs_name::<GenericFilePath>()?
        .into_owned())
}

/// Returns Ok(true) if an existing instance accepted the request.
pub fn send(request: &IpcRequest) -> Result<bool, String> {
    let name = socket_name().map_err(|error| error.to_string())?;
    match Stream::connect(name) {
        Ok(mut stream) => {
            let _ = stream.set_send_timeout(Some(Duration::from_secs(2)));
            serde_json::to_writer(&mut stream, request).map_err(|error| error.to_string())?;
            stream.write_all(b"\n").map_err(|error| error.to_string())?;
            Ok(true)
        }
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(false)
        }
        Err(error) => Err(error.to_string()),
    }
}

pub fn start_server(handler: Arc<dyn Fn(IpcRequest) + Send + Sync>) -> Result<(), String> {
    let name = socket_name().map_err(|error| error.to_string())?;
    let listener = ListenerOptions::new()
        .name(name)
        .try_overwrite(true)
        .create_sync()
        .map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(
            socket_file_path(),
            std::fs::Permissions::from_mode(0o600),
        );
    }
    let active = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        for connection in listener.incoming().flatten() {
            if active.load(Ordering::Relaxed) >= 16 {
                continue;
            }
            active.fetch_add(1, Ordering::Relaxed);
            // One thread per connection with a short read timeout so a stalled
            // peer cannot hold up the next launch or leak threads.
            let handler = handler.clone();
            let active = active.clone();
            std::thread::spawn(move || {
                let _ = connection.set_recv_timeout(Some(Duration::from_secs(2)));
                let mut reader = BufReader::new(connection.take(64 * 1024));
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) > 0
                    && let Ok(request) = serde_json::from_str::<IpcRequest>(&line)
                {
                    handler(request);
                }
                active.fetch_sub(1, Ordering::Relaxed);
            });
        }
    });
    Ok(())
}

pub fn cleanup() {
    #[cfg(not(windows))]
    {
        let _ = std::fs::remove_file(socket_file_path());
    }
}
