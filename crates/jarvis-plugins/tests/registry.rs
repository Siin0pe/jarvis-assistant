//! The registry's client against a fake registry on a loopback port: what
//! it asks, what it reads, and the answers it gives up on.

use jarvis_plugins::McpRegistry;
use jarvis_protocol::ServerRegistry;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// A registry that answers one request with `status` and `body`; the handle
/// gives the request's first line.
async fn fake(status: &'static str, body: String) -> (McpRegistry, JoinHandle<String>) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0").await else {
        panic!("the fake registry has no loopback port");
    };
    let Ok(address) = listener.local_addr() else {
        panic!("the fake registry's port has no address");
    };
    let served = tokio::spawn(async move {
        let Ok((mut stream, _)) = listener.accept().await else {
            panic!("the fake registry got no connection");
        };
        let mut request = Vec::new();
        let mut buffer = [0_u8; 4096];
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            let Ok(read) = stream.read(&mut buffer).await else {
                panic!("the request cannot be read");
            };
            assert_ne!(read, 0, "the request is cut short");
            request.extend_from_slice(&buffer[..read]);
        }
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nLocation: /elsewhere\r\n\
             Connection: close\r\n\r\n",
            body.len()
        );
        // The client may leave before the whole body: it has read enough.
        if stream.write_all(head.as_bytes()).await.is_ok() {
            stream.write_all(body.as_bytes()).await.ok();
        }
        let request = String::from_utf8_lossy(&request);
        request.lines().next().unwrap_or_default().to_owned()
    });
    let registry = McpRegistry::at(&format!("http://{address}/v0.1/servers"));
    (registry, served)
}

const EMPTY: &str = r#"{"servers":[],"metadata":{"count":0}}"#;

#[tokio::test]
async fn asks_for_the_latest_versions_of_the_name_alone() {
    let (registry, served) = fake("200 OK", EMPTY.to_owned()).await;
    assert_eq!(registry.search("com.notion/").await, Ok(Vec::new()));
    assert_eq!(
        served.await.unwrap(),
        "GET /v0.1/servers?search=com.notion%2F&version=latest&limit=100 HTTP/1.1"
    );
}

#[tokio::test]
async fn an_error_status_or_a_redirect_is_no_list() {
    for status in ["500 Internal Server Error", "302 Found"] {
        let (registry, _served) = fake(status, EMPTY.to_owned()).await;
        let err = registry.search("secret-word").await.unwrap_err();
        assert!(!err.detail.contains("secret-word"), "{}", err.detail);
    }
}

#[tokio::test]
async fn an_answer_past_the_size_read_is_given_up() {
    let padding = " ".repeat(2 * 1024 * 1024);
    let (registry, _served) = fake("200 OK", format!("{EMPTY}{padding}")).await;
    let err = registry.search("notion").await.unwrap_err();
    assert_eq!(err.detail, "its answer is too large");
}
