//! The connection to the server: TCP, then TLS from the first byte
//! (implicit TLS, RFC 8314), through the system's TLS and its trust store.

use tokio::net::TcpStream;
use tokio_native_tls::native_tls::TlsConnector;
use tokio_native_tls::{TlsConnector as AsyncTlsConnector, TlsStream};

use crate::error::MailError;

/// The TLS stream to `host:port`, its certificate checked for `host`.
///
/// # Errors
///
/// [`MailError::Connect`] when the server cannot be reached,
/// [`MailError::Tls`] when the handshake fails or the certificate is not
/// trusted.
pub(super) async fn connect(host: &str, port: u16) -> Result<TlsStream<TcpStream>, MailError> {
    let tcp = TcpStream::connect((host, port))
        .await
        .map_err(|source| MailError::Connect {
            host: host.to_owned(),
            port,
            source,
        })?;
    let connector = TlsConnector::new().map_err(tls)?;
    AsyncTlsConnector::from(connector)
        .connect(host, tcp)
        .await
        .map_err(tls)
}

fn tls(error: tokio_native_tls::native_tls::Error) -> MailError {
    MailError::Tls(std::io::Error::other(error))
}
