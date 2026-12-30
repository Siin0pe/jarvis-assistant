//! The services Jarvis knows the domain of (ADR-0140, ADR-0187): only the
//! registry entry named here, served on that domain, is « officiel ». A name
//! that looks like a service's proves nothing: anyone can register one.
//!
//! Each line was read in the registry on 2026-12-24
//! (`GET /v0.1/servers?search=<entry>&version=latest`); its comment gives the
//! entry's first `streamable-http` address. Adding a service is one line here
//! and its test.
//!
//! Left out: `PayPal`, whose entry asks for a key in a header, and Cloudflare,
//! whose one entry lists a server per product and none for the whole.

use jarvis_protocol::OfficialService;

const fn official(
    names: &'static [&'static str],
    entry: &'static str,
    domain: &'static str,
) -> OfficialService {
    OfficialService {
        names,
        entry,
        domain,
    }
}

pub(super) const SERVICES: [OfficialService; 11] = [
    // https://mcp.notion.com/mcp
    official(&["notion"], "com.notion/mcp", "notion.com"),
    // https://mcp.linear.app/mcp
    official(&["linear"], "app.linear/linear", "linear.app"),
    // https://mcp.airtable.com/mcp
    official(&["airtable"], "com.airtable/mcp", "airtable.com"),
    // https://ai.todoist.net/mcp
    official(&["todoist"], "net.todoist/mcp", "todoist.net"),
    // https://mcp.atlassian.com/v2/mcp
    official(
        &["atlassian"],
        "com.atlassian/atlassian-mcp-server",
        "atlassian.com",
    ),
    // https://mcp.canva.com/mcp
    official(&["canva"], "com.canva.mcp/mcp", "canva.com"),
    // https://mcp.figma.com/mcp
    official(&["figma"], "com.figma.mcp/mcp", "figma.com"),
    // https://mcp.stripe.com
    official(&["stripe"], "com.stripe/mcp", "stripe.com"),
    // https://mcp.monday.com/mcp
    official(
        &["monday", "monday.com"],
        "com.monday/monday.com",
        "monday.com",
    ),
    // https://gitlab.com/api/v4/mcp
    official(&["gitlab"], "com.gitlab/mcp", "gitlab.com"),
    // https://mcp.evernote.com/mcp
    official(&["evernote"], "com.evernote/mcp", "evernote.com"),
];

#[cfg(test)]
mod tests {
    use jarvis_protocol::KnownServices;

    use super::SERVICES;

    #[test]
    fn every_line_is_found_by_its_names_and_serves_its_namespaces_domain() {
        let known = KnownServices {
            servers: Vec::new(),
            official: SERVICES.to_vec(),
        };
        for line in &SERVICES {
            for name in line.names {
                assert_eq!(known.official(name), Some(line), "{name}");
            }
            let (namespace, _name) = line.entry.split_once('/').expect("namespace/name");
            let published_by: Vec<&str> = namespace.rsplit('.').collect();
            assert!(line.serves(&published_by.join(".")), "{}", line.entry);
        }
    }
}
