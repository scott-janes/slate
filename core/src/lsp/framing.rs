//! The protocol's messages on a stream: a `Content-Length` header (any
//! case, other headers beside it), an empty line, then that many bytes of
//! JSON. What a server sends is bounded before it is read, and anything else
//! is an error: there is no way back into step after it.

use std::io::{self, BufRead, Read, Write};

use serde_json::Value;

/// The biggest message read, in bytes.
const MAX_MESSAGE: u64 = 16 * 1024 * 1024;
/// The most bytes of headers read.
const MAX_HEADERS: u64 = 8 * 1024;

fn garbage(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

/// The next message; `None` at the end of the stream.
pub fn read(from: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut length = None;
    let mut headers = from.by_ref().take(MAX_HEADERS);
    let mut first = true;
    loop {
        let mut line = Vec::new();
        if headers.read_until(b'\n', &mut line)? == 0 && first {
            return Ok(None);
        }
        first = false;
        if line.pop() != Some(b'\n') {
            return Err(garbage("it sent something that isn't a message"));
        }
        let line = String::from_utf8_lossy(&line);
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| garbage("it sent something that isn't a message"))?;
        if name.trim().eq_ignore_ascii_case("content-length") {
            length = value.trim().parse::<u64>().ok();
        }
    }
    let length = length.ok_or_else(|| garbage("it sent a message without its length"))?;
    if length > MAX_MESSAGE {
        return Err(garbage("it sent a message that is too long"));
    }
    // Grows as the bytes come: the length is only what the server says.
    let mut body = Vec::new();
    if from.by_ref().take(length).read_to_end(&mut body)? as u64 != length {
        return Err(garbage("it ended in the middle of a message"));
    }
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|_| garbage("it sent a message that isn't JSON"))
}

pub fn write(to: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = message.to_string();
    write!(to, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    to.flush()
}
