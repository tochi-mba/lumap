//! Where every change is sent back to (OSC feedback): reading what the person typed, looking up
//! a name without holding the frame up, and refusing lumap's own port, where each value would
//! come back, be applied and be sent again without end.

use super::Editor;
use lumap_control::feedback::{comes_back, OscFeedback};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// Why lumap's own port is refused, where the person typed it.
pub const TALKS_TO_ITSELF: &str = "That is lumap's own port, so it would talk to itself. Choose \
                                   the port your other app listens on.";

/// Finds the address of a computer's name; it may take seconds.
type Find = fn(&str, u16) -> Result<SocketAddr, String>;

/// What the person asked for and is not in force.
#[derive(Debug, Default)]
pub(super) struct Aim {
    looking: Option<Looking>,
    /// What was typed, and why it was refused.
    refused: Option<(String, String)>,
}

/// A name being looked up on a thread of its own.
#[derive(Debug)]
struct Looking {
    /// What was typed.
    target: String,
    found: Receiver<Result<SocketAddr, String>>,
}

/// What was typed, read without asking the network anything.
#[derive(Debug, PartialEq, Eq)]
enum Typed {
    Address(SocketAddr),
    Name(String, u16),
}

fn read(target: &str) -> Result<Typed, String> {
    if let Ok(address) = target.parse() {
        return Ok(Typed::Address(address));
    }
    let wrong =
        || format!("{target}: write the address, a colon and the port, such as 192.168.1.20:9001");
    let (host, port) = target.rsplit_once(':').ok_or_else(wrong)?;
    let port: u16 = port.parse().map_err(|_| wrong())?;
    if host.is_empty() || host.contains(char::is_whitespace) {
        return Err(wrong());
    }
    // `::1:9000`, with the brackets left out.
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(Typed::Address(SocketAddr::new(ip, port)));
    }
    if host.eq_ignore_ascii_case("localhost") {
        return Ok(Typed::Address(SocketAddr::new(
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            port,
        )));
    }
    Ok(Typed::Name(host.to_string(), port))
}

/// Asks the operating system, which may ask the network.
fn find(host: &str, port: u16) -> Result<SocketAddr, String> {
    (host, port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "it has no address".to_string())
}

impl Editor {
    /// Sets (or clears) the OSC feedback destination, `address:port` or `name:port`. A name is
    /// looked up on a thread: until [`Self::poll_feedback`] has the answer, and whenever the
    /// new one is refused, the old destination stays in force.
    ///
    /// # Errors
    ///
    /// It cannot be read, no socket opens for it, or it is lumap's own port on this computer.
    pub fn set_feedback(&mut self, target: &str) -> Result<(), String> {
        self.aim_feedback(target, find)
    }

    fn aim_feedback(&mut self, target: &str, find: Find) -> Result<(), String> {
        self.feedback_aim = Aim::default();
        let target = target.trim();
        if target.is_empty() {
            self.feedback = None;
            return Ok(());
        }
        let done = match read(target) {
            Ok(Typed::Address(address)) => self.open_feedback(target, address),
            Ok(Typed::Name(host, port)) => {
                let (tx, found) = channel();
                std::thread::Builder::new()
                    .name("lumap-osc-name".into())
                    .spawn(move || {
                        let _ = tx.send(find(&host, port));
                    })
                    .map(|_| {
                        self.feedback_aim.looking = Some(Looking {
                            target: target.to_string(),
                            found,
                        });
                    })
                    .map_err(|e| format!("{target}: {e}"))
            }
            Err(why) => Err(why),
        };
        if let Err(why) = &done {
            self.feedback_aim.refused = Some((target.to_string(), why.clone()));
        }
        done
    }

    /// Takes the answer for a name being looked up, once it is there. Returns what was typed
    /// when it is in force from now on, so that the app remembers it.
    pub fn poll_feedback(&mut self) -> Option<String> {
        let found = match self.feedback_aim.looking.as_ref()?.found.try_recv() {
            Ok(found) => found,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("the search for it stopped".to_string()),
        };
        let target = self.feedback_aim.looking.take()?.target;
        let done = match found {
            Ok(address) => self.open_feedback(&target, address),
            Err(why) => Err(format!("{target} was not found: {why}")),
        };
        match done {
            Ok(()) => Some(target),
            Err(why) => {
                self.status.clone_from(&why);
                self.feedback_aim.refused = Some((target, why));
                None
            }
        }
    }

    fn open_feedback(&mut self, target: &str, address: SocketAddr) -> Result<(), String> {
        let own = self.own_osc_port();
        if comes_back(address, own) {
            return Err(TALKS_TO_ITSELF.to_string());
        }
        let mut feedback = OscFeedback::new(address).map_err(|e| format!("{target}: {e}"))?;
        feedback.keep_off(own);
        self.feedback = Some(feedback);
        Ok(())
    }

    /// The port lumap listens for OSC on, while it does.
    fn own_osc_port(&self) -> Option<u16> {
        self.osc.as_ref().map(|s| s.local_addr().port())
    }

    /// Tells the sender which port is lumap's own, whenever that changes. When its target is that
    /// port now, it sends nothing until one of the two changes, and the status line says so.
    pub(super) fn keep_feedback_off_own_port(&mut self) {
        let own = self.own_osc_port();
        if let Some(feedback) = &mut self.feedback {
            feedback.keep_off(own);
            if feedback.held_back() {
                self.status = format!("Changes are not sent back. {TALKS_TO_ITSELF}");
            }
        }
    }

    /// Whether what is typed so far is lumap's own port on this computer. A name is not looked
    /// up for this.
    #[must_use]
    pub fn feedback_would_come_back(&self, typed: &str) -> bool {
        matches!(read(typed.trim()), Ok(Typed::Address(at)) if comes_back(at, self.own_osc_port()))
    }

    /// The destination whose name is being looked up.
    #[must_use]
    pub fn feedback_looking_for(&self) -> Option<&str> {
        self.feedback_aim
            .looking
            .as_ref()
            .map(|l| l.target.as_str())
    }

    /// Why `typed` was refused, when it is what was last asked for and refused: another
    /// destination typed since is not blamed for it.
    #[must_use]
    pub fn feedback_refused(&self, typed: &str) -> Option<&str> {
        self.feedback_aim
            .refused
            .as_ref()
            .filter(|(target, _)| target == typed.trim())
            .map(|(_, why)| why.as_str())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
    use lumap_core::project::demo_project;
    use std::net::UdpSocket;
    use std::time::{Duration, Instant};

    fn editor() -> Editor {
        Editor::new(demo_project(), None)
    }

    fn master(e: &mut Editor, to: f64) {
        let address = ParamAddress::parse("/show/master").unwrap();
        let value = ParamValue::Number(to);
        assert!(e.handle_control(&ParamPatch { address, value }, 0.0));
    }

    /// Waits for the look-up to end, and gives what it put in force.
    fn found(e: &mut Editor) -> Option<String> {
        let deadline = Instant::now() + Duration::from_secs(20);
        while e.feedback_looking_for().is_some() {
            assert!(Instant::now() < deadline, "the look-up never ended");
            if let Some(target) = e.poll_feedback() {
                return Some(target);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        None
    }

    #[test]
    fn lumaps_own_port_is_refused_and_the_old_target_stays() {
        let mut e = editor();
        let port = e.start_ephemeral_osc();
        let desk = UdpSocket::bind("127.0.0.1:0").unwrap();
        let there = desk.local_addr().unwrap();
        // Another program on this computer is fine.
        e.set_feedback(&there.to_string()).unwrap();
        for own in [
            "127.0.0.1",
            "localhost",
            "LOCALHOST",
            "0.0.0.0",
            "[::1]",
            "::1",
            "[::ffff:127.0.0.1]",
        ] {
            let typed = format!(" {own}:{port} ");
            assert!(e.feedback_would_come_back(&typed), "{typed}");
            assert_eq!(
                e.set_feedback(&typed),
                Err(TALKS_TO_ITSELF.to_string()),
                "{typed}"
            );
            assert_eq!(e.feedback_refused(&typed), Some(TALKS_TO_ITSELF));
            assert_eq!(e.feedback_refused("desk:9001"), None, "not that one");
            assert_eq!(e.feedback.as_ref().unwrap().target(), there, "{typed}");
        }
        if let Some(ip) = lumap_control::web::lan_ip() {
            assert!(e.set_feedback(&format!("{ip}:{port}")).is_err(), "{ip}");
        }
        assert!(!e.feedback_would_come_back(&there.to_string()));
        let typed = format!("localhost:{}", there.port());
        e.set_feedback(&typed).unwrap();
        assert_eq!(e.feedback_refused(&typed), None);
        assert_eq!(e.feedback.as_ref().unwrap().target(), there);
    }

    #[test]
    fn a_name_is_looked_up_beside_the_frame_and_refused_when_it_is_this_computer() {
        let mut e = editor();
        let port = e.start_ephemeral_osc();
        let slow: Find = |_, port| {
            std::thread::sleep(Duration::from_millis(400));
            Ok(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port))
        };
        let asked = Instant::now();
        let itself = format!("stage-laptop:{port}");
        e.aim_feedback(&itself, slow).unwrap();
        assert!(asked.elapsed() < Duration::from_millis(300), "no waiting");
        assert!(e.feedback.is_none() && e.feedback_looking_for().is_some());
        assert_eq!(found(&mut e), None);
        assert!(e.feedback.is_none());
        assert_eq!(e.feedback_refused(&itself), Some(TALKS_TO_ITSELF));
        assert_eq!(e.status, TALKS_TO_ITSELF);

        // The same name on another port is another program's.
        let quick: Find = |_, port| Ok(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port));
        let other = port.checked_add(1).unwrap_or(port - 1);
        let typed = format!("stage-laptop:{other}");
        e.aim_feedback(&typed, quick).unwrap();
        assert_eq!(found(&mut e), Some(typed));
        assert_eq!(e.feedback.as_ref().unwrap().target().port(), other);

        // A name nobody knows is said, and leaves what was there.
        e.aim_feedback("nowhere:9001", |_, _| Err("no such name".into()))
            .unwrap();
        assert_eq!(found(&mut e), None);
        assert_eq!(
            e.feedback_refused("nowhere:9001"),
            Some("nowhere:9001 was not found: no such name")
        );
        assert_eq!(e.feedback.as_ref().unwrap().target().port(), other);
    }

    #[test]
    fn osc_started_on_the_targets_port_later_hears_nothing_of_itself() {
        let port = {
            let s = UdpSocket::bind("127.0.0.1:0").unwrap();
            s.local_addr().unwrap().port()
        };
        let mut e = editor();
        // Not lumap's port yet, so it is taken; the settings are read in this order too.
        e.set_feedback(&format!("127.0.0.1:{port}")).unwrap();
        e.set_osc_port_with_bind(port, false).unwrap();
        assert!(e.feedback.as_ref().unwrap().held_back());
        assert!(e.status.contains(TALKS_TO_ITSELF), "{}", e.status);
        master(&mut e, 0.5);
        let osc = e.osc.as_ref().unwrap();
        assert_eq!(osc.recv_timeout(Duration::from_millis(400)), None);
        // Closed, the port is free for another program again.
        e.set_osc_port_with_bind(0, false).unwrap();
        assert!(!e.feedback.as_ref().unwrap().held_back());
    }

    #[test]
    fn what_is_typed_is_read_without_asking_the_network() {
        for wrong in ["", "desk", "desk:", ":9000", "a b:9000", "desk:70000"] {
            assert!(read(wrong).is_err(), "{wrong:?}");
        }
        assert_eq!(read("desk:9001"), Ok(Typed::Name("desk".into(), 9001)));
        assert_eq!(
            read("::1:9001"),
            Ok(Typed::Address("[::1]:9001".parse().unwrap()))
        );
    }
}
