//! Which of this machine's addresses a phone should be sent to.
//!
//! The old answer was "whatever the default route uses", which is wrong exactly when it
//! matters: with a VPN up, or with WSL or Hyper-V installed, that is an address no phone on
//! the Wi-Fi can reach. This module lists the interfaces (the OS does the listing, see
//! `platform.rs`), tells a real network from a virtual one by its name and address, and picks
//! the one a phone is most likely on. The person can still choose another.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How long the default route's address is trusted before it is asked for again.
const PROBE_TTL: Duration = Duration::from_secs(30);

/// What kind of network an interface is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NicKind {
    /// Wi-Fi or Ethernet: where a phone can be.
    Lan,
    /// A VPN, a virtual switch (WSL, Hyper-V, Docker, a VM's host-only network) or a tunnel:
    /// where a phone almost never is.
    Virtual,
}

/// One address this machine can be reached on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanInterface {
    /// The interface's name as the OS gives it (`Wi-Fi`, `eth0`, `vEthernet (WSL)`).
    pub name: String,
    /// Its IPv4 address.
    pub ip: Ipv4Addr,
    /// Whether a phone can be expected there.
    pub kind: NicKind,
}

impl LanInterface {
    /// The line the network picker shows: `Wi-Fi: 192.168.1.20`, with a note on a virtual one.
    #[must_use]
    pub fn label(&self) -> String {
        match self.kind {
            NicKind::Lan => format!("{}: {}", self.name, self.ip),
            NicKind::Virtual => format!("{}: {} (virtual or VPN)", self.name, self.ip),
        }
    }
}

/// Names that begin like this are virtual on Linux and macOS (`docker0`, `utun3`, `wg0`).
const VIRTUAL_PREFIXES: [&str; 17] = [
    "docker",
    "br-",
    "veth",
    "virbr",
    "vmnet",
    "vboxnet",
    "tun",
    "tap",
    "utun",
    "wg",
    "zt",
    "tailscale",
    "ppp",
    "ipsec",
    "awdl",
    "llw",
    "bridge",
];

/// Names that contain this are virtual on Windows (`vEthernet (WSL)`, `Tailscale`).
const VIRTUAL_WORDS: [&str; 20] = [
    "vethernet",
    "wsl",
    "hyper-v",
    "virtual",
    "vmware",
    "virtualbox",
    "docker",
    "tailscale",
    "zerotier",
    "wireguard",
    "openvpn",
    "nordlynx",
    "proton",
    "wintun",
    "tap-",
    "vpn",
    "tunnel",
    "loopback",
    "bluetooth",
    "anyconnect",
];

/// Tells a real network from a virtual one by the interface's name and address.
#[must_use]
pub fn classify(name: &str, ip: Ipv4Addr) -> NicKind {
    let lower = name.trim().to_ascii_lowercase();
    let [a, b, ..] = ip.octets();
    // 100.64.0.0/10 is carrier-grade NAT space: on a desk it means Tailscale or a mesh VPN.
    let cgnat = a == 100 && (64..128).contains(&b);
    if cgnat
        || VIRTUAL_PREFIXES.iter().any(|p| lower.starts_with(p))
        || VIRTUAL_WORDS.iter().any(|w| lower.contains(w))
    {
        NicKind::Virtual
    } else {
        NicKind::Lan
    }
}

/// How likely a phone is on this address's network: home and venue Wi-Fi first.
fn range_rank(ip: Ipv4Addr) -> u8 {
    match ip.octets() {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        [172, b, ..] if (16..32).contains(&b) => 2,
        _ => 3,
    }
}

/// Makes the list the picker shows from what the OS listed: loopback and self-assigned
/// addresses dropped, real networks first, the likeliest first among them.
#[must_use]
pub fn interfaces_from(listed: Vec<(String, Ipv4Addr)>) -> Vec<LanInterface> {
    let mut out: Vec<LanInterface> = Vec::new();
    for (name, ip) in listed {
        if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() {
            continue;
        }
        if out.iter().any(|known| known.ip == ip) {
            continue;
        }
        let kind = classify(&name, ip);
        out.push(LanInterface { name, ip, kind });
    }
    out.sort_by_key(|nic| (nic.kind, range_rank(nic.ip)));
    out
}

/// The address to send a phone to. `probe` is the default route's address: it wins when it
/// is on a real network (or when nothing was listed), and loses to the likeliest real network
/// when it is a VPN's or a virtual switch's.
#[must_use]
pub fn pick_lan_ip(interfaces: &[LanInterface], probe: Option<Ipv4Addr>) -> Option<Ipv4Addr> {
    let kind_of = |ip: Ipv4Addr| {
        interfaces
            .iter()
            .find(|nic| nic.ip == ip)
            .map(|nic| nic.kind)
    };
    if let Some(ip) = probe {
        let known = kind_of(ip)
            .or_else(|| (classify("", ip) == NicKind::Virtual).then_some(NicKind::Virtual));
        if known != Some(NicKind::Virtual) {
            return Some(ip);
        }
    }
    interfaces
        .iter()
        .find(|nic| nic.kind == NicKind::Lan)
        .map(|nic| nic.ip)
        .or(probe)
        .or_else(|| interfaces.first().map(|nic| nic.ip))
}

/// Whether an address the person picked earlier is still worth pointing a phone at: this
/// machine still has it, or nothing has been listed to say otherwise. A network picked at
/// home is not there at the venue, and a link to it would open nothing.
#[must_use]
pub fn still_present(picked: IpAddr, interfaces: &[LanInterface]) -> bool {
    picked.is_loopback()
        || interfaces.is_empty()
        || interfaces.iter().any(|nic| IpAddr::V4(nic.ip) == picked)
}

/// Reads `Name|1.2.3.4` lines (what the Windows listing prints).
#[must_use]
pub fn parse_pipe_list(text: &str) -> Vec<(String, Ipv4Addr)> {
    text.lines()
        .filter_map(|line| {
            let (name, ip) = line.trim().rsplit_once('|')?;
            Some((name.trim().to_string(), ip.trim().parse().ok()?))
        })
        .collect()
}

/// Reads `ip -o -4 addr show` (Linux): `2: eth0    inet 10.0.0.5/24 brd ...`.
#[must_use]
pub fn parse_ip_addr(text: &str) -> Vec<(String, Ipv4Addr)> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            // The first word is the interface's index.
            let name = words.nth(1)?;
            if words.next()? != "inet" {
                return None;
            }
            let ip = words.next()?.split('/').next()?.parse().ok()?;
            // A veth's name carries its peer: `eth0@if12`.
            let name = name.split('@').next().unwrap_or(name);
            Some((name.trim_end_matches(':').to_string(), ip))
        })
        .collect()
}

/// Reads `ifconfig` (macOS and the BSDs): a `name: flags=...` line, then indented `inet`
/// lines that belong to it.
#[must_use]
pub fn parse_ifconfig(text: &str) -> Vec<(String, Ipv4Addr)> {
    let mut out = Vec::new();
    let mut name = String::new();
    for line in text.lines() {
        if !line.starts_with(char::is_whitespace) {
            name = line
                .split([':', ' ', '\t'])
                .next()
                .unwrap_or_default()
                .to_string();
            continue;
        }
        let mut words = line.split_whitespace();
        if words.next() != Some("inet") {
            continue;
        }
        let Some(word) = words.next() else { continue };
        if let Ok(ip) = word.trim_start_matches("addr:").parse() {
            if !name.is_empty() {
                out.push((name.clone(), ip));
            }
        }
    }
    out
}

struct Cache {
    /// The default route's address and when it was read.
    probe: Option<(Instant, Option<Ipv4Addr>)>,
    interfaces: Vec<LanInterface>,
    listed: bool,
    listing: bool,
}

fn cache() -> MutexGuard<'static, Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            Mutex::new(Cache {
                probe: None,
                interfaces: Vec::new(),
                listed: false,
                listing: false,
            })
        })
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Asks the OS for its interfaces on a thread (the listing runs a system tool and can take a
/// second on Windows), unless that is already under way.
fn list_in_background() {
    {
        let mut cache = cache();
        if cache.listing {
            return;
        }
        cache.listing = true;
    }
    let spawned = std::thread::Builder::new()
        .name("lumap-remote-nics".into())
        .spawn(|| {
            let found = interfaces_from(crate::platform::list_ipv4_interfaces());
            let mut cache = cache();
            cache.interfaces = found;
            cache.listed = true;
            cache.listing = false;
        });
    if spawned.is_err() {
        cache().listing = false;
    }
}

/// The address the default route would use, cached for [`PROBE_TTL`]. When it changes (another
/// Wi-Fi, a VPN coming up), the interfaces are listed again.
fn probed() -> Option<Ipv4Addr> {
    let now = Instant::now();
    let before = {
        let cache = cache();
        match cache.probe {
            Some((at, ip)) if now.saturating_duration_since(at) < PROBE_TTL => return ip,
            Some((_, ip)) => Some(ip),
            None => None,
        }
    };
    let ip = probe_lan_ip();
    cache().probe = Some((now, ip));
    if before != Some(ip) {
        list_in_background();
    }
    ip
}

fn probe_lan_ip() -> Option<Ipv4Addr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    // Connecting a UDP socket sends nothing; it only selects the outbound interface.
    s.connect("192.0.2.1:9").ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// This machine's addresses as last listed, real networks first. Empty until the first
/// listing finishes; calling this starts one.
#[must_use]
pub fn lan_interfaces() -> Vec<LanInterface> {
    let (interfaces, listed) = {
        let cache = cache();
        (cache.interfaces.clone(), cache.listed)
    };
    if !listed {
        list_in_background();
    }
    interfaces
}

/// Lists the interfaces again (the picker's *Rescan* button, after plugging in a cable).
pub fn rescan_lan_interfaces() {
    cache().probe = None;
    list_in_background();
}

/// The LAN address other devices can reach this machine on, best effort: the default route's
/// unless that is a VPN or a virtual switch, in which case the likeliest real network's.
#[must_use]
pub fn lan_ip() -> Option<IpAddr> {
    let probe = probed();
    pick_lan_ip(&lan_interfaces(), probe).map(IpAddr::V4)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn ip(text: &str) -> Ipv4Addr {
        text.parse().unwrap()
    }

    fn nic(name: &str, address: &str) -> (String, Ipv4Addr) {
        (name.to_string(), ip(address))
    }

    #[test]
    fn real_networks_are_told_from_virtual_ones() {
        for (name, address) in [
            ("Wi-Fi", "192.168.1.20"),
            ("Ethernet", "10.0.0.5"),
            ("Ethernet 2", "172.20.1.9"),
            ("eth0", "10.1.0.4"),
            ("en0", "192.168.64.3"),
            ("wlan0", "192.168.0.12"),
            ("Local Area Connection* 1", "192.168.137.1"),
        ] {
            assert_eq!(classify(name, ip(address)), NicKind::Lan, "{name}");
        }
        for (name, address) in [
            ("vEthernet (WSL (Hyper-V firewall))", "172.29.64.1"),
            ("vEthernet (Default Switch)", "172.17.0.1"),
            ("VirtualBox Host-Only Network", "192.168.56.1"),
            ("VMware Network Adapter VMnet8", "192.168.80.1"),
            ("Tailscale", "100.101.102.103"),
            ("Ethernet 3", "100.64.0.9"),
            ("OpenVPN TAP-Windows6", "10.8.0.2"),
            ("NordLynx", "10.5.0.2"),
            ("Bluetooth Network Connection", "192.168.44.1"),
            ("docker0", "172.17.0.1"),
            ("br-3f2a", "172.18.0.1"),
            ("veth12ab", "172.19.0.1"),
            ("utun3", "10.6.0.2"),
            ("wg0", "10.7.0.2"),
            ("tun0", "10.9.0.2"),
            ("bridge100", "192.168.2.1"),
            ("  TAILSCALE  ", "192.168.1.5"),
        ] {
            assert_eq!(classify(name, ip(address)), NicKind::Virtual, "{name}");
        }
    }

    #[test]
    fn the_list_puts_real_networks_first_and_drops_what_no_phone_reaches() {
        let list = interfaces_from(vec![
            nic("Loopback Pseudo-Interface 1", "127.0.0.1"),
            nic("vEthernet (WSL)", "172.29.64.1"),
            nic("Ethernet", "10.0.0.5"),
            nic("Wi-Fi", "192.168.1.20"),
            nic("Wi-Fi", "192.168.1.20"),
            nic("Ethernet 2", "169.254.10.10"),
            nic("Odd", "0.0.0.0"),
            nic("Venue", "172.20.0.7"),
            nic("Public", "8.8.4.4"),
        ]);
        let shown: Vec<String> = list.iter().map(LanInterface::label).collect();
        assert_eq!(
            shown,
            [
                "Wi-Fi: 192.168.1.20",
                "Ethernet: 10.0.0.5",
                "Venue: 172.20.0.7",
                "Public: 8.8.4.4",
                "vEthernet (WSL): 172.29.64.1 (virtual or VPN)",
            ]
        );
        assert!(interfaces_from(Vec::new()).is_empty());
    }

    #[test]
    fn a_vpn_or_a_virtual_switch_never_wins_over_a_real_network() {
        let list = interfaces_from(vec![
            nic("Tailscale", "100.101.102.103"),
            nic("vEthernet (WSL)", "172.29.64.1"),
            nic("Ethernet", "10.0.0.5"),
            nic("Wi-Fi", "192.168.1.20"),
        ]);
        // The default route is a real network: keep it, even if another ranks higher.
        assert_eq!(
            pick_lan_ip(&list, Some(ip("10.0.0.5"))),
            Some(ip("10.0.0.5"))
        );
        // The default route is the VPN (full tunnel) or the WSL switch: the Wi-Fi instead.
        for virtual_route in ["100.101.102.103", "172.29.64.1"] {
            assert_eq!(
                pick_lan_ip(&list, Some(ip(virtual_route))),
                Some(ip("192.168.1.20")),
                "{virtual_route}"
            );
        }
        // No default route at all (no gateway on a show network): the likeliest real network.
        assert_eq!(pick_lan_ip(&list, None), Some(ip("192.168.1.20")));
        // Nothing listed yet: the default route as it is, unless its address alone says VPN
        // and there is nothing better, in which case it is still the only answer.
        assert_eq!(
            pick_lan_ip(&[], Some(ip("192.168.1.9"))),
            Some(ip("192.168.1.9"))
        );
        assert_eq!(
            pick_lan_ip(&[], Some(ip("100.64.0.1"))),
            Some(ip("100.64.0.1"))
        );
        assert_eq!(pick_lan_ip(&[], None), None);
        // Only virtual networks: the default route, or failing that the first of them.
        let only_virtual = interfaces_from(vec![nic("vEthernet (WSL)", "172.29.64.1")]);
        assert_eq!(
            pick_lan_ip(&only_virtual, Some(ip("172.29.64.1"))),
            Some(ip("172.29.64.1"))
        );
        assert_eq!(pick_lan_ip(&only_virtual, None), Some(ip("172.29.64.1")));
        // An address the listing does not know is trusted: the listing may be stale.
        assert_eq!(
            pick_lan_ip(&list, Some(ip("192.168.7.7"))),
            Some(ip("192.168.7.7"))
        );
    }

    #[test]
    fn a_picked_network_is_kept_only_while_this_machine_has_it() {
        let list = interfaces_from(vec![nic("Wi-Fi", "192.168.1.20")]);
        let picked = |text: &str| IpAddr::V4(ip(text));
        assert!(still_present(picked("192.168.1.20"), &list));
        assert!(!still_present(picked("10.0.0.5"), &list), "left at home");
        assert!(still_present(picked("127.0.0.1"), &list), "this machine");
        assert!(still_present(picked("10.0.0.5"), &[]), "nothing listed yet");
        assert!(!still_present("fe80::1".parse().unwrap(), &list));
    }

    #[test]
    fn the_windows_listing_is_read() {
        let text = "Wi-Fi|192.168.1.20\r\nvEthernet (WSL (Hyper-V firewall))|172.29.64.1\r\n\r\nLoopback Pseudo-Interface 1|127.0.0.1\r\nA|B|10.0.0.9\r\nbroken line\r\nBad|not-an-ip\r\n";
        assert_eq!(
            parse_pipe_list(text),
            [
                nic("Wi-Fi", "192.168.1.20"),
                nic("vEthernet (WSL (Hyper-V firewall))", "172.29.64.1"),
                nic("Loopback Pseudo-Interface 1", "127.0.0.1"),
                nic("A|B", "10.0.0.9"),
            ]
        );
    }

    #[test]
    fn the_linux_listing_is_read() {
        let text = "1: lo    inet 127.0.0.1/8 scope host lo\\       valid_lft forever preferred_lft forever\n\
                    2: eth0    inet 10.1.0.4/24 brd 10.1.0.255 scope global eth0\\       valid_lft forever\n\
                    5: eth1@if6    inet 172.17.0.2/16 scope global eth1\n\
                    3: docker0    inet 172.17.0.1/16 brd 172.17.255.255 scope global docker0\n\
                    4: wlan0    inet6 fe80::1/64 scope link\n\
                    6: bad    inet nonsense/24\n\
                    short\n";
        assert_eq!(
            parse_ip_addr(text),
            [
                nic("lo", "127.0.0.1"),
                nic("eth0", "10.1.0.4"),
                nic("eth1", "172.17.0.2"),
                nic("docker0", "172.17.0.1"),
            ]
        );
    }

    #[test]
    fn the_mac_listing_is_read() {
        let text = "lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384\n\
                    \tinet 127.0.0.1 netmask 0xff000000\n\
                    \tinet6 ::1 prefixlen 128\n\
                    en0: flags=8863<UP,BROADCAST,RUNNING> mtu 1500\n\
                    \tether aa:bb:cc:dd:ee:ff\n\
                    \tinet 192.168.1.10 netmask 0xffffff00 broadcast 192.168.1.255\n\
                    utun3: flags=8051<UP,POINTOPOINT,RUNNING> mtu 1380\n\
                    \tinet 10.6.0.2 --> 10.6.0.1 netmask 0xffffffff\n\
                    eth0      Link encap:Ethernet  HWaddr 00:11:22:33:44:55\n\
                    \x20         inet addr:10.0.0.7  Bcast:10.0.0.255  Mask:255.255.255.0\n\
                    \tinet\n\
                    \tinet garbage\n";
        assert_eq!(
            parse_ifconfig(text),
            [
                nic("lo0", "127.0.0.1"),
                nic("en0", "192.168.1.10"),
                nic("utun3", "10.6.0.2"),
                nic("eth0", "10.0.0.7"),
            ]
        );
        assert!(
            parse_ifconfig("\tinet 10.0.0.1\n").is_empty(),
            "no name yet"
        );
    }

    #[test]
    fn this_machine_answers() {
        // Whatever the machine has, the answers are consistent and never loopback.
        let _ = lan_ip();
        rescan_lan_interfaces();
        let deadline = Instant::now() + Duration::from_secs(45);
        while cache().listing && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(cache().listed, "the OS listing finished");
        let listed = lan_interfaces();
        assert!(listed.iter().all(|nic| !nic.ip.is_loopback()));
        let ranked: Vec<NicKind> = listed.iter().map(|nic| nic.kind).collect();
        assert!(
            ranked.windows(2).all(|w| w[0] <= w[1]),
            "real networks first"
        );
        if let Some(IpAddr::V4(ip)) = lan_ip() {
            assert!(!ip.is_loopback() && !ip.is_unspecified());
        }
    }
}
