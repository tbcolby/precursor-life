//! Files leave and arrive through a small web page that this device shows to others
//! on its network while the door is open. Nothing here knows of sockets: whoever has
//! one brings a [`Line`].

use std::ops::Range;

use crate::files::{self, Kind};

/// Where the page is found.
pub const PORT: u16 = 7892;
/// A form around a file takes this much more than the file.
const AROUND: usize = 2000;
/// Somebody who sends more than this isn't listened to any more.
const FLOOD: usize = 2 << 20;

/// What the door tells the app.
#[derive(Debug, PartialEq, Eq)]
pub enum News {
    /// Somebody looked at the page.
    Seen,
    /// A pattern file came in. It was looked through already and is in order.
    Came(Vec<u8>),
}

/// Somebody at the other end.
pub trait Line {
    /// How much was read. `None` if there is nothing more, or it took too long.
    fn read(&mut self, into: &mut [u8]) -> Option<usize>;
    /// False if nobody listens any more.
    fn write(&mut self, bytes: &[u8]) -> bool;
}

/// What the door has to give.
pub struct Goods {
    pub name: String,
    pub files: Vec<(Kind, String)>,
}

/// Letters and digits that nobody mixes up, thirty-two of them.
const LETTERS: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz234567892";

/// The word in the address, from chance. Whoever doesn't know it gets nothing.
pub fn word(chance: [u8; 8]) -> String { chance.iter().map(|b| LETTERS[*b as usize % 31] as char).collect() }

pub fn address(ip: [u8; 4], word: &str) -> String { format!("http://{}.{}.{}.{}:{PORT}/{word}", ip[0], ip[1], ip[2], ip[3]) }

struct Request {
    post: bool,
    /// Only what comes before the body is wanted.
    head: bool,
    path: String,
    body: Vec<u8>,
}

/// Err: what to answer with. Nothing if nobody is there.
fn read(line: &mut dyn Line) -> Result<Request, &'static str> {
    let mut got = Vec::new();
    let mut buf = [0; 1024];
    let end = loop {
        let from = got.len().saturating_sub(3);
        let n = line.read(&mut buf).filter(|n| *n > 0).ok_or("")?;
        got.extend(&buf[..n]);
        if let Some(i) = seek(&got[from..], b"\r\n\r\n") {
            break from + i + 4;
        }
        if got.len() > 8000 {
            return Err("431 Too much");
        }
    };
    let head = String::from_utf8_lossy(&got[..end]).into_owned();
    let mut first = head.lines().next().unwrap_or("").split(' ');
    let (how, path) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let field = |name: &str| head.lines().skip(1).filter_map(|l| l.split_once(':')).find(|l| l.0.eq_ignore_ascii_case(name)).map(|l| l.1.trim());
    let mut body = got.split_off(end);
    if how == "POST" {
        let n: usize = field("content-length").and_then(|n| n.parse().ok()).ok_or("411 How long is it?")?;
        if n > FLOOD {
            return Err("413 Too long");
        }
        if field("expect").is_some() && body.is_empty() && !line.write(b"HTTP/1.1 100 Continue\r\n\r\n") {
            return Err("");
        }
        // Too much is read to its end and forgotten: only then does the other side
        // hear the answer.
        let (most, mut all) = (files::LONGEST + AROUND, body.len());
        body.reserve_exact(n.min(most + buf.len()) - body.len().min(n));
        while all < n {
            let m = line.read(&mut buf).filter(|n| *n > 0).ok_or("")?;
            all += m;
            if body.len() <= most {
                body.extend(&buf[..m]);
            }
        }
        body.truncate(n);
        body.shrink_to_fit();
    } else if how != "GET" && how != "HEAD" {
        return Err("405 Not here");
    }
    Ok(Request { post: how == "POST", head: how == "HEAD", path: path.into(), body })
}

fn seek(all: &[u8], what: &[u8]) -> Option<usize> { all.windows(what.len()).position(|w| w == what) }

/// Where the first thing in a form is that isn't empty: the file, or the text that was pasted.
fn content(body: &[u8]) -> Option<Range<usize>> {
    // The first line says what stands between the parts.
    let line = seek(body, b"\r\n")?;
    let between = [b"\r\n", &body[..line]].concat();
    let mut at = line + 2;
    loop {
        let from = at + seek(&body[at..], b"\r\n\r\n")? + 4;
        // An empty part ends where it begins. Without an end it was too long to be read
        // whole: what there is of it then.
        let to = seek(&body[from - 2..], &between).map_or(body.len(), |n| n + from - 2);
        if to > from && !body[from..to].trim_ascii().is_empty() {
            return Some(from..to);
        }
        at = to + between.len() + 2;
        if at > body.len() {
            return None;
        }
    }
}

fn answer(line: &mut dyn Line, r: Option<&Request>, status: &str, kind: &str, file: &str, body: &str) {
    let file = if file.is_empty() { String::new() } else { format!("Content-Disposition: attachment; filename=\"{file}\"\r\n") };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\n{file}Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if line.write(head.as_bytes()) && !r.is_some_and(|r| r.head) {
        line.write(body.as_bytes());
    }
}

fn safe(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

/// A name for a file, from the name of a pattern.
fn file_name(s: &str) -> String {
    let n: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let n = n.trim_matches('-');
    if n.is_empty() { "pattern".into() } else { n.into() }
}

const STYLE: &str = "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Life</title><style>body{font:18px/1.45 system-ui,sans-serif;max-width:32em;margin:2em auto;padding:0 1em;color:#111;background:#fff}a.b,button{display:block;box-sizing:border-box;width:100%;margin:.5em 0;padding:.8em 1em;border:0;border-radius:.6em;background:#111;color:#fff;font:inherit;text-align:left;text-decoration:none}textarea,input{width:100%;box-sizing:border-box;margin:.5em 0;font:14px monospace}textarea{height:7em}small{color:#555}</style>";

impl Goods {
    fn page(&self, word: &str) -> String {
        let mut p = format!("{STYLE}<h1>{}</h1><p>From Life on a Precursor, as it is there now.", safe(&self.name));
        for kind in Kind::ALL {
            let what = match kind {
                Kind::Rle => "The usual one. Every Life program reads it.",
                Kind::Cells => "Plain text: a dot is empty, an O is alive.",
                Kind::Macrocell => "For very large and very regular patterns.",
            };
            if self.files.iter().any(|f| f.0 == kind) {
                p += &format!("<a class=b href=\"/{word}/pattern.{e}\">Get it as .{e}</a><small>{what}</small>", e = kind.ending());
            } else {
                p += &format!("<p><small>It is too big to send as .{}.</small>", kind.ending());
            }
        }
        p += &format!(
            "<h2>Send a pattern to the Precursor</h2><form method=post action=\"/{word}\" enctype=\"multipart/form-data\"><label>A file: .rle, .cells or .mc, up to {} KB<input type=file name=f></label><label>or its text<textarea name=t></textarea></label><button>Send it</button></form><small>This page is gone when the Precursor closes it.</small>",
            files::LONGEST / 1024
        );
        p
    }

    /// One request, one answer, and what the app should know about it.
    pub fn serve(&self, word: &str, line: &mut dyn Line) -> Option<News> {
        const HTML: &str = "text/html";
        const TEXT: &str = "text/plain";
        let mut r = match read(line) {
            Ok(r) => r,
            Err("") => return None,
            Err(e) => {
                answer(line, None, e, TEXT, "", &e[4..]);
                return None;
            }
        };
        let path = r.path.trim_start_matches('/').split('?').next().unwrap_or("").to_string();
        let (first, what) = path.split_once('/').unwrap_or((&path, ""));
        if !first.eq_ignore_ascii_case(word) {
            answer(line, Some(&r), "404 Not found", TEXT, "", "There is nothing here. Is the address right?\n");
            return None;
        }
        if r.post {
            let mut file = std::mem::take(&mut r.body);
            let found = match content(&file) {
                None => Err("There was no pattern in that.".to_string()),
                Some(part) => {
                    // No second copy: there isn't that much memory.
                    file.truncate(part.end);
                    file.drain(..part.start);
                    files::read(&file).map(|f| f.name)
                }
            };
            return match found {
                Ok(name) => {
                    let name = if name.is_empty() { "It".into() } else { safe(&name) };
                    answer(line, Some(&r), "200 OK", HTML, "", &format!("{STYLE}<h1>It is there</h1><p>{name} went to the Precursor, and this page is closed now."));
                    Some(News::Came(file))
                }
                Err(e) => {
                    let page = format!("{STYLE}<h1>That didn't work</h1><p>{}<p><a href=\"/{word}\">Back</a>", safe(&e));
                    answer(line, Some(&r), "400 Not a pattern", HTML, "", &page);
                    None
                }
            };
        }
        if what.is_empty() {
            answer(line, Some(&r), "200 OK", HTML, "", &self.page(word));
            return Some(News::Seen);
        }
        match self.files.iter().find(|f| what.strip_prefix("pattern.") == Some(f.0.ending())) {
            Some((kind, text)) => answer(line, Some(&r), "200 OK", TEXT, &format!("{}.{}", file_name(&self.name), kind.ending()), text),
            None => answer(line, Some(&r), "404 Not found", TEXT, "", "There is nothing here.\n"),
        }
        None
    }
}
