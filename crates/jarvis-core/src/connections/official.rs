//! The services Jarvis knows the domain of (ADR-0140): only a server of one
//! of these, published by that domain and served on it, is « officiel ». A
//! name that looks like a service's proves nothing: anyone can register one.
//!
//! Each line was read in the registry on 2026-12-24
//! (`GET /v0.1/servers?search=<namespace>/&version=latest`); its comment
//! names the entry and its first `streamable-http` address. Adding a
//! service is one line here and its test.
//!
//! Left out: PayPal, whose entry asks for a key in a header, and Cloudflare,
//! whose one entry lists a server per product and none for the whole.

/// A service and who may publish its server.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Official {
    /// The names a user gives it, lowercase.
    names: &'static [&'static str],
    /// The registry namespace its entries are published under.
    pub(super) namespace: &'static str,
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
    namespace: &'static str,
    domain: &'static str,
) -> Official {
    Official {
        names,
        namespace,
        domain,
    }
}

static SERVICES: [Official; 11] = [
    // com.notion/mcp: https://mcp.notion.com/mcp
    official(&["notion"], "com.notion", "notion.com"),
    // app.linear/linear: https://mcp.linear.app/mcp
    official(&["linear"], "app.linear", "linear.app"),
    // com.airtable/mcp: https://mcp.airtable.com/mcp
    official(&["airtable"], "com.airtable", "airtable.com"),
    // net.todoist/mcp: https://ai.todoist.net/mcp
    official(&["todoist"], "net.todoist", "todoist.net"),
    // com.atlassian/atlassian-mcp-server: https://mcp.atlassian.com/v2/mcp
    official(&["atlassian"], "com.atlassian", "atlassian.com"),
    // com.canva.mcp/mcp: https://mcp.canva.com/mcp
    official(&["canva"], "com.canva.mcp", "canva.com"),
    // com.figma.mcp/mcp: https://mcp.figma.com/mcp
    official(&["figma"], "com.figma.mcp", "figma.com"),
    // com.stripe/mcp: https://mcp.stripe.com
    official(&["stripe"], "com.stripe", "stripe.com"),
    // com.monday/monday.com: https://mcp.monday.com/mcp
    official(&["monday", "monday.com"], "com.monday", "monday.com"),
    // com.gitlab/mcp: https://gitlab.com/api/v4/mcp
    official(&["gitlab"], "com.gitlab", "gitlab.com"),
    // com.evernote/mcp: https://mcp.evernote.com/mcp
    official(&["evernote"], "com.evernote", "evernote.com"),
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
            let published_by: Vec<&str> = line.namespace.rsplit('.').collect();
            assert!(line.serves(&published_by.join(".")), "{}", line.namespace);
        }
    }
}
