//! The providers whose servers an address is enough to name: a closed table,
//! never a guess from the domain, so the password only goes to a server the
//! provider documents or the user typed. Each one reads IMAP on port 993 and
//! sends SMTP on port 465, both over implicit TLS.

/// A provider of the table.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Provider {
    /// The domains of its addresses, lower case.
    domains: &'static [&'static str],
    /// Its IMAP server.
    pub(crate) imap: &'static str,
    /// Its SMTP server.
    pub(crate) smtp: &'static str,
    /// What to tell the user when it refuses their password.
    pub(crate) login_help: &'static str,
}

const PROVIDERS: [Provider; 3] = [
    // https://developers.google.com/workspace/gmail/imap/imap-smtp
    // App passwords: https://support.google.com/accounts/answer/185833
    Provider {
        domains: &["gmail.com", "googlemail.com"],
        imap: "imap.gmail.com",
        smtp: "smtp.gmail.com",
        login_help: " Gmail takes an app password only: the user turns on 2-Step Verification at \
                     https://myaccount.google.com/security, then creates one at \
                     https://myaccount.google.com/apppasswords",
    },
    // https://assistance.free.fr/articles/609
    Provider {
        domains: &["free.fr"],
        imap: "imap.free.fr",
        smtp: "smtp.free.fr",
        login_help: "",
    },
    // https://assistance.orange.fr/ordinateurs-peripheriques/installer-et-utiliser/l-utilisation-du-mail-et-services-associes/mail-orange/parametrer-la-boite-mail/mail-orange-comment-acceder-a-sa-boite-mail-orange-depuis-une-application-ou-un-logiciel-de-messagerie-non-fourni-par-orange_434630-964290
    Provider {
        domains: &["orange.fr", "wanadoo.fr"],
        imap: "imap.orange.fr",
        smtp: "smtp.orange.fr",
        login_help: " Orange asks for the password dedicated to mail applications, which the user \
                     creates in their Orange customer area",
    },
];

/// The provider of `address`, by its domain.
pub(crate) fn of_address(address: &str) -> Option<&'static Provider> {
    let (_, domain) = address.rsplit_once('@')?;
    PROVIDERS.iter().find(|provider| {
        provider
            .domains
            .iter()
            .any(|known| domain.eq_ignore_ascii_case(known))
    })
}

/// The provider whose IMAP server is `host`: a Google Workspace address
/// with Gmail's server typed gets Gmail's help too.
pub(crate) fn of_server(host: &str) -> Option<&'static Provider> {
    PROVIDERS
        .iter()
        .find(|provider| host.eq_ignore_ascii_case(provider.imap))
}

#[cfg(test)]
mod tests {
    use super::of_address;

    #[test]
    fn a_known_domain_names_its_servers_and_no_other_is_guessed() {
        for (address, imap, smtp) in [
            ("ana@gmail.com", "imap.gmail.com", "smtp.gmail.com"),
            ("ana@GoogleMail.com", "imap.gmail.com", "smtp.gmail.com"),
            ("ana@free.fr", "imap.free.fr", "smtp.free.fr"),
            ("ana@orange.fr", "imap.orange.fr", "smtp.orange.fr"),
            ("ana@wanadoo.fr", "imap.orange.fr", "smtp.orange.fr"),
        ] {
            let provider = of_address(address).unwrap();
            assert_eq!((provider.imap, provider.smtp), (imap, smtp), "{address}");
        }
        for unknown in [
            "ana@example.org",
            "ana@free.fr.example.org",
            "ana@notfree.fr",
            "ana",
        ] {
            assert_eq!(of_address(unknown), None, "{unknown}");
        }
    }
}
