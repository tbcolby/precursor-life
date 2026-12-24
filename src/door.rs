//! The door to the network: a thread that answers one caller at a time, only while
//! the page that opened it is on the screen. What it says is in the core.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use life_core::away::{self, Goods, Line, News};

const MOMENT: Duration = Duration::from_millis(100);
/// Somebody who says nothing for this long is let go.
const PATIENCE: Duration = Duration::from_secs(4);
/// Somebody who takes nothing for this long, too.
const SLOW: Duration = Duration::from_secs(20);
/// Bytes that are handed to the network at once.
const PIECE: usize = 1024;
/// Measured in an emulator: 36 KB are used.
const STACK: usize = 48 * 1024;

pub struct Door {
    stop: Arc<AtomicBool>,
    news: Receiver<News>,
    thread: Option<JoinHandle<()>>,
}

/// The network, asked for when it is first needed and then kept as long as the app
/// runs. The standard library's sockets talk over the same connection, and dropping a
/// `NetManager` would cut it under them.
#[derive(Default)]
pub struct Network {
    #[cfg(target_os = "xous")]
    manager: Option<net::NetManager>,
}

impl Network {
    /// The address others find this device at, and the one to listen on.
    #[cfg(target_os = "xous")]
    fn place(&mut self) -> Result<(Ipv4Addr, Ipv4Addr), String> {
        let manager = self.manager.get_or_insert_with(net::NetManager::new);
        let ip = manager.get_ipv4_config().map(|c| Ipv4Addr::from(c.addr)).filter(|ip| !ip.is_unspecified());
        Ok((ip.ok_or("Not on a network. Join one from the main menu first.")?, Ipv4Addr::UNSPECIFIED))
    }

    /// On a computer only that computer.
    #[cfg(not(any(target_os = "xous", target_family = "wasm")))]
    fn place(&mut self) -> Result<(Ipv4Addr, Ipv4Addr), String> { Ok((Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST)) }

    /// There are no sockets and no threads in a web page.
    #[cfg(target_family = "wasm")]
    fn place(&mut self) -> Result<(Ipv4Addr, Ipv4Addr), String> { Err("A web page can't do this. A Precursor can.".into()) }
}

impl Door {
    /// Open it. Says at which address, or why not.
    pub fn open(network: &mut Network, goods: Goods, chance: Option<[u8; 8]>) -> Result<(Self, String), String> {
        let (ip, at) = network.place()?;
        let word = away::word(chance.ok_or("No random numbers just now. Try again.")?);
        let bind = || TcpListener::bind((at, away::PORT));
        // The one before may need a moment to let go.
        let listener = bind().or_else(|_| {
            std::thread::sleep(3 * MOMENT);
            bind()
        });
        let listener = listener.ok().filter(|l| l.set_nonblocking(true).is_ok()).ok_or("The network can't be used now. Try again.")?;
        let address = away::address(ip.octets(), &word);
        let stop = Arc::new(AtomicBool::new(false));
        let (tell, news) = sync_channel(4);
        let flag = stop.clone();
        let wait = move || {
            while !flag.load(SeqCst) {
                match answer(&listener) {
                    Ok(s) => {
                        // It never waits inside the network: there it couldn't be stopped.
                        s.set_nonblocking(true).ok();
                        s.set_write_timeout(Some(SLOW)).ok();
                        match goods.serve(&word, &mut Wire { stream: s, stop: &flag }) {
                            // Must arrive, whoever is slow.
                            Some(n @ News::Came(_)) => drop(tell.send(n)),
                            Some(n) => drop(tell.try_send(n)),
                            None => {}
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(MOMENT),
                    Err(e) => {
                        log::warn!("at the door: {:?}", e.kind());
                        std::thread::sleep(5 * MOMENT);
                    }
                }
            }
        };
        let thread = std::thread::Builder::new().stack_size(STACK).spawn(wait).map_err(|_| "No room for that now. Try again.")?;
        Ok((Self { stop, news, thread: Some(thread) }, address))
    }

    pub fn news(&self) -> Option<News> { self.news.try_recv().ok() }
}

impl Drop for Door {
    /// Its memory is needed again: wait a moment until the thread is gone.
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
        let since = Instant::now();
        while self.thread.as_ref().is_some_and(|t| !t.is_finished()) && since.elapsed() < 6 * MOMENT {
            std::thread::sleep(MOMENT / 5);
        }
        if let Some(t) = self.thread.take().filter(JoinHandle::is_finished) {
            t.join().ok();
        }
    }
}

// The standard library puts pages of 4 KB on the stack for every call to the network. Kept
// apart like this they are never there together, and the thread gets by with little.
#[inline(never)]
fn answer(listener: &TcpListener) -> std::io::Result<TcpStream> { listener.accept().map(|a| a.0) }

#[inline(never)]
fn hear(s: &mut TcpStream, into: &mut [u8]) -> std::io::Result<usize> { s.read(into) }

#[inline(never)]
fn tell(s: &mut TcpStream, bytes: &[u8]) -> std::io::Result<usize> { s.write(bytes) }

struct Wire<'a> {
    stream: TcpStream,
    stop: &'a AtomicBool,
}

impl Line for Wire<'_> {
    fn read(&mut self, into: &mut [u8]) -> Option<usize> {
        let since = Instant::now();
        while !self.stop.load(SeqCst) && since.elapsed() < PATIENCE {
            match hear(&mut self.stream, into) {
                Ok(n) => return Some(n),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => std::thread::sleep(MOMENT / 5),
                Err(_) => return None,
            }
        }
        None
    }

    fn write(&mut self, mut bytes: &[u8]) -> bool {
        let mut since = Instant::now();
        while !bytes.is_empty() {
            match tell(&mut self.stream, &bytes[..bytes.len().min(PIECE)]) {
                _ if self.stop.load(SeqCst) || since.elapsed() > SLOW => return false,
                Ok(n) if n > 0 => (bytes, since) = (&bytes[n..], Instant::now()),
                Err(e) if !matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => return false,
                _ => std::thread::sleep(MOMENT / 5),
            }
        }
        true
    }
}
