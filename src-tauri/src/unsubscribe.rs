//! Unsubscribing from a mailing: the request goes by mail or by one-click web request. The
//! address comes from the message, so everything here treats it as hostile.

use std::time::Duration;

use crate::db;
use crate::error::{Error, Result};
use crate::now;
use crate::smtp;
use crate::state::AppState;

/// True for an address on the public internet: not this computer, not a home or office network.
pub fn is_public(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    let v4_public = |a: std::net::Ipv4Addr| {
        let [first, second, ..] = a.octets();
        !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_broadcast() || a.is_multicast() || a.is_documentation())
            && first != 0
            && first < 240 // reserved
            && !(first == 100 && (64..128).contains(&second)) // shared address space used by internet providers
            && !(first == 198 && (18..20).contains(&second)) // network benchmarking
            && !(first == 192 && second == 0 && a.octets()[2] == 0) // protocol assignments
    };
    match ip {
        IpAddr::V4(a) => v4_public(a),
        IpAddr::V6(a) => {
            let s = a.segments();
            let embedded = |high: u16, low: u16| {
                std::net::Ipv4Addr::from((u32::from(high) << 16) | u32::from(low))
            };
            if let Some(mapped) = a.to_ipv4_mapped() {
                v4_public(mapped)
            } else if s[0] == 0x64 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0] {
                v4_public(embedded(s[6], s[7])) // NAT64: an IPv4 address in an IPv6 one
            } else if s[0] == 0x2002 {
                v4_public(embedded(s[1], s[2])) // 6to4
            } else {
                !(a.is_loopback()
                    || a.is_unspecified()
                    || a.is_multicast()
                    || (s[0] & 0xfe00) == 0xfc00
                    || (s[0] & 0xffc0) == 0xfe80
                    || (s[0] == 0x2001 && s[1] == 0) // Teredo tunnels
                    || (s[0] == 0x2001 && s[1] == 0x0db8) // documentation
                    || (s[0] == 0x64 && s[1] == 0xff9b)) // local NAT64
            }
        }
    }
}

/// What an unsubscribe-by-mail request may contain: (recipient, subject, text).
///
/// The `mailto:` address comes from the message, so its author must not be able to
/// write a mail in the reader's name: exactly one plain address, no further
/// recipients, and a short one-line subject and text.
pub fn unsubscribe_mail(mailto: &str) -> Option<(String, String, String)> {
    let target = reqwest::Url::parse(mailto)
        .ok()
        .filter(|u| u.scheme() == "mailto")?;
    let to = target.path();
    let (local, domain) = to.split_once('@')?;
    let plain = |part: &str, extra: &str| {
        !part.is_empty()
            && part.len() <= 128
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
    };
    if !plain(local, "._+-=") || !plain(domain, ".-") || !domain.contains('.') {
        return None;
    }
    let mut subject = None;
    let mut body = None;
    for (key, value) in target.query_pairs() {
        match key.to_ascii_lowercase().as_str() {
            "subject" => subject = Some(value.into_owned()),
            "body" => body = Some(value.into_owned()),
            // to, cc, bcc or any other header: not something an unsubscribe request needs.
            _ => return None,
        }
    }
    let short = |text: Option<String>, max: usize| {
        let line: String = text
            .unwrap_or_default()
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(max)
            .collect();
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            "unsubscribe".to_string()
        } else {
            line
        }
    };
    Some((to.to_string(), short(subject, 120), short(body, 200)))
}

/// Send the one-click unsubscribe request ("posted"). Nothing is sent unless the address is
/// a public website.
pub async fn by_link(url: String) -> Result<String> {
    // The address comes from the message, so it is treated as hostile: it must be a
    // public website, and the request goes to exactly the address checked here.
    let target = reqwest::Url::parse(&url)
        .ok()
        .filter(|u| u.scheme() == "https");
    let (Some(target), Some(host)) = (
        target.clone(),
        target
            .as_ref()
            .and_then(|u| u.host_str().map(str::to_string)),
    ) else {
        return Err(Error(
            "The unsubscribe address in this message is not valid.".into(),
        ));
    };
    let port = target.port().unwrap_or(443);
    let addresses: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|_| {
            Error(format!(
                "The sender's unsubscribe site {host} could not be found."
            ))
        })?
        .collect();
    let Some(address) = addresses
        .first()
        .copied()
        .filter(|_| addresses.iter().all(|a| is_public(a.ip())))
    else {
        return Err(Error(format!("The unsubscribe address points to {host}, which is not a public website. Nothing was sent.")));
    };
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("HankoMail")
        .redirect(reqwest::redirect::Policy::none())
        // A proxy would look the name up itself and undo the address check above.
        .no_proxy()
        .resolve(&host, address)
        .build()?;
    let response = client
        .post(target)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .map_err(|e| {
            Error(format!(
                "The sender's unsubscribe address did not answer: {e}"
            ))
        })?;
    if !response.status().is_success() {
        return Err(Error(format!(
            "The sender refused the unsubscribe request ({}).",
            response.status()
        )));
    }
    Ok("posted".into())
}

/// Queue the unsubscribe mail ("mailed").
pub fn by_mail(state: &AppState, account_id: i64, mailto: String) -> Result<String> {
    let (to, subject, body) = unsubscribe_mail(&mailto).ok_or(Error(
        "The unsubscribe address in this message is not valid.".into(),
    ))?;
    let (address, display_name, _) = db::account_identity(&state.conn(), account_id)?;
    let built = smtp::build(&smtp::Outgoing {
        from_name: display_name,
        from_address: address,
        to: to.clone(),
        subject: subject.clone(),
        html: format!("<p>{}</p>", body.replace('&', "&amp;").replace('<', "&lt;")),
        ..Default::default()
    })?;
    db::queue_outgoing(
        &state.conn(),
        account_id,
        &built.raw,
        &built.mail_from,
        &built.recipients,
        &to,
        &subject,
        now(),
    )?;
    state.outbox_wake.notify_one();
    Ok("mailed".into())
}

#[cfg(test)]
mod tests {
    use super::{is_public, unsubscribe_mail};

    #[test]
    fn unsubscribe_mail_cannot_be_turned_into_a_message_of_the_senders_choosing() {
        let ok = unsubscribe_mail("mailto:leave+42@lists.shop.example?subject=unsubscribe%20news")
            .unwrap();
        assert_eq!(
            ok,
            (
                "leave+42@lists.shop.example".to_string(),
                "unsubscribe news".to_string(),
                "unsubscribe".to_string()
            )
        );
        let long = unsubscribe_mail(&format!(
            "mailto:a@b.example?subject=I%20resign%0D%0ABcc:%20x@y.example&body={}",
            "x".repeat(500)
        ))
        .unwrap();
        assert_eq!(long.1, "I resign Bcc: x@y.example", "one line");
        assert_eq!(long.2.len(), 200);
        for bad in [
            "mailto:boss@corp.example,hr@corp.example?subject=I%20resign",
            "mailto:a@b.example?cc=boss@corp.example",
            "mailto:a@b.example?to=boss@corp.example",
            "mailto:a%40b.example%2Cboss@corp.example",
            "mailto:?to=boss@corp.example",
            "mailto:nobody",
            "https://shop.example/leave",
        ] {
            assert!(unsubscribe_mail(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn an_unsubscribe_mail_has_defaults_and_limits() {
        // No query: the plain address and the stock subject and text.
        assert_eq!(
            unsubscribe_mail("mailto:stop@news.example"),
            Some((
                "stop@news.example".into(),
                "unsubscribe".into(),
                "unsubscribe".into()
            ))
        );
        // Keys are not case sensitive; the last of a repeated key wins.
        let got =
            unsubscribe_mail("mailto:a@b.example?SUBJECT=one&Body=two&subject=three").unwrap();
        assert_eq!((got.1.as_str(), got.2.as_str()), ("three", "two"));
        // A subject of only blanks and control characters falls back to the stock text.
        assert_eq!(
            unsubscribe_mail("mailto:a@b.example?subject=%0D%0A%09%20&body=")
                .unwrap()
                .1,
            "unsubscribe"
        );
        // Subject at most 120 characters, text at most 200, counted in characters.
        let long = format!("mailto:a@b.example?subject={0}&body={0}", "é".repeat(300));
        let got = unsubscribe_mail(&long).unwrap();
        assert_eq!(got.1.chars().count(), 120);
        assert_eq!(got.2.chars().count(), 200);
        // Words are separated by one space.
        assert_eq!(
            unsubscribe_mail("mailto:a@b.example?subject=a%20%20%20b%0Ac")
                .unwrap()
                .1,
            "a b c"
        );
    }

    #[test]
    fn an_unsubscribe_address_must_be_one_plain_mailbox() {
        let long = "a".repeat(129);
        let max = "a".repeat(128);
        assert!(unsubscribe_mail(&format!("mailto:{max}@b.example")).is_some());
        assert!(unsubscribe_mail(&format!("mailto:{long}@b.example")).is_none());
        assert!(unsubscribe_mail(&format!("mailto:a@{max}.example")).is_none());
        for bad in [
            "mailto:@b.example",
            "mailto:a@",
            "mailto:a@localhost",
            "mailto:a b@c.example",
            "mailto:a@b_c.example",
            "mailto:Ünï@b.example",
            "mailto:a@b.example?subject=x&cc=y@z.example",
            "mailto:a@b.example?x-header=1",
            "MAILTO:a@b.example?cc=c@d.example",
            "http://a@b.example",
            "not a url",
            "",
        ] {
            assert!(unsubscribe_mail(bad).is_none(), "{bad:?}");
        }
        // What is allowed in the local part and the domain.
        assert!(unsubscribe_mail("mailto:l.e+a_v-e=1@sub-1.b.example").is_some());
        // The scheme is not case sensitive.
        assert!(unsubscribe_mail("MAILTO:a@b.example").is_some());
    }

    #[test]
    fn only_public_addresses_may_receive_an_unsubscribe_request() {
        for private in [
            "127.0.0.1",
            "10.0.0.5",
            "192.168.1.1",
            "172.16.4.4",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:192.168.1.1",
            "198.18.0.1",
            "198.19.255.1",
            "192.0.0.8",
            "240.0.0.1",
            "255.255.255.254",
            "64:ff9b::a00:1",
            "64:ff9b::7f00:1",
            "2002:c0a8:101::1",
            "2002:7f00:1::1",
            "2001:0:4136:e378::1",
            "2001:db8::1",
            "64:ff9b:1::1",
        ] {
            assert!(!is_public(private.parse().unwrap()), "{private}");
        }
        for public in [
            "8.8.8.8",
            "93.184.216.34",
            "2606:4700:4700::1111",
            "64:ff9b::808:808",
            "2002:808:808::1",
            "198.20.0.1",
            "192.0.1.1",
        ] {
            assert!(is_public(public.parse().unwrap()), "{public}");
        }
    }

    #[test]
    fn the_edges_of_the_public_internet() {
        for private in [
            // IPv4: reserved, documentation, multicast, broadcast and the "this network" block.
            "0.1.2.3",
            "192.0.2.1",
            "198.51.100.7",
            "203.0.113.9",
            "224.0.0.1",
            "239.255.255.255",
            "255.255.255.255",
            "100.127.255.255",
            "172.31.255.255",
            "192.0.0.0",
            "198.18.0.0",
            // IPv6: unspecified, multicast, unique local, the whole link-local block.
            "::",
            "ff02::1",
            "fc00::1",
            "febf::1",
            // Mapped, NAT64 and 6to4 forms of a private IPv4 address.
            "::ffff:10.0.0.1",
            "::ffff:100.64.0.1",
            "64:ff9b::c0a8:1",
            "2002:a00:1::",
            "2002:6440:1::",
        ] {
            assert!(!is_public(private.parse().unwrap()), "{private}");
        }
        for public in [
            "1.1.1.1",
            "100.63.255.255",
            "100.128.0.0",
            "172.15.0.1",
            "172.32.0.1",
            "198.17.255.255",
            "198.20.0.0",
            "223.255.255.254",
            "192.0.1.1",
            "192.1.0.1",
            "2001:4860:4860::8888",
            "2001:1::1",
            "2a00:1450::1",
            "::ffff:8.8.8.8",
            // Not a documented private range: the site-local block is not excluded.
            "fec0::1",
        ] {
            assert!(is_public(public.parse().unwrap()), "{public}");
        }
    }
}
