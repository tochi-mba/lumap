//! Which web addresses lumap may open on a surface, and what it can tell from one.
//!
//! Pure: it reads the text of an address and looks at numbers, it asks no network. Whoever
//! opens a page also looks the name up and holds every answer to [`public_ip`].
//!
//! The rules: `http` and `https` only, nobody's name or password in it, a real public name
//! (never this computer, never something on the local network, however the number is written),
//! and at most [`MAX_ADDRESS_CHARS`] characters.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The longest address that is opened.
pub const MAX_ADDRESS_CHARS: usize = 2048;

/// Said of anything that is not a web address.
pub const ERR_NOT_A_LINK: &str =
    "That is not a web link. Copy the whole address, starting with https://.";
/// Said of `file:`, `javascript:` and every other scheme.
pub const ERR_SCHEME: &str = "Only http:// and https:// links can be opened.";
/// Said of an address with a user name or password in it.
pub const ERR_USER_INFO: &str =
    "That link has a user name or a password in it. Copy the link without them.";
/// Said of an address on this computer or the local network.
pub const ERR_LOCAL: &str =
    "That link leads to this computer or to a device on your own network. Only pages on the \
     internet can be opened.";
/// Said of an address over [`MAX_ADDRESS_CHARS`].
pub const ERR_TOO_LONG: &str = "That link is too long to open.";

/// Name endings that stay inside a home, an office or a computer.
const LOCAL_ENDINGS: [&str; 12] = [
    "localhost",
    "local",
    "localdomain",
    "lan",
    "home",
    "internal",
    "intranet",
    "private",
    "corp",
    "arpa",
    "test",
    "invalid",
];

/// Sites that play their films copy-protected, so Windows hands lumap a black picture.
const PROTECTED: [&str; 11] = [
    "netflix.com",
    "disneyplus.com",
    "primevideo.com",
    "hulu.com",
    "max.com",
    "hbomax.com",
    "paramountplus.com",
    "peacocktv.com",
    "tv.apple.com",
    "nowtv.com",
    "crunchyroll.com",
];

/// A web address lumap may open.
#[derive(Clone, PartialEq, Eq)]
pub struct PageAddress {
    href: String,
    host: String,
    port: u16,
    youtube: bool,
}

/// Never the whole address: it can say what somebody watches or carry a private key.
impl std::fmt::Debug for PageAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PageAddress")
            .field("site", &self.site())
            .finish_non_exhaustive()
    }
}

impl PageAddress {
    /// Reads `raw`, or says in a sentence why it cannot be opened. A `YouTube` link of any
    /// shape (`youtu.be`, Shorts, live, the phone site) becomes that film's own page.
    pub fn read(raw: &str) -> Result<Self, String> {
        let text = raw.trim();
        if text.is_empty() {
            return Err(ERR_NOT_A_LINK.into());
        }
        if text.chars().count() > MAX_ADDRESS_CHARS {
            return Err(ERR_TOO_LONG.into());
        }
        // A browser reads a backslash as a slash, so it could hide the real name.
        if text
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
        {
            return Err(ERR_NOT_A_LINK.into());
        }
        let Some((scheme, rest)) = text.split_once("://") else {
            return Err(if text.contains(':') {
                ERR_SCHEME.into()
            } else {
                ERR_NOT_A_LINK.into()
            });
        };
        let scheme = scheme.to_ascii_lowercase();
        let usual = match scheme.as_str() {
            "https" => 443,
            "http" => 80,
            _ => return Err(ERR_SCHEME.into()),
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(end);
        if authority.contains('@') {
            return Err(ERR_USER_INFO.into());
        }
        let (host, port) = split_port(authority, usual)?;
        let host = checked_host(&host)?;
        let tail = escaped(tail);
        if let Some(film) = youtube_film(&host, &tail) {
            return Ok(Self {
                href: film,
                host: "www.youtube.com".into(),
                port: 443,
                youtube: true,
            });
        }
        let shown_port = if port == usual {
            String::new()
        } else {
            format!(":{port}")
        };
        let slash = if tail.starts_with('/') { "" } else { "/" };
        Ok(Self {
            href: format!("{scheme}://{host}{shown_port}{slash}{tail}"),
            youtube: is_youtube(&host),
            host,
            port,
        })
    }

    /// The whole address, plain ASCII, safe to hand to a browser as one argument.
    #[must_use]
    pub fn href(&self) -> &str {
        &self.href
    }

    /// The name (or public number) the address is at.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port it is asked at.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// What a person is told: the site, never the rest of the address.
    #[must_use]
    pub fn site(&self) -> &str {
        self.host.strip_prefix("www.").unwrap_or(&self.host)
    }

    /// A page of `YouTube`.
    #[must_use]
    pub const fn is_youtube(&self) -> bool {
        self.youtube
    }

    /// The site usually plays copy-protected films, which come out black.
    #[must_use]
    pub fn usually_protected(&self) -> bool {
        PROTECTED
            .iter()
            .any(|p| self.host == *p || self.host.ends_with(&format!(".{p}")))
    }
}

fn split_port(authority: &str, usual: u16) -> Result<(String, u16), String> {
    let bad = || ERR_NOT_A_LINK.to_string();
    let (host, port) = if authority.starts_with('[') {
        let close = authority.find(']').ok_or_else(bad)?;
        let after = &authority[close + 1..];
        let port = match after.strip_prefix(':') {
            Some(p) => p,
            None if after.is_empty() => "",
            None => return Err(bad()),
        };
        (&authority[..=close], port)
    } else {
        authority.split_once(':').unwrap_or((authority, ""))
    };
    let port = match port {
        "" => usual,
        p if p.bytes().all(|b| b.is_ascii_digit()) => {
            p.parse().ok().filter(|n| *n != 0).ok_or_else(bad)?
        }
        _ => return Err(bad()),
    };
    Ok((host.to_ascii_lowercase(), port))
}

/// The host as it is asked for, or why it may not be.
fn checked_host(host: &str) -> Result<String, String> {
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        let ip: Ipv6Addr = inner.parse().map_err(|_| ERR_NOT_A_LINK.to_string())?;
        return if public_ip(IpAddr::V6(ip)) {
            Ok(format!("[{ip}]"))
        } else {
            Err(ERR_LOCAL.into())
        };
    }
    let name = host.strip_suffix('.').unwrap_or(host);
    let labels: Vec<&str> = name.split('.').collect();
    let well_formed = name.len() <= 253
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && l.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        });
    if !well_formed {
        return Err(ERR_NOT_A_LINK.into());
    }
    let last = labels.last().copied().unwrap_or("");
    // A browser reads `127.1`, `0x7f.0.0.1` and `2130706433` as numbers. Only the plain form
    // is understood here, and every other is refused.
    if last.starts_with(|c: char| c.is_ascii_digit()) {
        return match name.parse::<Ipv4Addr>() {
            Ok(ip) if public_ip(IpAddr::V4(ip)) => Ok(name.to_string()),
            _ => Err(ERR_LOCAL.into()),
        };
    }
    if labels.len() < 2 || LOCAL_ENDINGS.contains(&last) {
        return Err(ERR_LOCAL.into());
    }
    Ok(name.to_string())
}

/// The path, query and fragment with everything but plain ASCII, and the quotes and brackets a
/// command line could trip over, written as `%XX`.
fn escaped(tail: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(tail.len());
    for b in tail.bytes() {
        if b.is_ascii_graphic() && !matches!(b, b'"' | b'<' | b'>' | b'^' | b'`' | b'|') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn is_youtube(host: &str) -> bool {
    matches!(host, "youtube.com" | "youtu.be" | "youtube-nocookie.com")
        || host.ends_with(".youtube.com")
        || host.ends_with(".youtube-nocookie.com")
}

/// The film's own page for any `YouTube` link that names a film.
fn youtube_film(host: &str, tail: &str) -> Option<String> {
    if !is_youtube(host) {
        return None;
    }
    let tail = tail.split('#').next().unwrap_or("");
    let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
    let value = |name: &str| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v)
    };
    let mut parts = path.split('/').filter(|p| !p.is_empty());
    let first = parts.next();
    let id = if host == "youtu.be" {
        first
    } else {
        match first {
            Some("watch") => value("v"),
            Some("shorts" | "live" | "embed" | "v") => parts.next(),
            _ => None,
        }
    }?;
    let plain = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    if id.len() != 11 || !plain(id) {
        return None;
    }
    let mut page = format!("https://www.youtube.com/watch?v={id}");
    for (asked, kept) in [("list", "list"), ("t", "t"), ("start", "t")] {
        if let Some(v) = value(asked).filter(|v| !v.is_empty() && plain(v)) {
            page.push('&');
            page.push_str(kept);
            page.push('=');
            page.push_str(v);
        }
    }
    Some(page)
}

/// True for an address out on the internet: not this computer, not the local network, and
/// none of the ranges kept for other uses.
#[must_use]
pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => public_v6(ip),
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        || a >= 240
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19)))
}

fn public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let inner = |hi: u16, lo: u16| {
        let [a, b] = hi.to_be_bytes();
        let [c, d] = lo.to_be_bytes();
        public_v4(Ipv4Addr::new(a, b, c, d))
    };
    // An IPv4 address in an IPv6 coat is judged by what is inside it.
    if s[..5] == [0; 5] && s[5] == 0xffff {
        return inner(s[6], s[7]);
    }
    if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return inner(s[6], s[7]);
    }
    if s[0] == 0x2002 {
        return inner(s[1], s[2]);
    }
    // Only 2000::/3 is out on the internet; 2001:0::/32 tunnels, 2001:db8::/32 is for books.
    (s[0] & 0xe000) == 0x2000 && !(s[0] == 0x2001 && (s[1] == 0 || s[1] == 0x0db8))
}

/// Whether two addresses are on the same network, as far as numbers can tell: the same IPv6
/// /64. (IPv4 at home is never public, so [`public_ip`] has already refused it.)
#[must_use]
pub fn same_network(here: IpAddr, there: IpAddr) -> bool {
    match (here, there) {
        (IpAddr::V6(a), IpAddr::V6(b)) => a.segments()[..4] == b.segments()[..4],
        (a, b) => a == b,
    }
}

/// Endings under which a country gives out names one step further in (`bbc.co.uk`).
const SHARED_ENDINGS: [&str; 12] = [
    "ac", "co", "com", "edu", "go", "gob", "gov", "gouv", "ne", "net", "or", "org",
];

/// A site's name in two: what stands in front, and the end that says whose it is. Anybody can
/// put any words in front (`youtube.com.watch.example.net` belongs to `example.net`), so a
/// question shows the whole name and lets the end stand out. A number is one piece.
#[must_use]
pub fn front_and_owner(site: &str) -> (&str, &str) {
    let labels: Vec<&str> = site.split('.').collect();
    let last = labels.last().copied().unwrap_or("");
    if site.starts_with('[') || last.starts_with(|c: char| c.is_ascii_digit()) {
        return ("", site);
    }
    let shared =
        last.len() == 2 && labels.len() > 2 && SHARED_ENDINGS.contains(&labels[labels.len() - 2]);
    let owned = if shared { 3 } else { 2 };
    let front = labels.len().saturating_sub(owned);
    let cut: usize = labels[..front].iter().map(|l| l.len() + 1).sum();
    site.split_at(cut)
}

/// Where a tap on the picture of a window lands in the window, in the window's own pixels.
///
/// The capture keeps the window's shape: its picture starts at the top left corner of the
/// frame, and what is left over at the right or the bottom is black. A tap on that black is
/// `None`. `x` and `y` are 0 to 1 across the whole frame.
#[must_use]
pub fn spot_in_window(x: f64, y: f64, frame: (u32, u32), window: (u32, u32)) -> Option<(u32, u32)> {
    let inside = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
    if !inside(x) || !inside(y) || frame.0 == 0 || frame.1 == 0 || window.0 == 0 || window.1 == 0 {
        return None;
    }
    let (fw, fh) = (f64::from(frame.0), f64::from(frame.1));
    let (ww, wh) = (f64::from(window.0), f64::from(window.1));
    let scale = (fw / ww).min(fh / wh);
    // Half a frame pixel of slack: a frame is rounded to even sizes.
    let slack = 0.5 / scale;
    let (px, py) = (x * fw / scale, y * fh / scale);
    if px > ww + slack || py > wh + slack {
        return None;
    }
    Some(((px as u32).min(window.0 - 1), (py as u32).min(window.1 - 1)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn href(raw: &str) -> String {
        PageAddress::read(raw).unwrap().href().to_string()
    }

    fn refused(raw: &str) -> String {
        match PageAddress::read(raw) {
            Err(why) => why,
            Ok(page) => panic!("{raw} was let through as {}", page.href()),
        }
    }

    #[test]
    fn every_shape_of_youtube_link_becomes_the_films_own_page() {
        let film = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
        for raw in [
            "https://youtu.be/dQw4w9WgXcQ?si=abc123",
            "https://m.youtube.com/watch?v=dQw4w9WgXcQ&feature=share",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://youtube.com/live/dQw4w9WgXcQ#x",
            "http://www.youtube.com/embed/dQw4w9WgXcQ",
            "  https://music.youtube.com/watch?v=dQw4w9WgXcQ ",
        ] {
            assert_eq!(href(raw), film, "{raw}");
            assert!(PageAddress::read(raw).unwrap().is_youtube());
            assert_eq!(PageAddress::read(raw).unwrap().site(), "youtube.com");
        }
        assert_eq!(
            href("https://youtu.be/dQw4w9WgXcQ?t=43s&list=PL_1-2"),
            format!("{film}&list=PL_1-2&t=43s")
        );
        // No film named, or not an id: the page as it is, still YouTube.
        let home = PageAddress::read("https://www.youtube.com/@somebody").unwrap();
        assert_eq!(home.href(), "https://www.youtube.com/@somebody");
        assert!(home.is_youtube());
        assert_eq!(
            href("https://youtube.com/watch?v=short"),
            "https://youtube.com/watch?v=short"
        );
    }

    #[test]
    fn an_ordinary_page_keeps_its_address_and_nothing_can_break_out_of_it() {
        let page = PageAddress::read("HTTPS://Example.COM:8443/a?q=\"x\"&r=caf\u{e9}").unwrap();
        assert_eq!(
            page.href(),
            "https://example.com:8443/a?q=%22x%22&r=caf%C3%A9"
        );
        assert_eq!((page.host(), page.port()), ("example.com", 8443));
        assert!(!page.is_youtube() && !page.usually_protected());
        assert_eq!(href("http://example.com?x=1"), "http://example.com/?x=1");
        assert_eq!(href("https://example.com.:443"), "https://example.com/");
        assert_eq!(href("https://93.184.216.34/"), "https://93.184.216.34/");
        assert_eq!(
            href("https://[2606:4700:4700::1111]:8080/"),
            "https://[2606:4700:4700::1111]:8080/"
        );
        // Its debug text never holds the whole address.
        assert!(!format!("{page:?}").contains("q="));
        assert!(PageAddress::read("https://www.netflix.com/watch/1")
            .unwrap()
            .usually_protected());
        assert!(!PageAddress::read("https://notnetflix.com/")
            .unwrap()
            .usually_protected());
    }

    #[test]
    fn the_end_of_a_name_says_whose_it_is_and_nothing_of_it_is_lost() {
        for (site, front, owner) in [
            ("youtube.com", "", "youtube.com"),
            (
                "youtube.com.watch.video.player.evil.example",
                "youtube.com.watch.video.player.",
                "evil.example",
            ),
            ("news.bbc.co.uk", "news.", "bbc.co.uk"),
            ("bbc.co.uk", "", "bbc.co.uk"),
            ("co.uk", "", "co.uk"),
            ("t.co", "", "t.co"),
            ("93.184.216.34", "", "93.184.216.34"),
            ("[2606:4700::1111]", "", "[2606:4700::1111]"),
        ] {
            assert_eq!(front_and_owner(site), (front, owner), "{site}");
        }
    }

    #[test]
    fn other_schemes_passwords_and_nonsense_are_refused() {
        for raw in [
            "file:///C:/x",
            "javascript:alert(1)",
            "edge://settings",
            "ftp://a.com/",
        ] {
            assert_eq!(refused(raw), ERR_SCHEME, "{raw}");
        }
        assert_eq!(refused("https://me:pw@example.com/"), ERR_USER_INFO);
        assert_eq!(refused("https://youtube.com@evil.example/"), ERR_USER_INFO);
        for raw in [
            "",
            "hello",
            "https://",
            "https://a b.com/",
            "https://good.com\\@evil.com/",
            "https://a..com/",
            "https://example.com:0/",
            "https://example.com:99999/",
            "https://example.com:8x/",
            "https://b\u{fc}cher.de/",
            "https://[::1/",
            "https://[nonsense]/",
            "https://[2606:4700:4700::1111]x/",
        ] {
            assert_eq!(refused(raw), ERR_NOT_A_LINK, "{raw}");
        }
        let long = format!("https://example.com/{}", "a".repeat(MAX_ADDRESS_CHARS));
        assert_eq!(refused(&long), ERR_TOO_LONG);
    }

    #[test]
    fn this_computer_and_the_local_network_are_refused_however_they_are_written() {
        for raw in [
            "http://localhost:9000/",
            "http://localhost./",
            "http://x.localhost/",
            "http://router/",
            "http://nas.local/",
            "http://tv.lan/",
            "http://box.home.arpa/",
            "http://127.0.0.1/",
            "http://127.1/",
            "http://2130706433/",
            "http://0x7f.0.0.1/",
            "http://0177.0.0.1/",
            "http://10.0.0.5/",
            "http://172.16.0.1/",
            "http://192.168.1.1/",
            "http://169.254.169.254/",
            "http://100.64.0.1/",
            "http://0.0.0.0/",
            "http://[::1]/",
            "http://[fe80::1]/",
            "http://[fd00::1]/",
            "http://[::ffff:192.168.1.1]/",
        ] {
            assert_eq!(refused(raw), ERR_LOCAL, "{raw}");
        }
    }

    #[test]
    fn a_looked_up_number_is_public_only_out_on_the_internet() {
        let public = |s: &str| public_ip(s.parse().unwrap());
        for yes in [
            "8.8.8.8",
            "2606:4700::1",
            "64:ff9b::808:808",
            "2002:808:808::1",
        ] {
            assert!(public(yes), "{yes}");
        }
        for no in [
            "198.18.0.1",
            "192.0.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "203.0.113.9",
            "250.1.1.1",
            "::",
            "::7f00:1",
            "ff02::1",
            "2001:db8::1",
            "2001::1",
            "64:ff9b::a00:1",
            "2002:c0a8:101::1",
        ] {
            assert!(!public(no), "{no}");
        }
        let v6 = |s: &str| s.parse::<IpAddr>().unwrap();
        assert!(same_network(v6("2a00:1:2:3::5"), v6("2a00:1:2:3:9::1")));
        assert!(!same_network(v6("2a00:1:2:3::5"), v6("2a00:1:2:4::5")));
        assert!(same_network(v6("9.9.9.9"), v6("9.9.9.9")));
        assert!(!same_network(v6("9.9.9.9"), v6("2a00::1")));
    }

    #[test]
    fn a_tap_lands_on_the_same_spot_of_the_window() {
        // The same shape: straight through, whatever the two sizes are.
        assert_eq!(
            spot_in_window(0.5, 0.5, (640, 360), (2560, 1440)),
            Some((1280, 720))
        );
        assert_eq!(
            spot_in_window(1.0, 1.0, (640, 360), (1280, 720)),
            Some((1279, 719))
        );
        // A wide frame for a tall window: the picture is at the left, black at the right.
        assert_eq!(
            spot_in_window(0.25, 0.5, (1000, 500), (500, 500)),
            Some((250, 250))
        );
        assert_eq!(spot_in_window(0.75, 0.5, (1000, 500), (500, 500)), None);
        // And black at the bottom for a wide window in a tall frame.
        assert_eq!(spot_in_window(0.5, 0.9, (500, 1000), (500, 500)), None);
        for (x, y) in [(-0.1, 0.5), (0.5, 1.1), (f64::NAN, 0.5)] {
            assert_eq!(spot_in_window(x, y, (10, 10), (10, 10)), None);
        }
        assert_eq!(spot_in_window(0.5, 0.5, (0, 10), (10, 10)), None);
        assert_eq!(spot_in_window(0.5, 0.5, (10, 10), (10, 0)), None);
    }
}
