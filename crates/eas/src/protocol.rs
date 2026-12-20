// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
//! MS-ASCMD FolderSync and Sync. Numeric tags are from the public MS-ASWBXML tables.

use crate::Error;
use crate::wbxml::{self, Node, Tag};

/// The protocol version implemented here, compatible with Exchange 2010 and later.
pub const VERSION: &str = "14.1";
/// HTTP content type for requests and nonempty responses.
pub const CONTENT_TYPE: &str = "application/vnd.ms-sync.wbxml";
/// Bounded number of changes requested per message page.
pub const WINDOW_SIZE: usize = 100;
/// Maximum folders in one hierarchy response.
pub const MAX_FOLDERS: usize = 10_000;
/// Maximum pages in a single run; reaching it leaves the acknowledged key for the next run.
pub const MAX_PAGES: usize = 1_000;

/// AirSync namespace tags (code page 0).
pub mod air {
    use crate::wbxml::Tag;
    pub const SYNC: Tag = Tag(0, 0x05);
    pub const ADD: Tag = Tag(0, 0x07);
    pub const CHANGE: Tag = Tag(0, 0x08);
    pub const DELETE: Tag = Tag(0, 0x09);
    pub const KEY: Tag = Tag(0, 0x0b);
    pub const ID: Tag = Tag(0, 0x0d);
    pub const STATUS: Tag = Tag(0, 0x0e);
    pub const COLLECTION: Tag = Tag(0, 0x0f);
    pub const COLLECTION_ID: Tag = Tag(0, 0x12);
    pub const GET_CHANGES: Tag = Tag(0, 0x13);
    pub const MORE: Tag = Tag(0, 0x14);
    pub const WINDOW: Tag = Tag(0, 0x15);
    pub const COMMANDS: Tag = Tag(0, 0x16);
    pub const OPTIONS: Tag = Tag(0, 0x17);
    pub const COLLECTIONS: Tag = Tag(0, 0x1c);
    pub const DATA: Tag = Tag(0, 0x1d);
    pub const SOFT_DELETE: Tag = Tag(0, 0x21);
}

/// FolderHierarchy namespace tags (code page 7).
pub mod hierarchy {
    use crate::wbxml::Tag;
    pub const NAME: Tag = Tag(7, 0x07);
    pub const ID: Tag = Tag(7, 0x08);
    pub const PARENT: Tag = Tag(7, 0x09);
    pub const TYPE: Tag = Tag(7, 0x0a);
    pub const STATUS: Tag = Tag(7, 0x0c);
    pub const CHANGES: Tag = Tag(7, 0x0e);
    pub const ADD: Tag = Tag(7, 0x0f);
    pub const DELETE: Tag = Tag(7, 0x10);
    pub const UPDATE: Tag = Tag(7, 0x11);
    pub const KEY: Tag = Tag(7, 0x12);
    pub const SYNC: Tag = Tag(7, 0x16);
    pub const COUNT: Tag = Tag(7, 0x17);
}

/// Check an opaque identifier without logging or interpreting it.
pub fn check_id(id: &str) -> Result<(), Error> {
    if id.is_empty() || id.len() > 1024 || id.chars().any(char::is_control) {
        return Err(Error::Malformed);
    }
    Ok(())
}

/// MS-ASCMD sync keys are opaque strings of up to 64 characters.
pub fn check_key(key: &str) -> Result<(), Error> {
    if key.is_empty() || key.chars().take(65).count() > 64 || key.chars().any(char::is_control) {
        return Err(Error::Malformed);
    }
    Ok(())
}

fn scalar(node: &Node, tag: Tag) -> Result<&str, Error> {
    node.one(tag)?.value()
}

fn number(node: &Node, tag: Tag) -> Result<u32, Error> {
    scalar(node, tag)?.parse().map_err(|_| Error::Malformed)
}

fn success(node: &Node, tag: Tag, invalid: u32) -> Result<(), Error> {
    match number(node, tag)? {
        1 => Ok(()),
        status if status == invalid => Err(Error::InvalidSyncKey),
        142..=144 => Err(Error::ProvisionRequired),
        status => Err(Error::Status(status)),
    }
}

/// A server folder. Debug omits its identifiers and name.
#[derive(Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: String,
    pub parent: String,
    pub name: String,
    pub kind: u32,
}

impl std::fmt::Debug for Folder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Folder").field("kind", &self.kind).finish_non_exhaustive()
    }
}

impl Folder {
    /// Mail folders supported by the 14.1 reader. Drafts (type 3) cannot sync in 14.1.
    pub fn is_mail(&self) -> bool {
        matches!(self.kind, 1 | 2 | 4 | 5 | 6 | 12)
    }
}

/// A hierarchy delta and the key that belongs to precisely this delta.
#[derive(Clone, PartialEq, Eq)]
pub struct FolderPage {
    pub from: String,
    pub key: String,
    pub changed: Vec<Folder>,
    pub deleted: Vec<String>,
}

impl std::fmt::Debug for FolderPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FolderPage").field("changed", &self.changed.len()).field("deleted", &self.deleted.len()).finish()
    }
}

/// Build one FolderSync request. Use `0` only for a new or explicitly invalidated hierarchy.
pub fn folder_sync_request(key: &str) -> Result<Vec<u8>, Error> {
    check_key(key)?;
    wbxml::encode(&Node::branch(hierarchy::SYNC, vec![Node::text(hierarchy::KEY, key)]))
}

/// Read a complete hierarchy response before exposing its new key.
pub fn parse_folder_sync(bytes: &[u8], from: &str) -> Result<FolderPage, Error> {
    check_key(from)?;
    let root = wbxml::decode(bytes)?;
    if root.tag != hierarchy::SYNC {
        return Err(Error::Malformed);
    }
    success(&root, hierarchy::STATUS, 9)?;
    let key = scalar(&root, hierarchy::KEY)?;
    check_key(key)?;
    if key == "0" {
        return Err(Error::Malformed);
    }
    let changes = root.one(hierarchy::CHANGES)?;
    if changes.children.len() > MAX_FOLDERS.saturating_add(1) {
        return Err(Error::Limit);
    }
    let count = usize::try_from(number(changes, hierarchy::COUNT)?).map_err(|_| Error::Limit)?;
    if count > MAX_FOLDERS {
        return Err(Error::Limit);
    }
    let mut page = FolderPage { from: from.into(), key: key.into(), changed: Vec::new(), deleted: Vec::new() };
    let mut seen = std::collections::HashSet::new();
    for change in &changes.children {
        if change.tag == hierarchy::COUNT {
            continue;
        }
        if !matches!(change.tag, hierarchy::ADD | hierarchy::UPDATE | hierarchy::DELETE) {
            return Err(Error::Malformed);
        }
        let id = scalar(change, hierarchy::ID)?;
        check_id(id)?;
        if !seen.insert(id) {
            return Err(Error::Malformed);
        }
        if change.tag == hierarchy::DELETE {
            page.deleted.push(id.into());
        } else {
            let parent = scalar(change, hierarchy::PARENT)?;
            check_id(parent)?;
            let name = scalar(change, hierarchy::NAME)?;
            if name.is_empty() || name.chars().take(256).count() > 255 || name.chars().any(char::is_control) {
                return Err(Error::Malformed);
            }
            page.changed.push(Folder { id: id.into(), parent: parent.into(), name: name.into(), kind: number(change, hierarchy::TYPE)? });
        }
    }
    if page.changed.len().saturating_add(page.deleted.len()) != count {
        return Err(Error::Malformed);
    }
    Ok(page)
}

/// A message delta. `data` is a possibly partial set of properties, never a replacement for
/// properties the server omitted from a Change command.
#[derive(Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub added: bool,
    pub data: Node,
}

impl std::fmt::Debug for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Item").field("added", &self.added).finish_non_exhaustive()
    }
}

/// A single collection page. Persist it and its key together; retain `from` after any failure.
#[derive(Clone, PartialEq, Eq)]
pub struct SyncPage {
    pub folder: String,
    pub from: String,
    pub key: String,
    pub changed: Vec<Item>,
    pub deleted: Vec<String>,
    pub more: bool,
    /// Initial key exchange: no message enumeration has happened yet, even without MoreAvailable.
    pub initialized: bool,
}

impl std::fmt::Debug for SyncPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyncPage").field("changed", &self.changed.len()).field("deleted", &self.deleted.len()).field("more", &self.more).finish()
    }
}

/// Build a read-only mail Sync request, in the required MS-ASCMD child order.
/// The initial request primes a collection; the next request reads its actual messages.
pub fn sync_request(folder: &str, key: &str) -> Result<Vec<u8>, Error> {
    check_id(folder)?;
    check_key(key)?;
    let mut collection = vec![Node::text(air::KEY, key), Node::text(air::COLLECTION_ID, folder)];
    if key != "0" {
        collection.extend([
            Node::text(air::GET_CHANGES, "1"),
            Node::text(air::WINDOW, &WINDOW_SIZE.to_string()),
            Node::branch(air::OPTIONS, vec![Node::branch(Tag(17, 5), vec![Node::text(Tag(17, 6), "1"), Node::text(Tag(17, 7), "65536")])]),
        ]);
    }
    wbxml::encode(&Node::branch(air::SYNC, vec![Node::branch(air::COLLECTIONS, vec![Node::branch(air::COLLECTION, collection)])]))
}

/// Read a complete response for exactly the collection requested. An empty response means no
/// changes, preserving the key. It is not valid during the initial key exchange.
pub fn parse_sync(bytes: &[u8], folder: &str, from: &str) -> Result<SyncPage, Error> {
    check_id(folder)?;
    check_key(from)?;
    let mut page = SyncPage {
        folder: folder.into(),
        from: from.into(),
        key: from.into(),
        changed: Vec::new(),
        deleted: Vec::new(),
        more: false,
        initialized: from == "0",
    };
    if bytes.is_empty() {
        if from == "0" {
            return Err(Error::Malformed);
        }
        return Ok(page);
    }
    let root = wbxml::decode(bytes)?;
    if root.tag != air::SYNC {
        return Err(Error::Malformed);
    }
    if root.optional(air::STATUS)?.is_some() {
        success(&root, air::STATUS, 3)?;
    }
    let collection = root.one(air::COLLECTIONS)?.one(air::COLLECTION)?;
    success(collection, air::STATUS, 3)?;
    if scalar(collection, air::COLLECTION_ID)? != folder {
        return Err(Error::Malformed);
    }
    let key = scalar(collection, air::KEY)?;
    check_key(key)?;
    if key == "0" {
        return Err(Error::Malformed);
    }
    page.key = key.into();
    page.more = collection.optional(air::MORE)?.is_some();
    if page.more && page.key == from {
        return Err(Error::Malformed);
    }
    if let Some(commands) = collection.optional(air::COMMANDS)? {
        if commands.children.len() > WINDOW_SIZE {
            return Err(Error::Limit);
        }
        let mut seen = std::collections::HashSet::new();
        for command in &commands.children {
            let id = scalar(command, air::ID)?;
            check_id(id)?;
            if !seen.insert(id) {
                return Err(Error::Malformed);
            }
            match command.tag {
                air::ADD | air::CHANGE => {
                    page.changed.push(Item { id: id.into(), added: command.tag == air::ADD, data: command.one(air::DATA)?.clone() })
                }
                air::DELETE | air::SOFT_DELETE => page.deleted.push(id.into()),
                _ => return Err(Error::Malformed),
            }
        }
    }
    if page.initialized && (!page.changed.is_empty() || !page.deleted.is_empty()) {
        return Err(Error::Malformed);
    }
    Ok(page)
}

/// Explicit acknowledgement of a page already persisted with its data by the caller.
/// Parsing or downloading a page alone never changes this cursor.
#[derive(Clone, PartialEq, Eq)]
pub struct Cursor {
    folder: String,
    key: String,
}

impl std::fmt::Debug for Cursor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cursor { .. }")
    }
}

impl Cursor {
    pub fn new(folder: &str, key: &str) -> Result<Self, Error> {
        check_id(folder)?;
        check_key(key)?;
        Ok(Self { folder: folder.into(), key: key.into() })
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn folder(&self) -> &str {
        &self.folder
    }

    pub fn request(&self) -> Result<Vec<u8>, Error> {
        sync_request(&self.folder, &self.key)
    }

    pub fn acknowledge(&mut self, page: &SyncPage) -> Result<(), Error> {
        if page.folder != self.folder || page.from != self.key {
            return Err(Error::StalePage);
        }
        check_key(&page.key)?;
        if page.key == "0" {
            return Err(Error::Malformed);
        }
        self.key.clone_from(&page.key);
        Ok(())
    }
}
