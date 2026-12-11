//! Live collaboration: two or more people editing one document over the
//! local network.
//!
//! One person **hosts**: Pixel Forge listens on a port and shows a short
//! session code. Others **join** with the host's address and the code.
//! The host's copy is the one that counts: a guest sends its changes to
//! the host, and the host applies everyone's changes in the order they
//! arrive and passes each one on to every guest (the one who made it
//! too). Because everyone applies the host's stream last, everyone ends
//! up with the host's picture, even when two people paint the same
//! pixel at the same moment.
//!
//! Each message is framed as
//!
//! ```text
//! u32 length (big-endian, counting the kind)   u8 kind   payload
//! ```
//!
//! | Kind | Payload |
//! | --- | --- |
//! | `HELLO` | JSON `{"code", "name", "version"}`: a guest asking to join |
//! | `WELCOME` | JSON `{"name"}`: the host saying yes (a snapshot follows) |
//! | `REJECT` | UTF-8: why not |
//! | `SNAPSHOT` | a whole `.pxf` |
//! | `PIXELS` | runs of changed pixels, see [`Runs`] |
//! | `CURSOR` | JSON `{"who", "name", "x", "y", "frame", "layer", "sel", "view"}`: where someone is (x, y null off the canvas; sel `[x, y, w, h]` or null; view `[centre x, centre y, zoom]`) |
//! | `PEOPLE` | JSON list of `{"who", "name"}`, host first |
//! | `CHAT` | JSON `{"who", "name", "text"}` |
//! | `DRAFT` | u32 who, then [`Runs`]: a stroke still being drawn (none: it's over) |

use crate::document::{Document, Rgba};

/// The port a host listens on unless told otherwise.
pub const PORT: u16 = 47120;

/// Biggest message accepted (a snapshot of a big animated document).
pub const MAX_MESSAGE: usize = 256 * 1024 * 1024;

/// Wrong codes a host takes before it stops letting anyone in.
pub const MAX_WRONG_CODES: u32 = 20;

pub const HELLO: u8 = 1;
pub const WELCOME: u8 = 2;
pub const REJECT: u8 = 3;
pub const SNAPSHOT: u8 = 4;
pub const PIXELS: u8 = 5;
pub const CURSOR: u8 = 6;
pub const PEOPLE: u8 = 7;
pub const DRAFT: u8 = 8;
pub const CHAT: u8 = 9;

/// A draft message: whose stroke, and its pixels so far.
pub fn draft_msg(who: usize, runs: &Runs) -> Msg {
    let mut body = (who as u32).to_be_bytes().to_vec();
    body.extend(runs.encode());
    Msg::new(DRAFT, body)
}

/// Read a draft message: whose, and the pixels.
pub fn read_draft(body: &[u8]) -> Option<(usize, Runs)> {
    let who = u32::from_be_bytes(body.get(..4)?.try_into().ok()?) as usize;
    Some((who, Runs::decode(&body[4..])?))
}

/// The protocol's version: a guest must match the host.
pub const VERSION: u32 = 1;

/// One message: its kind and payload.
#[derive(Clone, Debug, PartialEq)]
pub struct Msg {
    pub kind: u8,
    pub body: Vec<u8>,
}

impl Msg {
    pub fn new(kind: u8, body: Vec<u8>) -> Msg {
        Msg { kind, body }
    }

    pub fn json(kind: u8, value: &serde_json::Value) -> Msg {
        Msg::new(kind, value.to_string().into_bytes())
    }

    /// The bytes on the wire.
    pub fn frame(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.body.len() + 5);
        out.extend_from_slice(&(self.body.len() as u32 + 1).to_be_bytes());
        out.push(self.kind);
        out.extend_from_slice(&self.body);
        out
    }

    pub fn parse_json(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(&self.body).ok()
    }
}

/// Read one message.
pub fn read_msg(r: &mut impl std::io::Read) -> std::io::Result<Msg> {
    let mut len = [0; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len) as usize;
    if len == 0 || len > MAX_MESSAGE {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "message too big",
        ));
    }
    let mut kind = [0];
    r.read_exact(&mut kind)?;
    let mut body = vec![0; len - 1];
    r.read_exact(&mut body)?;
    Ok(Msg::new(kind[0], body))
}

/// Changed pixels: for each, the image (index into `Document::images`),
/// where in it the run starts, and the new colours. The canvas size and
/// image count travel too, so a document that's changed shape since
/// ignores them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Runs {
    pub width: u32,
    pub height: u32,
    pub images: u32,
    pub runs: Vec<(u32, u32, Vec<Rgba>)>,
}

impl Runs {
    /// What changed from `old` to `new`, when only pixels did (same
    /// layers, frames, tags and everything else). `None` when more than
    /// pixels changed: send a snapshot.
    pub fn diff(old: &Document, new: &Document) -> Option<Runs> {
        if !same_shape(old, new) {
            return None;
        }
        let mut runs = Vec::new();
        for (i, (a, b)) in old.images.iter().zip(&new.images).enumerate() {
            if std::sync::Arc::ptr_eq(a, b) || a == b {
                continue;
            }
            let mut k = 0;
            while k < b.len() {
                if a[k] == b[k] {
                    k += 1;
                    continue;
                }
                // a run, carrying on over short gaps (cheaper than a new run)
                let start = k;
                let mut end = k + 1;
                let mut j = end;
                while j < b.len() && j - end < 4 {
                    if a[j] != b[j] {
                        end = j + 1;
                    }
                    j += 1;
                }
                runs.push((i as u32, start as u32, b[start..end].to_vec()));
                k = end;
            }
        }
        Some(Runs {
            width: new.width,
            height: new.height,
            images: new.images.len() as u32,
            runs,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// Write the runs into `doc`. False (and nothing changed) when they
    /// don't fit it.
    pub fn apply(&self, doc: &mut Document) -> bool {
        if (self.width, self.height, self.images as usize)
            != (doc.width, doc.height, doc.images.len())
        {
            return false;
        }
        let len = doc.len();
        if self
            .runs
            .iter()
            .any(|(_, start, px)| *start as usize + px.len() > len)
        {
            return false;
        }
        for (i, start, px) in &self.runs {
            let img = std::sync::Arc::make_mut(&mut doc.images[*i as usize]);
            img[*start as usize..*start as usize + px.len()].copy_from_slice(px);
        }
        true
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for v in [self.width, self.height, self.images, self.runs.len() as u32] {
            out.extend_from_slice(&v.to_be_bytes());
        }
        for (i, start, px) in &self.runs {
            for v in [*i, *start, px.len() as u32] {
                out.extend_from_slice(&v.to_be_bytes());
            }
            out.extend(px.iter().flatten());
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Runs> {
        let mut rest = bytes;
        fn take<'a>(rest: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
            if rest.len() < n {
                return None;
            }
            let (head, tail) = rest.split_at(n);
            *rest = tail;
            Some(head)
        }
        fn word(rest: &mut &[u8]) -> Option<u32> {
            Some(u32::from_be_bytes(take(rest, 4)?.try_into().ok()?))
        }
        let (width, height, images, n) = (
            word(&mut rest)?,
            word(&mut rest)?,
            word(&mut rest)?,
            word(&mut rest)?,
        );
        let mut runs = Vec::new();
        for _ in 0..n {
            let (i, start, len) = (word(&mut rest)?, word(&mut rest)?, word(&mut rest)?);
            if i >= images {
                return None;
            }
            let px = take(&mut rest, (len as usize).checked_mul(4)?)?;
            runs.push((i, start, px.as_chunks::<4>().0.to_vec()));
        }
        rest.is_empty().then_some(Runs {
            width,
            height,
            images,
            runs,
        })
    }
}

/// Whether two documents differ in their pixels at most.
pub fn same_shape(a: &Document, b: &Document) -> bool {
    if a.images.len() != b.images.len() {
        return false;
    }
    let mut x = a.clone();
    x.images.clone_from(&b.images);
    x == *b
}

/// Whether two documents have the same canvas, frames, layers and image
/// count, so pixel patches from one fit the other.
pub fn same_frame(a: &Document, b: &Document) -> bool {
    (
        a.width,
        a.height,
        a.frames.len(),
        a.layers.len(),
        a.images.len(),
    ) == (
        b.width,
        b.height,
        b.frames.len(),
        b.layers.len(),
        b.images.len(),
    )
}

/// A session code: six letters and digits that are hard to mix up.
pub fn new_code() -> String {
    use std::hash::{BuildHasher, Hasher};
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    // RandomState is seeded from the system's random source
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(crate::tabs::fresh_id());
    let mut v = h.finish();
    (0..6)
        .map(|_| {
            let c = ALPHABET[(v % 32) as usize] as char;
            v /= 32;
            c
        })
        .collect()
}

/// Codes match, ignoring case, spaces and dashes.
pub fn code_matches(given: &str, code: &str) -> bool {
    let clean = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_uppercase())
            .collect()
    };
    clean(given) == clean(code)
}

/// Something that happened on the network, for the app to act on.
#[derive(Debug)]
pub enum Event {
    /// Someone's in (for a guest: the host, peer 0, said yes).
    Joined {
        peer: usize,
        name: String,
        /// For a guest: the id the host gave it.
        you: usize,
    },
    /// Someone's gone (for a guest: the host, so the session's over).
    Left {
        peer: usize,
    },
    Message {
        peer: usize,
        msg: Msg,
    },
    /// Joining failed, or the host had to stop letting people in.
    Failed(String),
}

#[cfg(not(target_arch = "wasm32"))]
pub use net::Net;

#[cfg(not(target_arch = "wasm32"))]
mod net {
    use super::*;
    use std::collections::HashMap;
    use std::io::Write;
    use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    type Peers = Arc<Mutex<HashMap<usize, (Sender<Arc<Vec<u8>>>, TcpStream)>>>;

    /// A session's connections: as host, to every guest; as guest, to
    /// the host (peer 0). Dropping it hangs up.
    pub struct Net {
        events: Receiver<Event>,
        peers: Peers,
        stop: Arc<AtomicBool>,
        /// The port a host listens on.
        pub port: u16,
    }

    impl Drop for Net {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            for (_, (_, s)) in self.peers.lock().unwrap().drain() {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }

    impl Net {
        /// Listen on `port` (0: any free port) on every network the
        /// machine is on, letting in guests who give `code`.
        pub fn host(port: u16, code: String, name: String) -> Result<Net, String> {
            let listener = TcpListener::bind(("0.0.0.0", port)).map_err(|e| e.to_string())?;
            listener.set_nonblocking(true).map_err(|e| e.to_string())?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            let (tx, events) = mpsc::channel();
            let peers: Peers = Arc::default();
            let stop = Arc::new(AtomicBool::new(false));
            let (p, s) = (peers.clone(), stop.clone());
            std::thread::Builder::new()
                .name("collab-host".into())
                .spawn(move || accept(listener, code, name, tx, p, s))
                .map_err(|e| e.to_string())?;
            Ok(Net {
                events,
                peers,
                stop,
                port,
            })
        }

        /// Join the host at `addr` (`host:port`, the port defaulting to
        /// [`PORT`]). Returns at once: a [`Event::Joined`] or
        /// [`Event::Failed`] follows.
        pub fn join(addr: String, code: String, name: String) -> Net {
            let (tx, events) = mpsc::channel();
            let peers: Peers = Arc::default();
            let stop = Arc::new(AtomicBool::new(false));
            let (p, s) = (peers.clone(), stop.clone());
            let _ = std::thread::Builder::new()
                .name("collab-join".into())
                .spawn(move || {
                    if let Err(e) = connect(&addr, &code, &name, &tx, &p, &s) {
                        let _ = tx.send(Event::Failed(e));
                    }
                });
            Net {
                events,
                peers,
                stop,
                port: 0,
            }
        }

        /// Everything that's happened since the last look.
        pub fn poll(&self) -> Vec<Event> {
            self.events.try_iter().collect()
        }

        /// Send to one peer.
        pub fn send(&self, peer: usize, msg: &Msg) {
            if let Some((tx, _)) = self.peers.lock().unwrap().get(&peer) {
                let _ = tx.send(Arc::new(msg.frame()));
            }
        }

        /// Send to every peer but `except`.
        pub fn broadcast(&self, msg: &Msg, except: Option<usize>) {
            let bytes = Arc::new(msg.frame());
            for (id, (tx, _)) in self.peers.lock().unwrap().iter() {
                if Some(*id) != except {
                    let _ = tx.send(bytes.clone());
                }
            }
        }

        /// Hang up on one peer.
        pub fn kick(&self, peer: usize) {
            if let Some((_, s)) = self.peers.lock().unwrap().remove(&peer) {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }

    fn accept(
        listener: TcpListener,
        code: String,
        name: String,
        tx: Sender<Event>,
        peers: Peers,
        stop: Arc<AtomicBool>,
    ) {
        let next = Arc::new(AtomicUsize::new(1));
        let wrong = Arc::new(AtomicU32::new(0));
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    if wrong.load(Ordering::Relaxed) >= MAX_WRONG_CODES {
                        let _ = reject(&stream, "the host isn't letting anyone else in");
                        continue;
                    }
                    let (tx, peers, stop) = (tx.clone(), peers.clone(), stop.clone());
                    let (code, name, next, wrong) =
                        (code.clone(), name.clone(), next.clone(), wrong.clone());
                    let _ = std::thread::Builder::new()
                        .name("collab-guest".into())
                        .spawn(move || {
                            greet(stream, &code, &name, &tx, &peers, &stop, &next, &wrong)
                        });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    }

    fn reject(mut stream: &TcpStream, why: &str) -> std::io::Result<()> {
        stream.write_all(&Msg::new(REJECT, why.as_bytes().to_vec()).frame())
    }

    /// A new connection to the host: check its hello, then serve it.
    #[allow(clippy::too_many_arguments)]
    fn greet(
        mut stream: TcpStream,
        code: &str,
        name: &str,
        tx: &Sender<Event>,
        peers: &Peers,
        stop: &Arc<AtomicBool>,
        next: &AtomicUsize,
        wrong: &AtomicU32,
    ) {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let Ok(hello) = read_msg(&mut stream) else {
            return;
        };
        let info = (hello.kind == HELLO)
            .then(|| hello.parse_json())
            .flatten()
            .unwrap_or_default();
        if info["version"].as_u64() != Some(VERSION as u64) {
            let _ = reject(&stream, "the host has a different version of Pixel Forge");
            return;
        }
        if !code_matches(info["code"].as_str().unwrap_or(""), code) {
            // slow down guessing, and stop it after a while
            std::thread::sleep(Duration::from_secs(1));
            if wrong.fetch_add(1, Ordering::Relaxed) + 1 == MAX_WRONG_CODES {
                let _ = tx.send(Event::Failed(
                    "too many wrong session codes: no one else can join".into(),
                ));
            }
            let _ = reject(&stream, "that's not the session code");
            return;
        }
        let guest: String = info["name"]
            .as_str()
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(32)
            .collect();
        let guest = if guest.trim().is_empty() {
            "Guest".to_string()
        } else {
            guest
        };
        let id = next.fetch_add(1, Ordering::Relaxed);
        let welcome = Msg::json(WELCOME, &serde_json::json!({ "name": name, "who": id }));
        if stream.write_all(&welcome.frame()).is_err() {
            return;
        }
        let _ = stream.set_read_timeout(None);
        serve(stream, id, guest, 0, tx, peers, stop);
    }

    fn connect(
        addr: &str,
        code: &str,
        name: &str,
        tx: &Sender<Event>,
        peers: &Peers,
        stop: &Arc<AtomicBool>,
    ) -> Result<(), String> {
        let addr = addr.trim();
        let full = if addr
            .rsplit_once(':')
            .is_some_and(|(_, p)| p.parse::<u16>().is_ok())
        {
            addr.to_string()
        } else {
            format!("{addr}:{PORT}")
        };
        let to = full
            .to_socket_addrs()
            .map_err(|e| format!("{full}: {e}"))?
            .next()
            .ok_or_else(|| format!("{full}: no such address"))?;
        let mut stream = TcpStream::connect_timeout(&to, Duration::from_secs(5))
            .map_err(|e| format!("{full}: {e}"))?;
        let hello = Msg::json(
            HELLO,
            &serde_json::json!({ "code": code, "name": name, "version": VERSION }),
        );
        stream
            .write_all(&hello.frame())
            .map_err(|e| e.to_string())?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let reply = read_msg(&mut stream).map_err(|_| "the host didn't answer".to_string())?;
        match reply.kind {
            WELCOME => {
                let info = reply.parse_json().unwrap_or_default();
                let host = info["name"].as_str().unwrap_or("Host").to_string();
                let you = info["who"].as_u64().unwrap_or(0) as usize;
                let _ = stream.set_read_timeout(None);
                serve(stream, 0, host, you, tx, peers, stop);
                Ok(())
            }
            REJECT => Err(String::from_utf8_lossy(&reply.body).into_owned()),
            _ => Err("that isn't a Pixel Forge session".into()),
        }
    }

    /// Pass messages from `stream` to the app, and from the app to
    /// `stream` (on a writer thread), until either side hangs up.
    fn serve(
        stream: TcpStream,
        id: usize,
        name: String,
        you: usize,
        tx: &Sender<Event>,
        peers: &Peers,
        stop: &Arc<AtomicBool>,
    ) {
        let _ = stream.set_nodelay(true);
        let (Ok(mut write), Ok(keep)) = (stream.try_clone(), stream.try_clone()) else {
            return;
        };
        let (out, rx) = mpsc::channel::<Arc<Vec<u8>>>();
        peers.lock().unwrap().insert(id, (out, keep));
        if stop.load(Ordering::Relaxed) {
            peers.lock().unwrap().remove(&id);
            return;
        }
        let _ = std::thread::Builder::new()
            .name("collab-send".into())
            .spawn(move || {
                for bytes in rx {
                    if write.write_all(&bytes).is_err() {
                        let _ = write.shutdown(Shutdown::Both);
                        break;
                    }
                }
            });
        let _ = tx.send(Event::Joined {
            peer: id,
            name,
            you,
        });
        let mut read = std::io::BufReader::new(stream);
        while let Ok(msg) = read_msg(&mut read) {
            if tx.send(Event::Message { peer: id, msg }).is_err() {
                break;
            }
        }
        if let Some((_, s)) = peers.lock().unwrap().remove(&id) {
            let _ = s.shutdown(Shutdown::Both);
        }
        let _ = tx.send(Event::Left { peer: id });
    }
}

/// The browser can't open network connections of its own.
#[cfg(target_arch = "wasm32")]
pub struct Net {
    pub port: u16,
}

#[cfg(target_arch = "wasm32")]
impl Net {
    pub fn host(_port: u16, _code: String, _name: String) -> Result<Net, String> {
        Err("the browser version can't host a session".into())
    }
    pub fn join(_addr: String, _code: String, _name: String) -> Net {
        Net { port: 0 }
    }
    pub fn poll(&self) -> Vec<Event> {
        vec![Event::Failed(
            "the browser version can't join a session".into(),
        )]
    }
    pub fn send(&self, _peer: usize, _msg: &Msg) {}
    pub fn broadcast(&self, _msg: &Msg, _except: Option<usize>) {}
    pub fn kick(&self, _peer: usize) {}
}

/// This machine's address on the local network, for guests to type in
/// (none if it isn't on one). Nothing is sent: choosing a route is
/// enough to learn which address it would use.
#[cfg(not(target_arch = "wasm32"))]
pub fn local_address() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    // TEST-NET-1, which never answers; connecting a UDP socket sends nothing
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then_some(ip)
}

#[cfg(target_arch = "wasm32")]
pub fn local_address() -> Option<std::net::IpAddr> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_frame_and_read_back() {
        let m = Msg::new(PIXELS, vec![1, 2, 3]);
        let bytes = m.frame();
        assert_eq!(&bytes[..5], &[0, 0, 0, 4, PIXELS]);
        assert_eq!(read_msg(&mut &bytes[..]).unwrap(), m);
        // a silly length is refused before anything's allocated
        let huge = [0xff, 0xff, 0xff, 0xff, 1];
        assert!(read_msg(&mut &huge[..]).is_err());
    }

    #[test]
    fn runs_carry_only_what_changed() {
        let a = Document::new(8, 4);
        let mut b = a.clone();
        b.buffer_mut(0, 0)[3] = [1, 2, 3, 255];
        b.buffer_mut(0, 0)[5] = [1, 2, 3, 255]; // a short gap joins the run
        b.buffer_mut(0, 0)[30] = [9, 9, 9, 255];
        let r = Runs::diff(&a, &b).unwrap();
        assert_eq!(r.runs.len(), 2);
        assert_eq!((r.runs[0].1, r.runs[0].2.len()), (3, 3));
        let back = Runs::decode(&r.encode()).unwrap();
        assert_eq!(back, r);
        let mut c = a.clone();
        assert!(back.apply(&mut c));
        assert_eq!(c, b);
        // nothing changed: no runs
        assert!(Runs::diff(&b, &b).unwrap().is_empty());
    }

    #[test]
    fn more_than_pixels_needs_a_snapshot() {
        let a = Document::new(8, 4);
        let mut b = a.clone();
        b.add_layer(1, "Ink");
        assert!(Runs::diff(&a, &b).is_none());
        let mut c = a.clone();
        c.tags.push(crate::document::Tag {
            name: "Run".into(),
            from: 0,
            to: 0,
            direction: Default::default(),
            colour: [0; 4],
            repeat: 0,
        });
        assert!(Runs::diff(&a, &c).is_none());
    }

    #[test]
    fn runs_that_dont_fit_are_ignored() {
        let a = Document::new(8, 4);
        let mut b = a.clone();
        b.buffer_mut(0, 0)[31] = [1; 4];
        let r = Runs::diff(&a, &b).unwrap();
        let mut other = Document::new(4, 4);
        assert!(!r.apply(&mut other));
        assert_eq!(other, Document::new(4, 4));
        // made-up runs past the end
        let bad = Runs {
            runs: vec![(0, 30, vec![[0; 4]; 5])],
            ..r.clone()
        };
        let mut d = a.clone();
        assert!(!bad.apply(&mut d));
        // and garbage doesn't decode
        assert!(Runs::decode(&r.encode()[..10]).is_none());
        let mut lying = r.encode();
        lying[8..12].copy_from_slice(&0u32.to_be_bytes()); // no images, but a run in image 0
        assert!(Runs::decode(&lying).is_none());
    }

    #[test]
    fn drafts_say_whose_they_are() {
        let mut d = Document::new(4, 4);
        let a = d.clone();
        d.buffer_mut(0, 0)[5] = [7; 4];
        let r = Runs::diff(&a, &d).unwrap();
        let m = draft_msg(3, &r);
        assert_eq!(read_draft(&m.body), Some((3, r)));
        assert_eq!(
            read_draft(&draft_msg(0, &Runs::default()).body)
                .unwrap()
                .1
                .runs
                .len(),
            0
        );
        assert!(read_draft(&[1, 2]).is_none());
    }

    #[test]
    fn codes_are_easy_to_type() {
        let c = new_code();
        assert_eq!(c.len(), 6);
        assert!(c
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
        assert!(!c.contains(['O', '0', 'I', '1']));
        assert!(code_matches(
            &format!(" {}-{} ", c[..3].to_lowercase(), &c[3..]),
            &c
        ));
        assert!(!code_matches("", &c));
        assert_ne!(new_code(), new_code());
    }
}
