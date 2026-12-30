//! A connection to an action camera that leaves by a chosen network adapter.
//!
//! Every action camera is at the same address on a network of its own, so on a computer joined
//! to two of them the address alone does not say which is meant: the adapter does. The standard
//! library opens a connection by whatever route the system prefers and cannot be told
//! otherwise, so a socket is made, bound to the adapter's address and then connected.

use rustix::event::{poll, PollFd, PollFlags, Timespec};
use rustix::io::Errno;
use rustix::net::{AddressFamily, SocketFlags, SocketType};
use std::io::{Error, ErrorKind, Result};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

/// Connects to `to` within `patience`, from the adapter whose address is `from` when one is
/// named. An address this computer no longer has (a show made on another computer, a network
/// joined again) is no reason to lose the camera: the system then picks the route.
pub(super) fn connect(
    to: SocketAddr,
    from: Option<Ipv4Addr>,
    patience: Duration,
) -> Result<TcpStream> {
    match from.filter(|from| is_here(*from)) {
        Some(from) => bound(to, from, patience),
        None => TcpStream::connect_timeout(&to, patience),
    }
}

/// True when `address` is one of this computer's. Nothing is sent. It also starts the system's
/// sockets on Windows, which [`bound`] relies on.
fn is_here(address: Ipv4Addr) -> bool {
    UdpSocket::bind((address, 0)).is_ok()
}

fn bound(to: SocketAddr, from: Ipv4Addr, patience: Duration) -> Result<TcpStream> {
    let until = Instant::now() + patience;
    #[cfg(target_os = "linux")]
    let flags = SocketFlags::CLOEXEC;
    #[cfg(not(target_os = "linux"))]
    let flags = SocketFlags::empty();
    let made = rustix::net::socket_with(AddressFamily::INET, SocketType::STREAM, flags, None)?;
    // A child process must not inherit the connection: it would hold the camera after lumap has
    // let go. The standard library's copy of a socket is never inherited.
    let stream = TcpStream::from(made).try_clone()?;
    rustix::net::bind(&stream, &SocketAddrV4::new(from, 0))?;
    stream.set_nonblocking(true)?;
    match rustix::net::connect(&stream, &to) {
        Ok(()) => {}
        Err(Errno::INPROGRESS | Errno::WOULDBLOCK) => wait(&stream, until)?,
        Err(e) => return Err(e.into()),
    }
    stream.set_nonblocking(false)?;
    Ok(stream)
}

/// Waits for a connection under way to be made, or to fail.
fn wait(stream: &TcpStream, until: Instant) -> Result<()> {
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Error::new(ErrorKind::TimedOut, "connection timed out"));
        }
        let left = Timespec::try_from(left).map_err(|_| Error::from(ErrorKind::InvalidInput))?;
        let mut waited = [PollFd::new(stream, PollFlags::OUT)];
        match poll(&mut waited, Some(&left)) {
            Ok(0) | Err(Errno::INTR) => {}
            Ok(_) => {
                return match stream.take_error()? {
                    Some(failed) => Err(failed),
                    None => stream.peer_addr().map(|_| ()),
                }
            }
            Err(e) => return Err(e.into()),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    const PATIENCE: Duration = Duration::from_secs(5);

    #[test]
    fn a_connection_leaves_from_the_address_it_is_given() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let to = listener.local_addr().unwrap();
        let second = Ipv4Addr::new(127, 0, 0, 2);
        // A Mac has to be given its second loopback address by hand; without it there is
        // nothing to leave from.
        if is_here(second) {
            let mut ours = connect(to, Some(second), PATIENCE).unwrap();
            let (mut theirs, from) = listener.accept().unwrap();
            assert_eq!(from.ip(), second);
            // It waits for what it reads, like any other connection.
            theirs.write_all(b"hello").unwrap();
            let mut heard = [0u8; 5];
            ours.read_exact(&mut heard).unwrap();
            assert_eq!(&heard, b"hello");
        }
        let home = Ipv4Addr::LOCALHOST;
        let _ours = connect(to, Some(home), PATIENCE).unwrap();
        assert_eq!(listener.accept().unwrap().1.ip(), home);

        // An address that is not this computer's (one kept for documentation).
        let elsewhere = Ipv4Addr::new(192, 0, 2, 7);
        assert!(!is_here(elsewhere));
        let _ours = connect(to, Some(elsewhere), PATIENCE).unwrap();
        assert_eq!(listener.accept().unwrap().1.ip(), home);
    }

    #[test]
    fn nobody_there_is_an_error_and_not_a_connection() {
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let to = closed.local_addr().unwrap();
        drop(closed);
        assert!(connect(to, Some(Ipv4Addr::LOCALHOST), PATIENCE).is_err());
    }
}
