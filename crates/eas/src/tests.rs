// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
use super::*;
use proptest::prelude::*;
use wbxml::{Node, Tag, decode, encode};

fn response(folder: &str, key: &str, more: bool, commands: Vec<Node>) -> Vec<u8> {
    let mut children = vec![Node::text(air::KEY, key), Node::text(air::COLLECTION_ID, folder), Node::text(air::STATUS, "1")];
    if more {
        children.push(Node::branch(air::MORE, vec![]));
    }
    children.push(Node::branch(air::COMMANDS, commands));
    encode(&Node::branch(air::SYNC, vec![Node::branch(air::COLLECTIONS, vec![Node::branch(air::COLLECTION, children)])])).unwrap()
}

fn add(id: &str) -> Node {
    Node::branch(air::ADD, vec![Node::text(air::ID, id), Node::branch(air::DATA, vec![Node::text(Tag(2, 0x14), "Synthetic subject")])])
}

#[test]
fn folder_sync_matches_independent_wire_vector() {
    // WBXML 1.3, unknown public ID, UTF-8, empty string table; page 7; FolderSync/SyncKey=0.
    let wire = [3, 1, 106, 0, 0, 7, 0x56, 0x52, 3, b'0', 0, 1, 1];
    assert_eq!(folder_sync_request("0").unwrap(), wire);
    assert_eq!(decode(&wire).unwrap().one(hierarchy::KEY).unwrap().value().unwrap(), "0");
}

#[test]
fn folder_hierarchy_count_and_status_are_required() {
    let root = Node::branch(
        hierarchy::SYNC,
        vec![
            Node::text(hierarchy::STATUS, "1"),
            Node::text(hierarchy::KEY, "next"),
            Node::branch(
                hierarchy::CHANGES,
                vec![
                    Node::text(hierarchy::COUNT, "1"),
                    Node::branch(
                        hierarchy::ADD,
                        vec![
                            Node::text(hierarchy::ID, "inbox"),
                            Node::text(hierarchy::PARENT, "0"),
                            Node::text(hierarchy::NAME, "Inbox"),
                            Node::text(hierarchy::TYPE, "2"),
                        ],
                    ),
                ],
            ),
        ],
    );
    let bytes = encode(&root).unwrap();
    let page = parse_folder_sync(&bytes, "0").unwrap();
    assert_eq!(page.key, "next");
    assert_eq!(page.changed.len(), 1);
    assert!(page.changed[0].is_mail());
    for end in 0..bytes.len() {
        assert!(parse_folder_sync(&bytes[..end], "0").is_err());
    }
    let mut wrong = root.clone();
    wrong.children[2].children[0] = Node::text(hierarchy::COUNT, "0");
    assert_eq!(parse_folder_sync(&encode(&wrong).unwrap(), "0"), Err(Error::Malformed));
}

#[test]
fn initial_key_exchange_must_be_followed_by_an_actual_read() {
    let request = decode(&sync_request("inbox", "0").unwrap()).unwrap();
    let collection = request.one(air::COLLECTIONS).unwrap().one(air::COLLECTION).unwrap();
    assert!(collection.optional(air::GET_CHANGES).unwrap().is_none());
    let page = parse_sync(&response("inbox", "one", false, vec![]), "inbox", "0").unwrap();
    assert!(page.initialized);
    let request = decode(&sync_request("inbox", &page.key).unwrap()).unwrap();
    assert_eq!(request.one(air::COLLECTIONS).unwrap().one(air::COLLECTION).unwrap().one(air::GET_CHANGES).unwrap().value().unwrap(), "1");
    assert!(parse_sync(&[], "inbox", "0").is_err());
    assert!(parse_sync(&response("inbox", "one", false, vec![add("item")]), "inbox", "0").is_err());
}

#[test]
fn interrupted_or_unacknowledged_page_never_advances_the_cursor() {
    let mut cursor = Cursor::new("inbox", "one").unwrap();
    let bytes = response("inbox", "two", true, vec![add("first")]);
    for end in 1..bytes.len() {
        assert!(parse_sync(&bytes[..end], "inbox", cursor.key()).is_err());
    }
    let page = parse_sync(&bytes, "inbox", cursor.key()).unwrap();
    assert_eq!(cursor.key(), "one");
    assert!(page.more);
    assert_eq!(page.changed.len(), 1);
    cursor.acknowledge(&page).unwrap();
    assert_eq!(cursor.key(), "two");
    let before = cursor.clone();
    assert_eq!(cursor.acknowledge(&page), Err(Error::StalePage));
    assert_eq!(cursor, before);
    let other = parse_sync(&response("sent", "three", false, vec![]), "sent", "two").unwrap();
    assert_eq!(cursor.acknowledge(&other), Err(Error::StalePage));
    assert_eq!(cursor, before);
}

#[test]
fn empty_delta_preserves_key_and_stalled_paging_is_an_error() {
    let page = parse_sync(&[], "inbox", "one").unwrap();
    assert_eq!(page.key, "one");
    assert!(!page.more);
    assert_eq!(parse_sync(&response("inbox", "one", true, vec![]), "inbox", "one"), Err(Error::Malformed));
    // Empty intermediate pages with a progressing key are valid and must not end a full sync.
    assert!(parse_sync(&response("inbox", "two", true, vec![]), "inbox", "one").unwrap().more);
}

#[test]
fn invalid_keys_and_device_policies_are_explicit_errors() {
    for (status, expected) in [(3, Error::InvalidSyncKey), (142, Error::ProvisionRequired), (143, Error::ProvisionRequired), (5, Error::Status(5))] {
        let wire = encode(&Node::branch(air::SYNC, vec![Node::text(air::STATUS, &status.to_string())])).unwrap();
        assert_eq!(parse_sync(&wire, "inbox", "old"), Err(expected));
    }
    let wire = encode(&Node::branch(hierarchy::SYNC, vec![Node::text(hierarchy::STATUS, "9")])).unwrap();
    assert_eq!(parse_folder_sync(&wire, "old"), Err(Error::InvalidSyncKey));
}

#[test]
fn changed_properties_stay_partial_and_deletes_stay_explicit() {
    let changed = Node::branch(air::CHANGE, vec![Node::text(air::ID, "item"), Node::branch(air::DATA, vec![Node::text(Tag(2, 0x15), "1")])]);
    let deleted = Node::branch(air::SOFT_DELETE, vec![Node::text(air::ID, "gone")]);
    let page = parse_sync(&response("inbox", "next", false, vec![changed, deleted]), "inbox", "old").unwrap();
    assert!(!page.changed[0].added);
    assert_eq!(page.changed[0].data.children.len(), 1);
    assert_eq!(page.deleted, ["gone"]);
}

#[test]
fn duplicate_ids_scalars_and_wrong_collection_are_refused() {
    assert_eq!(parse_sync(&response("inbox", "next", false, vec![add("item"), add("item")]), "inbox", "old"), Err(Error::Malformed));
    assert_eq!(parse_sync(&response("other", "next", false, vec![]), "inbox", "old"), Err(Error::Malformed));
    let bytes = response("inbox", "next", false, vec![]);
    let mut root = decode(&bytes).unwrap();
    root.children[0].children[0].children.push(Node::text(air::KEY, "extra"));
    assert_eq!(parse_sync(&encode(&root).unwrap(), "inbox", "old"), Err(Error::Malformed));
}

#[test]
fn wbxml_rejects_unbounded_depth_lengths_and_trailing_data() {
    let mut nested = vec![3, 1, 106, 0];
    nested.extend(std::iter::repeat_n(0x45, wbxml::MAX_DEPTH + 1));
    nested.extend(std::iter::repeat_n(1, wbxml::MAX_DEPTH + 1));
    assert_eq!(decode(&nested), Err(Error::Limit));
    for bytes in [vec![3, 1, 106, 0, 0x45, 0xc3, 0xff, 0xff, 0xff, 0xff, 0xff], vec![3, 1, 106, 0, 5, 5], vec![3, 1, 106, 0, 0x85]] {
        assert!(decode(&bytes).is_err());
    }
    assert_eq!(decode(&vec![0; wbxml::MAX_BYTES + 1]), Err(Error::Limit));
}

#[test]
fn binary_payload_and_code_page_changes_are_read_without_executing_anything() {
    let wire = [3, 1, 106, 0, 0x45, 0, 17, 0x4b, 0xc3, 3, 0, 255, 1, 1, 1];
    let root = decode(&wire).unwrap();
    assert_eq!(root.children[0].tag, Tag(17, 11));
    assert_eq!(root.children[0].data, [0, 255, 1]);
    assert!(!format!("{root:?}").contains("255"));
}

proptest! {
    #[test]
    fn hostile_server_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..8192)) {
        let _ = decode(&bytes);
        let _ = parse_folder_sync(&bytes, "0");
        let _ = parse_sync(&bytes, "inbox", "last");
    }

    #[test]
    fn unicode_text_round_trips(text in "[^\\x00]{0,256}") {
        let node = Node::branch(Tag(0, 5), vec![Node::text(Tag(2, 0x14), &text), Node::text(Tag(0, 0x0b), "key")]);
        prop_assert_eq!(decode(&encode(&node).unwrap()).unwrap(), node);
    }
}
