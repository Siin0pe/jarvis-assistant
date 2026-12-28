//! Keeps the tools given an address off this machine and the private network:
//! a page from outside must not make the model reach a router or a local
//! service. An address written as such is checked before the request and at
//! each redirect, a host name where it is resolved, so nothing is sent first.

use std::error::Error as _;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use url::{Host, Url};

use crate::Error;
use crate::config::MAX_REDIRECTS;

/// Resolves a host name, and refuses one with any address that is not public.
pub(crate) struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<_> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            if found.iter().any(|address| is_private_ip(address.ip())) {
                return Err(Error::PrivateAddress.into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

/// Follows a redirect only to an `http(s)` address that is not private.
pub(crate) fn redirects() -> Policy {
    Policy::custom(|attempt| {
        if attempt.previous().len() > MAX_REDIRECTS {
            attempt.error("too many redirects")
        } else if !matches!(attempt.url().scheme(), "http" | "https") {
            attempt.error(Error::UnsupportedScheme)
        } else if is_private(attempt.url()) {
            attempt.error(Error::PrivateAddress)
        } else {
            attempt.follow()
        }
    })
}

/// The refusal behind a failed request, else the failure itself.
pub(crate) fn refusal(error: reqwest::Error) -> Error {
    let mut source = error.source();
    while let Some(cause) = source {
        match cause.downcast_ref::<Error>() {
            Some(Error::PrivateAddress) => return Error::PrivateAddress,
            Some(Error::UnsupportedScheme) => return Error::UnsupportedScheme,
            _ => source = cause.source(),
        }
    }
    Error::Request(error)
}

/// Whether `url` names this machine or a private network: a literal address
/// or a local name. Other names are judged once resolved ([`PublicOnly`]).
pub(crate) fn is_private(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(domain)) => {
            let domain = domain.trim_end_matches('.').to_ascii_lowercase();
            matches!(domain.rsplit('.').next(), Some("localhost" | "local"))
        }
        Some(Host::Ipv4(address)) => is_private_v4(address),
        Some(Host::Ipv6(address)) => is_private_v6(address),
        // An address without a host is not a page to read.
        None => true,
    }
}

fn is_private_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_private_v4(address),
        IpAddr::V6(address) => is_private_v6(address),
    }
}

fn is_private_v4(address: Ipv4Addr) -> bool {
    let [first, second, ..] = address.octets();
    address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_broadcast()
        || address.is_documentation()
        || address.is_multicast()
        // "This network", and the carrier-grade range overlay VPNs use.
        || first == 0
        || (first == 100 && (64..128).contains(&second))
}

fn is_private_v6(address: Ipv6Addr) -> bool {
    let segs = address.segments();
    let octets = address.octets();
    // IPv4-compatible `::/96` (deprecated), NAT64 (`64:ff9b::/96` and
    // `64:ff9b:1::/48`), 6to4 (`2002::/16`), and deprecated site-local
    // (`fec0::/10`), matching the HUD's `sources.ts`.
    let ipv4_compat = segs[..6] == [0; 6];
    let nat64_well_known = segs[0] == 0x0064
        && segs[1] == 0xff9b
        && segs[2..6] == [0; 4]
        && is_private_v4(Ipv4Addr::new(
            octets[12], octets[13], octets[14], octets[15],
        ));
    let nat64_local = segs[0] == 0x0064 && segs[1] == 0xff9b && segs[2] == 0x0001;
    let six_to_four = segs[0] == 0x2002
        && is_private_v4(Ipv4Addr::new(octets[2], octets[3], octets[4], octets[5]));
    let site_local = (segs[0] & 0xffc0) == 0xfec0;
    address.is_loopback()
        || address.is_unspecified()
        || address.is_unique_local()
        || address.is_unicast_link_local()
        || address.is_multicast()
        || address.to_ipv4_mapped().is_some_and(is_private_v4)
        || ipv4_compat
        || nat64_well_known
        || nat64_local
        || six_to_four
        || site_local
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::sync::mpsc;

    use super::{Error, PublicOnly, Url, is_private, redirects, refusal};

    #[test]
    fn private_ranges_and_local_names_are_refused() {
        for address in [
            "http://localhost./",
            "http://nas.LOCAL/",
            "http://100.64.0.1/",
            "http://0.1.2.3/",
            "http://[::ffff:127.0.0.1]/",
        ] {
            assert!(is_private(&Url::parse(address).unwrap()), "{address}");
        }
        for address in [
            "http://example.org/",
            "http://100.128.0.1/",
            "http://[2606:4700::1]/",
        ] {
            assert!(!is_private(&Url::parse(address).unwrap()), "{address}");
        }
    }

    #[test]
    fn an_address_written_in_another_notation_is_still_refused() {
        // The `url` crate reads these as the IPv4 address they stand for.
        for address in [
            "http://2130706433/",
            "http://0x7f.1/",
            "http://127.1/",
            "http://0177.0.0.1/",
            "http://169.254.169.254/latest/meta-data/",
            "http://[::1]/",
            "http://[fe80::1]/",
            "http://[fc00::1]/",
            "http://[::]/",
            "http://[::ffff:10.0.0.1]/",
            "http://[::127.0.0.1]/",
            "http://[64:ff9b::127.0.0.1]/",
            "http://[64:ff9b::10.0.0.1]/",
            "http://[64:ff9b:1::1]/",
            "http://[2002:7f00:1::]/",
            "http://[2002:0a00:0001::]/",
            "http://[fec0::1]/",
        ] {
            assert!(is_private(&Url::parse(address).unwrap()), "{address}");
        }
        for address in ["http://[64:ff9b::1.1.1.1]/", "http://[2002:0101:0101::]/"] {
            assert!(!is_private(&Url::parse(address).unwrap()), "{address}");
        }
    }

    #[tokio::test]
    async fn a_name_that_resolves_to_this_machine_is_refused() {
        let client = reqwest::Client::builder()
            .no_proxy()
            .dns_resolver(PublicOnly)
            .build()
            .unwrap();
        // The resolver is asked by name; `localhost` stands for any name that
        // points here.
        let error = client.get("http://localhost:9/").send().await.unwrap_err();
        assert!(matches!(refusal(error), Error::PrivateAddress));
    }

    #[tokio::test]
    async fn a_redirect_to_this_machine_is_not_requested() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (seen, requests) = mpsc::channel();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().map_while(Result::ok) {
                let mut buffer = [0; 1024];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let line = String::from_utf8_lossy(&buffer[..read]).into_owned();
                seen.send(line.lines().next().unwrap_or_default().to_owned())
                    .unwrap();
                let answer = format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://{address}/secret\r\n\
                     Content-Length: 0\r\nConnection: close\r\n\r\n"
                );
                stream.write_all(answer.as_bytes()).unwrap();
            }
        });
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(redirects())
            .resolve("public.test", address)
            .build()
            .unwrap();
        let start = format!("http://public.test:{}/start", address.port());
        let error = client.get(start).send().await.unwrap_err();
        assert!(matches!(refusal(error), Error::PrivateAddress));
        assert_eq!(
            requests.try_iter().collect::<Vec<_>>(),
            ["GET /start HTTP/1.1"]
        );
    }
}
