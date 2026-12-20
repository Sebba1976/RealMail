// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 Sebastiaan Scholtens
//! The UTF-8, attribute-free ActiveSync WBXML profile (MS-ASWBXML).
//! Both decoding and encoding cap bytes, nodes and nesting before allocation or recursion.

use crate::Error;

/// Maximum encoded response or aggregate text bytes (16 MiB).
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
/// Maximum elements per document.
pub const MAX_NODES: usize = 100_000;
/// Maximum nesting, including the root.
pub const MAX_DEPTH: usize = 32;

/// A code page and its element token. Unknown elements remain data and are never executed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tag(pub u8, pub u8);

/// One bounded element. Debug output omits all text and binary content.
#[derive(Clone, PartialEq, Eq)]
pub struct Node {
    pub tag: Tag,
    pub children: Vec<Node>,
    pub data: Vec<u8>,
}

impl std::fmt::Debug for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Node").field("tag", &self.tag).field("children", &self.children.len()).field("bytes", &self.data.len()).finish()
    }
}

impl Node {
    /// A container or empty element.
    pub fn branch(tag: Tag, children: Vec<Node>) -> Self {
        Self { tag, children, data: Vec::new() }
    }

    /// A text element. Encoding rejects NUL and invalid UTF-8.
    pub fn text(tag: Tag, text: &str) -> Self {
        Self { tag, children: Vec::new(), data: text.as_bytes().to_vec() }
    }

    /// All direct children of this tag, without searching descendants.
    pub fn all(&self, tag: Tag) -> impl Iterator<Item = &Node> {
        self.children.iter().filter(move |node| node.tag == tag)
    }

    /// One optional direct child. Duplicate scalar fields are an error.
    pub fn optional(&self, tag: Tag) -> Result<Option<&Node>, Error> {
        let mut found = self.all(tag);
        let first = found.next();
        if found.next().is_some() {
            return Err(Error::Malformed);
        }
        Ok(first)
    }

    /// Exactly one direct child.
    pub fn one(&self, tag: Tag) -> Result<&Node, Error> {
        self.optional(tag)?.ok_or(Error::Malformed)
    }

    /// A leaf's UTF-8 value, never markup or instructions.
    pub fn value(&self) -> Result<&str, Error> {
        if !self.children.is_empty() || self.data.contains(&0) {
            return Err(Error::Malformed);
        }
        std::str::from_utf8(&self.data).map_err(|_| Error::Malformed)
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    page: u8,
    table: &'a [u8],
    nodes: usize,
    text: usize,
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> Result<u8, Error> {
        let byte = *self.bytes.get(self.at).ok_or(Error::Malformed)?;
        self.at = self.at.checked_add(1).ok_or(Error::Limit)?;
        Ok(byte)
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], Error> {
        let end = self.at.checked_add(len).ok_or(Error::Limit)?;
        let bytes = self.bytes.get(self.at..end).ok_or(Error::Malformed)?;
        self.at = end;
        Ok(bytes)
    }

    fn number(&mut self) -> Result<u32, Error> {
        let mut number = 0u32;
        for _ in 0..5 {
            let byte = self.byte()?;
            number = number.checked_mul(128).and_then(|n| n.checked_add(u32::from(byte & 0x7f))).ok_or(Error::Limit)?;
            if byte & 0x80 == 0 {
                return Ok(number);
            }
        }
        Err(Error::Limit)
    }

    fn inline(&mut self) -> Result<&'a [u8], Error> {
        let tail = self.bytes.get(self.at..).ok_or(Error::Malformed)?;
        let len = tail.iter().position(|byte| *byte == 0).ok_or(Error::Malformed)?;
        let text = self.take(len)?;
        self.byte()?;
        std::str::from_utf8(text).map_err(|_| Error::Malformed)?;
        Ok(text)
    }

    fn token(&mut self) -> Result<u8, Error> {
        loop {
            let token = self.byte()?;
            if token != 0 {
                return Ok(token);
            }
            self.page = self.byte()?;
            if self.page > 24 {
                return Err(Error::Unsupported);
            }
        }
    }

    fn append(&mut self, node: &mut Node, bytes: &[u8]) -> Result<(), Error> {
        self.text = self.text.checked_add(bytes.len()).ok_or(Error::Limit)?;
        if self.text > MAX_BYTES || !node.children.is_empty() {
            return Err(Error::Limit);
        }
        node.data.extend_from_slice(bytes);
        Ok(())
    }

    fn node(&mut self, token: u8, depth: usize) -> Result<Node, Error> {
        if depth >= MAX_DEPTH || self.nodes >= MAX_NODES {
            return Err(Error::Limit);
        }
        self.nodes = self.nodes.saturating_add(1);
        // Attributes, literal names, processing instructions and extensions are outside this profile.
        if token & 0x80 != 0 || token & 0x3f < 5 {
            return Err(Error::Unsupported);
        }
        let mut node = Node::branch(Tag(self.page, token & 0x3f), Vec::new());
        if token & 0x40 == 0 {
            return Ok(node);
        }
        loop {
            let token = self.token()?;
            match token {
                1 => return Ok(node),
                2 => {
                    let entity = char::from_u32(self.number()?).filter(|ch| *ch != '\0').ok_or(Error::Malformed)?;
                    let mut buffer = [0u8; 4];
                    self.append(&mut node, entity.encode_utf8(&mut buffer).as_bytes())?;
                }
                3 => {
                    let text = self.inline()?;
                    self.append(&mut node, text)?;
                }
                0x83 => {
                    let offset = usize::try_from(self.number()?).map_err(|_| Error::Limit)?;
                    let tail = self.table.get(offset..).ok_or(Error::Malformed)?;
                    let len = tail.iter().position(|byte| *byte == 0).ok_or(Error::Malformed)?;
                    let text = tail.get(..len).ok_or(Error::Malformed)?;
                    std::str::from_utf8(text).map_err(|_| Error::Malformed)?;
                    self.append(&mut node, text)?;
                }
                0xc3 => {
                    let len = usize::try_from(self.number()?).map_err(|_| Error::Limit)?;
                    let bytes = self.take(len)?;
                    self.append(&mut node, bytes)?;
                }
                _ => {
                    if !node.data.is_empty() {
                        return Err(Error::Malformed);
                    }
                    node.children.push(self.node(token, depth.saturating_add(1))?);
                }
            }
        }
    }
}

/// Read one complete document. Partial bodies and trailing documents are errors.
pub fn decode(bytes: &[u8]) -> Result<Node, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::Limit);
    }
    let mut reader = Reader { bytes, at: 0, page: 0, table: &[], nodes: 0, text: 0 };
    if reader.byte()? != 3 || reader.number()? != 1 || reader.number()? != 106 {
        return Err(Error::Unsupported);
    }
    let table_len = usize::try_from(reader.number()?).map_err(|_| Error::Limit)?;
    reader.table = reader.take(table_len)?;
    let token = reader.token()?;
    let root = reader.node(token, 0)?;
    if reader.at != bytes.len() {
        return Err(Error::Malformed);
    }
    Ok(root)
}

struct Writer {
    bytes: Vec<u8>,
    page: u8,
    nodes: usize,
}

impl Writer {
    fn append(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if self.bytes.len().checked_add(bytes.len()).ok_or(Error::Limit)? > MAX_BYTES {
            return Err(Error::Limit);
        }
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }

    fn node(&mut self, node: &Node, depth: usize) -> Result<(), Error> {
        if depth >= MAX_DEPTH || self.nodes >= MAX_NODES {
            return Err(Error::Limit);
        }
        self.nodes = self.nodes.saturating_add(1);
        let Tag(page, token) = node.tag;
        if page > 24 || !(5..=0x3f).contains(&token) {
            return Err(Error::Unsupported);
        }
        if !node.children.is_empty() && !node.data.is_empty() {
            return Err(Error::Malformed);
        }
        if page != self.page {
            self.append(&[0, page])?;
            self.page = page;
        }
        let content = !node.children.is_empty() || !node.data.is_empty();
        self.append(&[token | if content { 0x40 } else { 0 }])?;
        if !node.data.is_empty() {
            node.value()?;
            self.append(&[3])?;
            self.append(&node.data)?;
            self.append(&[0])?;
        }
        for child in &node.children {
            self.node(child, depth.saturating_add(1))?;
        }
        if content {
            self.append(&[1])?;
        }
        Ok(())
    }
}

/// Write a complete WBXML document, without attributes or a string table.
pub fn encode(root: &Node) -> Result<Vec<u8>, Error> {
    let mut writer = Writer { bytes: vec![3, 1, 106, 0], page: 0, nodes: 0 };
    writer.node(root, 0)?;
    Ok(writer.bytes)
}
