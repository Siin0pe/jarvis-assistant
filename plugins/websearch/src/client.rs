//! The HTTP client and the pace its searches share.

use std::sync::Arc;

use url::Url;

use crate::config::MAX_REDIRECTS;
use crate::guard::{self, PublicOnly};
use crate::pace::Pace;
use crate::{Config, Error};

/// The web search engine: one HTTP client, the limits it reads with and
/// the pace its searches share.
#[derive(Debug, Clone)]
pub struct WebSearch {
    pub(crate) client: reqwest::Client,
    pub(crate) config: Config,
    pub(crate) pace: Arc<Pace>,
}

impl WebSearch {
    /// Builds the client `config` describes.
    ///
    /// System and environment proxies (`HTTP_PROXY`, `HTTPS_PROXY`,
    /// `ALL_PROXY`) are ignored so every host name is resolved locally and
    /// checked against the private-network guard.
    ///
    /// # Errors
    ///
    /// [`Error::Request`] if the client cannot be built (its TLS backend
    /// fails to start).
    pub fn new(config: Config) -> Result<Self, Error> {
        // Ignore system and environment proxies: a proxy resolves host names
        // itself and would let a private target bypass `PublicOnly`.
        let builder = reqwest::Client::builder()
            .no_proxy()
            .user_agent(config.user_agent.clone())
            .timeout(config.timeout);
        let builder = if config.allow_private_addresses {
            builder.redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS))
        } else {
            builder
                .redirect(guard::redirects())
                .dns_resolver(PublicOnly)
        };
        let client = builder.build()?;
        let pace = Arc::new(Pace::new(config.search_interval));
        Ok(Self {
            client,
            config,
            pace,
        })
    }

    /// Gets `address`, given by the model: refused before anything is sent
    /// when it is not `http(s)`, or is on this machine or a private network.
    pub(crate) async fn get(&self, address: &str) -> Result<reqwest::Response, Error> {
        let url = Url::parse(address).map_err(Error::BadUrl)?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(Error::UnsupportedScheme);
        }
        if !self.config.allow_private_addresses && guard::is_private(&url) {
            return Err(Error::PrivateAddress);
        }
        let response = self.client.get(url).send().await.map_err(guard::refusal)?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::Status(status.as_u16()));
        }
        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::process::Command;
    use std::sync::mpsc;

    use crate::guard;
    use crate::{Config, Error};

    use super::WebSearch;

    /// Set in the child process of
    /// `a_declared_proxy_does_not_bypass_the_private_address_guard`.
    const PROXY_CHILD: &str = "JARVIS_TEST_WEBSEARCH_PROXY_CHILD";

    #[test]
    fn a_declared_proxy_does_not_bypass_the_private_address_guard() {
        if std::env::var_os(PROXY_CHILD).is_some() {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                let engine = WebSearch::new(Config::duckduckgo().unwrap()).unwrap();
                // The resolver is asked by name; `localhost` stands for any
                // host name resolving to a private address, sent through the
                // built client directly so `guard::is_private` does not hide
                // a proxy bypass.
                for address in ["http://localhost:9/", "https://localhost:9/"] {
                    let error = engine.client.get(address).send().await.unwrap_err();
                    assert!(
                        matches!(guard::refusal(error), Error::PrivateAddress),
                        "{address}"
                    );
                }
            });
            return;
        }

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (seen, requests) = mpsc::channel();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().map_while(Result::ok) {
                let mut buffer = [0; 1024];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let line = String::from_utf8_lossy(&buffer[..read]).into_owned();
                let sent = seen.send(line.lines().next().unwrap_or_default().to_owned());
                drop(sent);
                let answer = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let written = stream.write_all(answer.as_bytes());
                drop(written);
            }
        });

        let proxy = format!("http://{address}");
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "client::tests::a_declared_proxy_does_not_bypass_the_private_address_guard",
            ])
            .env(PROXY_CHILD, "1")
            .env("HTTP_PROXY", &proxy)
            .env("http_proxy", &proxy)
            .env("HTTPS_PROXY", &proxy)
            .env("https_proxy", &proxy)
            .env("ALL_PROXY", &proxy)
            .env("all_proxy", &proxy)
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .output()
            .unwrap();
        let status = output.status;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            status.success(),
            "the child test failed: {status}\nstdout:\n{stdout}\nstderr:\n{stderr}"
        );
        assert!(
            stdout.contains("running 1 test"),
            "the child test did not run:\n{stdout}"
        );
        let seen_requests: Vec<_> = requests.try_iter().collect();
        assert_eq!(seen_requests, [] as [&str; 0]);
    }
}
