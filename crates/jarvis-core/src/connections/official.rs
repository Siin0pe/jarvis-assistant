//! The services Jarvis knows the domain of (ADR-0140): only the registry
//! entry named here, served on that domain, is « officiel ». A
//! name that looks like a service's proves nothing: anyone can register one.
//!
//! Each line was read in the registry on 2026-12-24
//! (`GET /v0.1/servers?search=<entry>&version=latest`); its comment
//! gives the entry's first `streamable-http` address. Adding a service is
//! one line here and its test.
//!
//! Left out: `PayPal`, whose entry asks for a key in a header, and Cloudflare,
//! whose one entry lists a server per product and none for the whole.

/// A service and who may publish its server.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Official {
    /// The names a user gives it, lowercase.
    names: &'static [&'static str],
    /// The name of its registry entry, `namespace/name`: the namespace
    /// alone may hold several servers (Todoist has three).
    pub(super) entry: &'static str,
    /// The domain its server is on, or a subdomain of it.
    domain: &'static str,
}

impl Official {
    /// Whether `host` is the service's domain or a subdomain of it.
    pub(super) fn serves(&self, host: &str) -> bool {
        host.strip_suffix(self.domain)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'))
    }
}

const fn official(
    names: &'static [&'static str],
    entry: &'static str,
    domain: &'static str,
) -> Official {
    Official {
        names,
        entry,
        domain,
    }
}

static SERVICES: [Official; 11] = [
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

/// The line of `service`, whatever its case.
pub(super) fn of(service: &str) -> Option<&'static Official> {
    let service = service.to_lowercase();
    SERVICES
        .iter()
        .find(|line| line.names.contains(&service.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_is_served_by_its_domain_or_a_subdomain_only() {
        let notion = of("Notion").expect("listed");
        assert!(notion.serves("notion.com"));
        assert!(notion.serves("mcp.notion.com"));
        for host in ["notion.vercel.app", "evilnotion.com", "notion.com.evil.net"] {
            assert!(!notion.serves(host), "{host}");
        }
        assert_eq!(of("notion-mcp"), None);
    }

    #[test]
    fn every_line_is_found_by_its_names_and_serves_its_namespaces_domain() {
        for line in &SERVICES {
            for name in line.names {
                assert_eq!(of(name), Some(line), "{name}");
            }
            let (namespace, _name) = line.entry.split_once('/').expect("namespace/name");
            let published_by: Vec<&str> = namespace.rsplit('.').collect();
            assert!(line.serves(&published_by.join(".")), "{}", line.entry);
        }
    }
}
