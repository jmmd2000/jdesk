//! Takes the connections to the port, with a limit on how many are open and on how long a request's headers may take.

use std::fmt::Display;
use std::sync::Arc;
use std::time::Duration;

use axum::{Extension, Router};
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::log::Log;

const PAUSE_AFTER_FAILED_ACCEPT: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// How many connections may be open. One more waits until another closes.
    pub connections: usize,
    /// How long a client may take to send a request's headers. A connection with no request for as long is closed too.
    pub headers: Duration,
}

/// One of the open connections that `Limits` counts. Each request carries it as an extension.
/// A WebSocket outlives its request, so its task keeps the place until it closes.
#[derive(Clone)]
pub struct Place {
    _permit: Arc<OwnedSemaphorePermit>,
}

/// Answers requests until the task is stopped.
pub async fn serve(listener: TcpListener, router: Router, limits: Limits, log: Arc<Log>) {
    let places = Arc::new(Semaphore::new(limits.connections));
    loop {
        // Fails only for a closed semaphore, and this one is never closed.
        let Ok(permit) = places.clone().acquire_owned().await else {
            return;
        };
        match listener.accept().await {
            Ok((stream, _)) => {
                let place = Place {
                    _permit: Arc::new(permit),
                };
                let router = router.clone().layer(Extension(place));
                tokio::spawn(answer(stream, router, limits.headers));
            }
            Err(error) => pause_after_failed_accept(&log, &error).await,
        }
    }
}

/// Answers the requests of one connection until it closes or becomes a WebSocket.
async fn answer(stream: TcpStream, router: Router, header_limit: Duration) {
    let connection = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(header_limit)
        .serve_connection(TokioIo::new(stream), TowerToHyperService::new(router))
        .with_upgrades();
    // A failure here is the client's: it went away, sent something that is not HTTP or took too long.
    let _ = connection.await;
}

/// Taking a connection fails when the process has no file descriptors left. Trying again at once would fail again.
pub async fn pause_after_failed_accept(log: &Log, error: &impl Display) {
    log.error(&format!("could not take a connection: {error}"));
    tokio::time::sleep(PAUSE_AFTER_FAILED_ACCEPT).await;
}

#[cfg(test)]
mod tests {
    use axum::routing::get;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::time::timeout;

    use super::*;

    const SOON: Duration = Duration::from_millis(300);
    const LONG: Duration = Duration::from_secs(10);

    /// Starts a server with the limits and returns its address.
    async fn start(limits: Limits) -> std::net::SocketAddr {
        let directory = tempfile::tempdir().unwrap();
        let log = Arc::new(Log::open(directory.path(), 1024).unwrap());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = Router::new().route("/", get(|| async { "hello" }));
        tokio::spawn(serve(listener, router, limits, log));
        address
    }

    async fn ask(stream: &mut TcpStream) -> String {
        let request = b"GET / HTTP/1.1\r\nHost: test\r\n\r\n";
        stream.write_all(request).await.unwrap();
        let mut reply = [0; 1024];
        let length = stream.read(&mut reply).await.unwrap();
        String::from_utf8_lossy(&reply[..length]).into_owned()
    }

    #[tokio::test]
    async fn closes_a_connection_whose_headers_never_end() {
        let address = start(Limits {
            connections: 10,
            headers: Duration::from_millis(100),
        })
        .await;
        for sent in ["", "GET / HTTP/1.1\r\nHost: test\r\n"] {
            let mut stream = TcpStream::connect(address).await.unwrap();
            stream.write_all(sent.as_bytes()).await.unwrap();
            let mut rest = Vec::new();
            let closed = timeout(LONG, stream.read_to_end(&mut rest)).await;
            assert!(closed.is_ok(), "still open after {sent:?}");
        }
    }

    #[tokio::test]
    async fn a_connection_over_the_limit_waits_for_another_to_close() {
        let address = start(Limits {
            connections: 1,
            headers: LONG,
        })
        .await;
        let mut first = TcpStream::connect(address).await.unwrap();
        assert!(ask(&mut first).await.contains("hello"));

        let mut second = TcpStream::connect(address).await.unwrap();
        assert!(timeout(SOON, ask(&mut second)).await.is_err());
        drop(first);
        let mut reply = [0; 1024];
        let answered = timeout(LONG, second.read(&mut reply)).await;
        assert!(answered.unwrap().unwrap() > 0);
    }
}
