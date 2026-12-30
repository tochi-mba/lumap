//! The secure door and its certificate, over real sockets with a real TLS client.

#![allow(clippy::unwrap_used)]

use super::cert;
use super::*;
use crate::web::{RemoteServer, RemoteState};
use rustls::pki_types::ServerName;
use std::net::IpAddr;

const DAY: u64 = 24 * 60 * 60;
const NOW: u64 = 1_800_000_000;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn a_certificate_names_this_machine_and_lasts_less_than_phones_allow() {
    let made = cert::make(&names(&["192.168.1.20", " 192.168.1.20 ", ""]), NOW).unwrap();
    assert_eq!(made.info.names, ["127.0.0.1", "192.168.1.20", "localhost"]);
    assert_eq!(made.info.expires, NOW + cert::LIFETIME_DAYS * DAY);
    const { assert!(cert::LIFETIME_DAYS < 398, "Safari refuses longer ones") };
    assert!(made.cert_pem.starts_with("-----BEGIN CERTIFICATE-----"));
    assert!(made.key_pem.contains("PRIVATE KEY"));
    let dbg = format!("{made:?}");
    assert!(
        !dbg.contains("PRIVATE KEY") && !dbg.contains(&made.key_pem),
        "RemoteCertificate Debug leaked private key: {dbg}"
    );
    assert!(dbg.contains("[REDACTED]"));
    assert!(server_config(&made).is_ok());
    // Every one has a key of its own.
    assert_ne!(cert::make(&[], NOW).unwrap().key_pem, made.key_pem);
    // A key that is not the certificate's is refused, not served.
    let mut mixed = made.clone();
    mixed.key_pem = cert::make(&[], NOW).unwrap().key_pem;
    assert!(server_config(&mixed).is_err());
    mixed.cert_pem = String::new();
    assert!(server_config(&mixed).is_err());
}

#[test]
fn a_certificate_serves_while_it_names_every_address_and_has_time_left() {
    let info = cert::CertInfo {
        names: names(&["127.0.0.1", "192.168.1.20", "localhost"]),
        expires: NOW + 100 * DAY,
    };
    assert!(info.serves(&names(&["192.168.1.20"]), NOW));
    assert!(info.serves(&[], NOW));
    assert!(!info.serves(&names(&["10.0.0.5"]), NOW));
    assert!(!info.serves(&[], NOW + (100 - cert::RENEW_DAYS) * DAY));
}

#[test]
fn a_kept_certificate_is_used_again_until_an_address_is_new_or_it_runs_out() {
    let dir = tempfile::tempdir().unwrap();
    let lan = names(&["192.168.1.20"]);
    let (first, made) = cert::load_or_make(dir.path(), &lan, NOW).unwrap();
    assert!(made);
    for file in [cert::CERT_FILE, cert::KEY_FILE, cert::INFO_FILE] {
        assert!(dir.path().join(file).is_file(), "{file}");
    }
    let (again, made) = cert::load_or_make(dir.path(), &lan, NOW + DAY).unwrap();
    assert!(!made, "phones are not asked again for nothing");
    assert_eq!(again, first);
    let (fewer, made) = cert::load_or_make(dir.path(), &[], NOW).unwrap();
    assert!(!made);
    assert_eq!(fewer, first);

    // At the venue the computer has another address: a certificate that names it.
    let venue = names(&["10.0.0.5"]);
    let (moved, made) = cert::load_or_make(dir.path(), &venue, NOW).unwrap();
    assert!(made);
    assert_ne!(moved.key_pem, first.key_pem);
    assert!(moved.info.names.contains(&"10.0.0.5".to_string()));
    assert_eq!(cert::load(dir.path()).unwrap(), moved);

    // Close to running out: made again.
    let late = NOW + (cert::LIFETIME_DAYS - cert::RENEW_DAYS) * DAY;
    let (renewed, made) = cert::load_or_make(dir.path(), &venue, late).unwrap();
    assert!(made);
    assert!(renewed.info.expires > moved.info.expires);

    // A damaged file is made again rather than served.
    std::fs::write(dir.path().join(cert::KEY_FILE), "not a key").unwrap();
    assert!(cert::load(dir.path()).is_none());
    assert!(cert::load_or_make(dir.path(), &venue, late).unwrap().1);
    std::fs::write(dir.path().join(cert::INFO_FILE), "{").unwrap();
    assert!(cert::load(dir.path()).is_none());
}

// ---- the door -------------------------------------------------------------------------

/// A TLS client that trusts the certificate in `dir` and nothing else.
fn client_for(dir: &std::path::Path) -> Arc<rustls::ClientConfig> {
    let pem = std::fs::read(dir.join(cert::CERT_FILE)).unwrap();
    let mut roots = rustls::RootCertStore::empty();
    for c in CertificateDer::pem_slice_iter(&pem) {
        roots.add(c.unwrap()).unwrap();
    }
    Arc::new(
        rustls::ClientConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}

/// One request over TLS to 127.0.0.1, checked against the certificate: status and body.
fn https(addr: SocketAddr, config: &Arc<rustls::ClientConfig>, request: &str) -> (u16, String) {
    let name = ServerName::from(IpAddr::from([127, 0, 0, 1]));
    let conn = rustls::ClientConnection::new(Arc::clone(config), name).unwrap();
    let tcp = TcpStream::connect(addr).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut tls = rustls::StreamOwned::new(conn, tcp);
    tls.write_all(request.as_bytes()).unwrap();
    let mut raw = Vec::new();
    if let Err(e) = tls.read_to_end(&mut raw) {
        assert_eq!(e.kind(), std::io::ErrorKind::UnexpectedEof, "{e}");
    }
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, body.to_string())
}

fn get(path: &str, headers: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{headers}Connection: close\r\n\r\n")
}

#[test]
fn the_secure_door_serves_the_same_page_and_holds_to_the_same_tokens() {
    let dir = tempfile::tempdir().unwrap();
    let mut server = RemoteServer::bind(0).unwrap();
    server.publish(RemoteState {
        name: "Secure show".into(),
        ..RemoteState::default()
    });
    assert_eq!(server.secure_addr(), None);
    let (door, made) = server.serve_secure_for(dir.path(), 0, &[]).unwrap();
    assert!(made);
    assert_eq!(server.secure_addr(), Some(door));
    let addr = SocketAddr::from(([127, 0, 0, 1], door.port()));
    let client = client_for(dir.path());

    // The page loads without a token (it has to, to ask for the PIN); the API does not.
    let (status, page) = https(addr, &client, &get("/", ""));
    assert_eq!(status, 200);
    assert!(page.contains("<title>lumap remote"));
    assert_eq!(https(addr, &client, &get("/api/state", "")).0, 401);
    let guest = format!(
        "Authorization: Bearer {}\r\n",
        server.role_token(crate::web::RemoteRole::Guest)
    );
    assert_eq!(https(addr, &client, &get("/api/companion", &guest)).0, 403);

    // With the token: the state, which says where the secure door is.
    let full = format!("Authorization: Bearer {}\r\n", server.token());
    let (status, body) = https(addr, &client, &get("/api/state", &full));
    assert_eq!(status, 200, "{body}");
    let state: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(state["name"], "Secure show");
    assert_eq!(state["secure_port"], door.port());

    // A POST is checked as on the plain port: the phone's own Origin is let through.
    let post = format!(
        "POST /api/cue/go HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://127.0.0.1:{port}\r\n{full}Content-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}",
        port = door.port()
    );
    assert_eq!(https(addr, &client, &post).0, 200);
    let mut commands = Vec::new();
    for _ in 0..200 {
        commands.extend(server.drain());
        if !commands.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(commands, vec![crate::web::RemoteCommand::CueGo(None)]);

    // Opened again on the same port, with the same certificate.
    let (again, made) = server
        .serve_secure_for(dir.path(), door.port(), &[])
        .unwrap();
    assert_eq!((again.port(), made), (door.port(), false));
    assert_eq!(https(addr, &client, &get("/", "")).0, 200);

    // Cookies set over HTTPS carry the Secure flag.
    let pair_body = serde_json::json!({ "pin": server.pin() }).to_string();
    let pair_req = format!(
        "POST /api/pair HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{pair_body}",
        pair_body.len(),
        port = door.port()
    );
    let name = ServerName::from(IpAddr::from([127, 0, 0, 1]));
    let conn = rustls::ClientConnection::new(Arc::clone(&client), name).unwrap();
    let tcp = TcpStream::connect(addr).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut tls = rustls::StreamOwned::new(conn, tcp);
    tls.write_all(pair_req.as_bytes()).unwrap();
    let mut raw = Vec::new();
    let _ = tls.read_to_end(&mut raw);
    let pair_resp = String::from_utf8_lossy(&raw);
    assert!(pair_resp.starts_with("HTTP/1.1 200"), "{pair_resp}");
    assert!(
        pair_resp.contains("; Secure"),
        "HTTPS pairing cookie missing Secure attribute: {pair_resp}"
    );
}

#[test]
fn a_silent_or_plain_connection_gets_nothing_and_holds_up_no_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut server = RemoteServer::bind(0).unwrap();
    let (door, _) = server.serve_secure_for(dir.path(), 0, &[]).unwrap();
    let addr = SocketAddr::from(([127, 0, 0, 1], door.port()));

    // Someone connects and says nothing; a phone is still served at once.
    let _silent = TcpStream::connect(addr).unwrap();
    assert_eq!(https(addr, &client_for(dir.path()), &get("/", "")).0, 200);

    // Plain HTTP to the secure port is answered with no page (at most a TLS alert).
    let mut plain = TcpStream::connect(addr).unwrap();
    plain
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    plain.write_all(get("/", "").as_bytes()).unwrap();
    let mut reply = Vec::new();
    let _ = plain.read_to_end(&mut reply);
    assert!(!String::from_utf8_lossy(&reply).contains("HTTP/1.1"));

    // A client that does not trust this certificate gets no connection.
    let other = tempfile::tempdir().unwrap();
    cert::load_or_make(other.path(), &[], crate::web::unix_secs()).unwrap();
    let stranger = client_for(other.path());
    let name = ServerName::from(IpAddr::from([127, 0, 0, 1]));
    let conn = rustls::ClientConnection::new(stranger, name).unwrap();
    let mut tls = rustls::StreamOwned::new(conn, TcpStream::connect(addr).unwrap());
    assert!(
        tls.write_all(get("/", "").as_bytes()).is_err() || {
            let mut sink = Vec::new();
            tls.read_to_end(&mut sink).is_err()
        }
    );
}
