//! The data socket's frames: how a client asks for content, cancels it, and gets it back
//! (`docs/protocol.md`, The data socket). [`Requests`] keeps a client's account of them.

use std::collections::HashMap;
use std::fmt;

use serde::Serialize;

use crate::frame::Frame;
use crate::hex;
use crate::read::Reader;
use crate::{DecodeError, Handle};

/// The data socket's kinds of frame.
pub mod kind {
    /// A client asks for content.
    pub const REQUEST: u16 = 1;
    /// A client no longer wants it.
    pub const CANCEL: u16 = 2;
    /// The core answers a request.
    pub const RESPONSE: u16 = 3;
}

/// The major of each of the data socket's kinds.
const MAJOR: u8 = 1;
/// The minor this crate writes, and reads in full.
const MINOR: u8 = 0;

/// A client asks for the content a handle names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Request {
    /// The client's id for it, which none of its requests in flight has.
    pub id: u32,
    /// Higher is sooner.
    pub priority: u32,
    /// The content's handle.
    pub handle: Handle,
}

/// A client no longer wants a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Cancel {
    /// The request's id.
    pub id: u32,
}

/// What a client sends the core, which reads both kinds from one socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientFrame {
    /// A request.
    Request(Request),
    /// A cancellation.
    Cancel(Cancel),
}

/// How the core answered a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// The body is the content.
    Ok,
    /// The core has no such content, or the session may not read it: the two look the same.
    NotFound,
    /// The request was cancelled before its content was sent.
    Cancelled,
    /// The core couldn't read the content.
    Failed,
}

/// The core's answer to a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Response<'a> {
    /// The request's id.
    pub id: u32,
    /// How the core answered.
    pub status: Status,
    /// The request's handle.
    pub handle: Handle,
    /// With [`Status::Ok`], the content; empty otherwise.
    #[serde(serialize_with = "hex::serialize")]
    pub content: &'a [u8],
}

impl Status {
    const fn code(self) -> u32 {
        match self {
            Status::Ok => 1,
            Status::NotFound => 2,
            Status::Cancelled => 3,
            Status::Failed => 4,
        }
    }

    fn from_code(code: u32) -> Result<Status, DecodeError> {
        match code {
            1 => Ok(Status::Ok),
            2 => Ok(Status::NotFound),
            3 => Ok(Status::Cancelled),
            4 => Ok(Status::Failed),
            _ => Err(DecodeError::UnknownValue {
                field: "status",
                value: code.into(),
            }),
        }
    }
}

/// The meta's first `length` bytes, the fields of a frame of `kind`, checked as
/// `docs/protocol.md` says, in its order: the kind, the major, then the meta's length and padding.
fn fields<'a>(frame: &Frame<'a>, kind: u16, length: usize) -> Result<Reader<'a>, DecodeError> {
    if frame.kind != kind {
        return Err(DecodeError::UnknownKind { kind: frame.kind });
    }
    if frame.major != MAJOR {
        return Err(DecodeError::UnknownVersion {
            kind,
            major: frame.major,
        });
    }
    // A newer minor appends fields after this one's and their padding, so its meta is longer.
    // No older minor exists yet: when one does, its frames are read by its own, shorter layout.
    let padded = length.next_multiple_of(8);
    let least = if frame.minor == MINOR {
        padded
    } else {
        padded + 8
    };
    if frame.meta.len() < least {
        return Err(DecodeError::Truncated {
            needed: least,
            available: frame.meta.len(),
        });
    }
    // A newer minor's fields are skipped; in this minor, the meta is exactly its fields.
    if frame.minor == MINOR {
        if frame.meta.len() > padded {
            return Err(DecodeError::TrailingBytes {
                extra: frame.meta.len() - padded,
            });
        }
        if let Some(&byte) = frame.meta[length..].iter().find(|&&byte| byte != 0) {
            return Err(DecodeError::UnknownValue {
                field: "padding",
                value: byte.into(),
            });
        }
    }
    Ok(Reader::new(&frame.meta[..length]))
}

/// Refuses a body where `frame`'s kind has none.
fn bodiless(frame: &Frame<'_>) -> Result<(), DecodeError> {
    match frame.body.len() {
        0 => Ok(()),
        extra => Err(DecodeError::TrailingBytes { extra }),
    }
}

/// A frame of `kind` in this crate's major and minor.
fn encode(kind: u16, meta: &[u8], body: &[u8]) -> Result<Vec<u8>, DecodeError> {
    Frame {
        kind,
        major: MAJOR,
        minor: MINOR,
        meta,
        body,
    }
    .encode()
}

impl Request {
    const LENGTH: usize = 40;

    /// Reads a request from all of `bytes`.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        Request::from_frame(&Frame::decode(bytes)?)
    }

    /// Reads a request from a frame already split.
    pub fn from_frame(frame: &Frame<'_>) -> Result<Self, DecodeError> {
        let mut fields = fields(frame, kind::REQUEST, Request::LENGTH)?;
        let request = Request {
            id: fields.u32()?,
            priority: fields.u32()?,
            handle: Handle::from_bytes(fields.array()?),
        };
        bodiless(frame)?;
        Ok(request)
    }

    /// The request's frame.
    pub fn encode(&self) -> Vec<u8> {
        let mut meta = Vec::with_capacity(Request::LENGTH);
        meta.extend_from_slice(&self.id.to_le_bytes());
        meta.extend_from_slice(&self.priority.to_le_bytes());
        meta.extend_from_slice(self.handle.as_bytes());
        encode(kind::REQUEST, &meta, &[]).expect("a request's frame is whole")
    }
}

impl Cancel {
    const LENGTH: usize = 4;

    /// Reads a cancellation from all of `bytes`.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        Cancel::from_frame(&Frame::decode(bytes)?)
    }

    /// Reads a cancellation from a frame already split.
    pub fn from_frame(frame: &Frame<'_>) -> Result<Self, DecodeError> {
        let mut fields = fields(frame, kind::CANCEL, Cancel::LENGTH)?;
        let cancel = Cancel { id: fields.u32()? };
        bodiless(frame)?;
        Ok(cancel)
    }

    /// The cancellation's frame.
    pub fn encode(&self) -> Vec<u8> {
        let mut meta = [0; 8];
        meta[..4].copy_from_slice(&self.id.to_le_bytes());
        encode(kind::CANCEL, &meta, &[]).expect("a cancellation's frame is whole")
    }
}

impl ClientFrame {
    /// Reads a request or a cancellation from all of `bytes`, by its kind.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let frame = Frame::decode(bytes)?;
        match frame.kind {
            kind::REQUEST => Request::from_frame(&frame).map(ClientFrame::Request),
            kind::CANCEL => Cancel::from_frame(&frame).map(ClientFrame::Cancel),
            kind => Err(DecodeError::UnknownKind { kind }),
        }
    }
}

impl<'a> Response<'a> {
    const LENGTH: usize = 40;

    /// Reads a response from all of `bytes`. Its content is a view of them.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        Response::from_frame(&Frame::decode(bytes)?)
    }

    /// Reads a response from a frame already split.
    pub fn from_frame(frame: &Frame<'a>) -> Result<Self, DecodeError> {
        let mut fields = fields(frame, kind::RESPONSE, Response::LENGTH)?;
        let id = fields.u32()?;
        let status = Status::from_code(fields.u32()?)?;
        let handle = Handle::from_bytes(fields.array()?);
        if status != Status::Ok {
            bodiless(frame)?;
        }
        Ok(Response {
            id,
            status,
            handle,
            content: frame.body,
        })
    }

    /// The response's frame. Refuses content with a status other than [`Status::Ok`], as
    /// [`Response::decode`] would its bytes, and as `out-of-range` content past 4 GiB − 1.
    pub fn encode(&self) -> Result<Vec<u8>, DecodeError> {
        if self.status != Status::Ok && !self.content.is_empty() {
            return Err(DecodeError::TrailingBytes {
                extra: self.content.len(),
            });
        }
        let mut meta = Vec::with_capacity(Response::LENGTH);
        meta.extend_from_slice(&self.id.to_le_bytes());
        meta.extend_from_slice(&self.status.code().to_le_bytes());
        meta.extend_from_slice(self.handle.as_bytes());
        encode(kind::RESPONSE, &meta, self.content)
    }
}

/// What a response means for its request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer<'a> {
    /// The content.
    Content(&'a [u8]),
    /// The core has no such content, or the session may not read it.
    NotFound,
    /// The request was cancelled: by the core, or by the client, even if its content crossed the
    /// cancellation. A cancelled request's content is never decoded.
    Cancelled,
    /// The core couldn't read the content.
    Failed,
}

/// A response that answers no request in flight: its id is none of theirs, or its handle isn't its
/// request's. A client refuses it, since a core that sends it is broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownRequest {
    /// The response's id.
    pub id: u32,
}

impl fmt::Display for UnknownRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown request: response {} answers none in flight",
            self.id
        )
    }
}

impl std::error::Error for UnknownRequest {}

/// A client's requests in flight on the data socket. It gives each request an id, and matches
/// each response to its request, which every request has one of.
#[derive(Debug)]
pub struct Requests {
    next: u32,
    in_flight: HashMap<u32, InFlight>,
}

#[derive(Debug)]
struct InFlight {
    handle: Handle,
    cancelled: bool,
}

impl Default for Requests {
    fn default() -> Self {
        Requests {
            next: 1,
            in_flight: HashMap::new(),
        }
    }
}

impl Requests {
    /// No requests yet. Their ids count from 1.
    pub fn new() -> Self {
        Requests::default()
    }

    /// A request for `handle`, with the next id that no request in flight has: send its frame.
    pub fn request(&mut self, handle: Handle, priority: u32) -> Request {
        // Ends: fewer than 2^32 requests are ever in flight.
        while self.in_flight.contains_key(&self.next) {
            self.next = self.next.wrapping_add(1);
        }
        let id = self.next;
        self.next = id.wrapping_add(1);
        self.in_flight.insert(
            id,
            InFlight {
                handle,
                cancelled: false,
            },
        );
        Request {
            id,
            priority,
            handle,
        }
    }

    /// The cancellation of request `id`, to send; `None` if it isn't in flight, or is cancelled
    /// already. The request stays in flight until its response.
    pub fn cancel(&mut self, id: u32) -> Option<Cancel> {
        let request = self.in_flight.get_mut(&id)?;
        if request.cancelled {
            return None;
        }
        request.cancelled = true;
        Some(Cancel { id })
    }

    /// What `response` means for its request, which is then no longer in flight. Refuses a
    /// response for no request in flight, or for another handle than its request's.
    pub fn answer<'a>(&mut self, response: &Response<'a>) -> Result<Answer<'a>, UnknownRequest> {
        let Some(request) = self
            .in_flight
            .get(&response.id)
            .filter(|request| request.handle == response.handle)
        else {
            return Err(UnknownRequest { id: response.id });
        };
        let cancelled = request.cancelled;
        self.in_flight.remove(&response.id);
        Ok(match response.status {
            Status::Ok if cancelled => Answer::Cancelled,
            Status::Ok => Answer::Content(response.content),
            Status::NotFound => Answer::NotFound,
            Status::Cancelled => Answer::Cancelled,
            Status::Failed => Answer::Failed,
        })
    }

    /// How many requests are in flight.
    pub fn in_flight(&self) -> usize {
        self.in_flight.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Handle = Handle::from_bytes([0xaa; 32]);
    const B: Handle = Handle::from_bytes([0xbb; 32]);

    fn response(id: u32, status: Status, handle: Handle, content: &[u8]) -> Response<'_> {
        Response {
            id,
            status,
            handle,
            content,
        }
    }

    #[test]
    fn each_kind_survives_encoding() {
        let request = Request {
            id: 7,
            priority: 300,
            handle: A,
        };
        assert_eq!(Request::decode(&request.encode()), Ok(request));
        let cancel = Cancel { id: 7 };
        assert_eq!(Cancel::decode(&cancel.encode()), Ok(cancel));
        let ok = response(7, Status::Ok, A, b"content");
        assert_eq!(Response::decode(&ok.encode().unwrap()), Ok(ok));
        let failed = response(7, Status::Failed, A, b"");
        assert_eq!(Response::decode(&failed.encode().unwrap()), Ok(failed));
    }

    #[test]
    fn the_core_reads_a_client_s_frames_by_kind() {
        let request = Request {
            id: 1,
            priority: 0,
            handle: B,
        };
        assert_eq!(
            ClientFrame::decode(&request.encode()),
            Ok(ClientFrame::Request(request))
        );
        let cancel = Cancel { id: 1 };
        assert_eq!(
            ClientFrame::decode(&cancel.encode()),
            Ok(ClientFrame::Cancel(cancel))
        );
        let ok = response(1, Status::Ok, B, b"").encode().unwrap();
        assert_eq!(
            ClientFrame::decode(&ok),
            Err(DecodeError::UnknownKind { kind: 3 })
        );
    }

    /// `bytes` with their minor set to `minor`, and `extra` appended to their meta.
    fn with_meta(bytes: &[u8], minor: u8, extra: &[u8]) -> Vec<u8> {
        let frame = Frame::decode(bytes).unwrap();
        let meta = [frame.meta, extra].concat();
        Frame {
            minor,
            meta: &meta,
            ..frame
        }
        .encode()
        .unwrap()
    }

    #[test]
    fn a_newer_minor_s_fields_are_skipped_and_this_minor_s_refused() {
        let request = Request {
            id: 7,
            priority: 300,
            handle: A,
        };
        let newer = with_meta(&request.encode(), 1, &[0x5a; 8]);
        assert_eq!(Request::decode(&newer), Ok(request));
        let longer = with_meta(&request.encode(), 0, &[0; 8]);
        assert_eq!(
            Request::decode(&longer),
            Err(DecodeError::TrailingBytes { extra: 8 })
        );
        // A newer minor's meta is longer: one that isn't is missing its fields.
        let same = with_meta(&request.encode(), 1, &[]);
        assert_eq!(
            Request::decode(&same),
            Err(DecodeError::Truncated {
                needed: 48,
                available: 40
            })
        );
        // Padding is zeros in this minor, and a newer minor's to skip.
        let mut padded = Cancel { id: 7 }.encode();
        padded[16 + 5] = 1;
        assert_eq!(
            Cancel::decode(&padded),
            Err(DecodeError::UnknownValue {
                field: "padding",
                value: 1
            })
        );
        assert_eq!(
            Cancel::decode(&with_meta(&padded, 1, &[0; 8])),
            Ok(Cancel { id: 7 })
        );
    }

    #[test]
    fn a_response_has_content_only_with_ok() {
        let refused = response(7, Status::NotFound, A, b"why").encode();
        assert_eq!(refused, Err(DecodeError::TrailingBytes { extra: 3 }));
        let empty = response(7, Status::Ok, A, b"");
        assert_eq!(Response::decode(&empty.encode().unwrap()), Ok(empty));
    }

    #[test]
    fn requests_get_ids_none_in_flight_has() {
        let mut requests = Requests::new();
        let first = requests.request(A, 1);
        assert_eq!(first.id, 1);
        requests.next = u32::MAX;
        assert_eq!(requests.request(A, 1).id, u32::MAX);
        assert_eq!(requests.request(A, 1).id, 0);
        // 1 is still in flight, so the counter passes over it.
        assert_eq!(requests.request(A, 1).id, 2);
        assert_eq!(requests.in_flight(), 4);
    }

    #[test]
    fn every_request_ends_with_one_response() {
        let mut requests = Requests::new();
        let a = requests.request(A, 2);
        let b = requests.request(B, 1);
        assert_eq!(requests.cancel(b.id), Some(Cancel { id: b.id }));
        assert_eq!(requests.cancel(b.id), None);
        let content = response(a.id, Status::Ok, A, b"mesh");
        assert_eq!(requests.answer(&content), Ok(Answer::Content(b"mesh")));
        // b's content crossed its cancellation: it is never decoded.
        let crossed = response(b.id, Status::Ok, B, b"late");
        assert_eq!(requests.answer(&crossed), Ok(Answer::Cancelled));
        assert_eq!(requests.in_flight(), 0);
        assert_eq!(requests.cancel(a.id), None);
    }

    #[test]
    fn a_response_for_no_request_in_flight_is_refused() {
        let mut requests = Requests::new();
        let a = requests.request(A, 1);
        let unknown = response(a.id + 1, Status::Ok, A, b"");
        assert_eq!(
            requests.answer(&unknown),
            Err(UnknownRequest { id: a.id + 1 })
        );
        let other = response(a.id, Status::Ok, B, b"");
        assert_eq!(requests.answer(&other), Err(UnknownRequest { id: a.id }));
        let answered = response(a.id, Status::NotFound, A, b"");
        assert_eq!(requests.answer(&answered), Ok(Answer::NotFound));
        assert_eq!(requests.answer(&answered), Err(UnknownRequest { id: a.id }));
    }
}
