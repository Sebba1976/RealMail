// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
use super::*;
use mailcraft_eas::wbxml::{Node, encode};
use mailcraft_eas::{air, hierarchy};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};
use std::time::Duration;

fn settings(url: &str) -> Settings<'_> {
    Settings { url, username: "ada@example.org", device_id: "RealMailSyntheticDevice", trusted: "" }
}

fn fake(responses: Vec<(u16, Vec<u8>, &'static str)>) -> (String, JoinHandle<Vec<Vec<u8>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/Microsoft-Server-ActiveSync", listener.local_addr().unwrap());
    let thread = thread::spawn(move || {
        let mut requests = Vec::new();
        for (status, body, extra) in responses {
            let (mut socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") {
                assert!(request.len() < 64 * 1024);
                socket.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&request);
            let len = head
                .lines()
                .find_map(|line| {
                    line.split_once(':')
                        .filter(|(name, _)| name.eq_ignore_ascii_case("Content-Length"))
                        .and_then(|(_, value)| value.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            assert!(len <= mailcraft_eas::wbxml::MAX_BYTES);
            let mut payload = vec![0; len];
            socket.read_exact(&mut payload).unwrap();
            request.extend(payload);
            requests.push(request);
            write!(
                socket,
                "HTTP/1.1 {status} Synthetic\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n",
                mailcraft_eas::CONTENT_TYPE,
                body.len()
            )
            .unwrap();
            socket.write_all(&body).unwrap();
        }
        requests
    });
    (address, thread)
}

fn sync(key: &str, more: bool) -> Vec<u8> {
    let mut collection = vec![Node::text(air::KEY, key), Node::text(air::COLLECTION_ID, "inbox"), Node::text(air::STATUS, "1")];
    if more {
        collection.push(Node::branch(air::MORE, vec![]));
    }
    encode(&Node::branch(air::SYNC, vec![Node::branch(air::COLLECTIONS, vec![Node::branch(air::COLLECTION, collection)])])).unwrap()
}

#[test]
fn password_folder_sync_uses_the_typed_endpoint_and_encoded_user() {
    let body = encode(&Node::branch(
        hierarchy::SYNC,
        vec![
            Node::text(hierarchy::STATUS, "1"),
            Node::text(hierarchy::KEY, "one"),
            Node::branch(hierarchy::CHANGES, vec![Node::text(hierarchy::COUNT, "0")]),
        ],
    ))
    .unwrap();
    let (url, server) = fake(vec![(200, body, "")]);
    let client = Client::new(settings(&url), Credential::Password("synthetic-password")).unwrap();
    assert_eq!(client.folder_sync("0", &AtomicBool::new(false)).unwrap().key, "one");
    let requests = server.join().unwrap();
    let request = String::from_utf8_lossy(&requests[0]);
    assert!(request.starts_with(
        "POST /Microsoft-Server-ActiveSync?Cmd=FolderSync&User=ada%40example.org&DeviceId=RealMailSyntheticDevice&DeviceType=RealMail HTTP/1.1"
    ));
    assert!(request.contains("MS-ASProtocolVersion: 14.1\r\n"));
    assert!(request.contains(&format!("Authorization: Basic {}\r\n", STANDARD.encode(b"ada@example.org:synthetic-password"))));
    assert!(!format!("{client:?}").contains("synthetic"));
}

#[test]
fn each_saved_page_advances_once_and_initial_key_exchange_does_not_end_the_run() {
    let (url, server) = fake(vec![(200, sync("one", false), ""), (200, sync("two", true), ""), (200, sync("three", false), "")]);
    let client = Client::new(settings(&url), Credential::Password("synthetic-password")).unwrap();
    let mut cursor = Cursor::new("inbox", "0").unwrap();
    let mut saved = Vec::new();
    assert!(
        client
            .sync_folder(&mut cursor, &AtomicBool::new(false), &mut |page| {
                saved.push(page.key.clone());
                Ok(())
            })
            .unwrap()
    );
    assert_eq!(saved, ["one", "two", "three"]);
    assert_eq!(cursor.key(), "three");
    assert_eq!(server.join().unwrap().len(), 3);
}

#[test]
fn failure_after_a_saved_page_keeps_that_pages_key() {
    let (url, server) = fake(vec![(200, sync("one", true), ""), (503, vec![], "Retry-After: 120\r\n")]);
    let client = Client::new(settings(&url), Credential::Password("synthetic-password")).unwrap();
    let mut cursor = Cursor::new("inbox", "old").unwrap();
    let result = client.sync_folder(&mut cursor, &AtomicBool::new(false), &mut |_| Ok(()));
    assert!(matches!(result, Err(NetError::Busy { retry_after: Some(120), .. })));
    assert_eq!(cursor.key(), "one");
    assert_eq!(server.join().unwrap().len(), 2);
}

#[test]
fn persistence_failure_keeps_the_previous_key_and_stops_requests() {
    let (url, server) = fake(vec![(200, sync("next", true), "")]);
    let client = Client::new(settings(&url), Credential::Password("synthetic-password")).unwrap();
    let mut cursor = Cursor::new("inbox", "old").unwrap();
    assert!(client.sync_folder(&mut cursor, &AtomicBool::new(false), &mut |_| Err(config("Synthetic persistence failure"))).is_err());
    assert_eq!(cursor.key(), "old");
    assert_eq!(server.join().unwrap().len(), 1);
}

#[test]
fn redirects_and_authentication_errors_never_retry_or_follow_location() {
    for status in [301, 302, 307, 308, 451, 401, 403, 449] {
        let (url, server) = fake(vec![(status, vec![], "Location: https://attacker.example/Microsoft-Server-ActiveSync\r\n")]);
        let client = Client::new(settings(&url), Credential::Password("synthetic-password")).unwrap();
        assert!(client.sync_page("inbox", "old", &AtomicBool::new(false)).is_err());
        assert_eq!(server.join().unwrap().len(), 1);
    }
}

#[test]
fn cancellation_sends_nothing_and_does_not_change_the_cursor() {
    let client = Client::new(settings("http://127.0.0.1:1/Microsoft-Server-ActiveSync"), Credential::Password("synthetic-password")).unwrap();
    let mut cursor = Cursor::new("inbox", "old").unwrap();
    assert!(client.sync_folder(&mut cursor, &AtomicBool::new(true), &mut |_| panic!("must not persist anything")).is_err());
    assert_eq!(cursor.key(), "old");
}

#[test]
fn microsoft_tokens_are_confined_and_passwords_never_go_to_exchange_online() {
    for url in ["https://outlook.office365.com/Microsoft-Server-ActiveSync", "https://outlook.office.com/Microsoft-Server-ActiveSync"] {
        assert!(Client::new(settings(url), Credential::MicrosoftOAuth("synthetic-token")).is_ok());
        assert!(Client::new(settings(url), Credential::Password("synthetic-password")).is_err());
    }
    for url in [
        "https://attacker.example/Microsoft-Server-ActiveSync",
        "https://outlook.office365.com.attacker.example/Microsoft-Server-ActiveSync",
        "https://outlook.office365.com:8443/Microsoft-Server-ActiveSync",
        "https://outlook.office365.com/other",
        "http://127.0.0.1/Microsoft-Server-ActiveSync",
    ] {
        assert!(Client::new(settings(url), Credential::MicrosoftOAuth("synthetic-token")).is_err());
    }
}

#[test]
fn hostile_settings_are_refused_before_a_connection() {
    for url in [
        "http://mail.example.org/Microsoft-Server-ActiveSync",
        "https://user:password@mail.example.org/eas",
        "https://mail.example.org/eas?Cmd=SendMail",
        "https://mail.example.org/eas#fragment",
    ] {
        assert!(Client::new(settings(url), Credential::Password("synthetic-password")).is_err());
    }
    let mut bad = settings("https://mail.example.org/eas");
    bad.device_id = "\r\nInjected";
    assert!(Client::new(bad, Credential::Password("synthetic-password")).is_err());
    let mut bad = settings("https://mail.example.org/eas");
    bad.username = "ada\r\nInjected";
    assert!(Client::new(bad, Credential::Password("synthetic-password")).is_err());
}

#[test]
fn oauth_requests_the_eas_audience_without_graph_permissions() {
    let oauth = mailcraft_model::OAuth { client_id: "synthetic-client-id".into(), ..Default::default() };
    let endpoints = crate::oauth::Endpoints::for_resource(&oauth, crate::oauth::Resource::ActiveSync);
    assert!(endpoints.scope.split_whitespace().any(|scope| scope == "https://outlook.office365.com/EAS.AccessAsUser.All"));
    assert!(!endpoints.scope.contains("graph.microsoft.com"));
    assert!(endpoints.consent.is_empty());
}

#[test]
fn fork_updates_are_bound_to_realmail_and_download_nothing_without_fork_keys() {
    assert_eq!(crate::update::REPOSITORY, "https://github.com/Sebba1976/RealMail");
    assert_eq!(crate::update::RENAMED, crate::update::REPOSITORY);
    // The fork starts without installer signing keys; source snapshots must never trigger
    // binary downloads trusted by upstream MailCraft keys.
    assert!(crate::update_download::release_keys().is_empty());
}
