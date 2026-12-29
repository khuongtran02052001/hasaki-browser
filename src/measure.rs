//! Shared protocol for a one-shot, local-only measurement with disposable profiles.
use std::{collections::HashSet, path::PathBuf};
pub const TABS: usize = 20;
pub const TARGET: usize = 3;
pub const SAMPLES: usize = 7;
pub const PAGE: &str = include_str!("../tests/benchmark.html");

#[derive(Debug)]
pub struct Session {
    pub dir: PathBuf,
    pub url: String,
    pub path: String,
}
impl Session {
    pub fn parse(port: &str, token: &str) -> Option<Self> {
        let port = port.parse::<u16>().ok().filter(|p| *p >= 1024)?;
        if token.len() != 32 || !token.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let path = format!("/measure-{token}");
        Some(Self {
            dir: std::env::temp_dir().join(format!("Gio-RAM-{token}")),
            url: format!("http://127.0.0.1:{port}{path}"),
            path,
        })
    }
    pub fn signal(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
    pub fn valid(&self) -> bool {
        std::fs::read_to_string(self.signal("session"))
            .ok()
            .as_ref()
            == Some(&self.url)
    }
    pub fn from_args() -> Option<Self> {
        let mut args = std::env::args().skip(1);
        if args.next()?.as_str() != "--gio-measure" {
            return None;
        }
        let s = Self::parse(&args.next()?, &args.next()?)?;
        (args.next().is_none() && s.valid()).then_some(s)
    }
}
pub fn median(mut values: Vec<usize>) -> Option<usize> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}
pub fn descendants(root: u32, rows: &[(u32, u32)]) -> HashSet<u32> {
    let mut result = HashSet::from([root]);
    loop {
        let prev = result.len();
        for &(pid, parent) in rows {
            if result.contains(&parent) {
                result.insert(pid);
            }
        }
        if prev == result.len() {
            return result;
        }
    }
}
pub fn response(first: &str, path: &str) -> (u16, &'static str) {
    if first == format!("GET {path} HTTP/1.1") {
        (200, PAGE)
    } else if first == format!("POST {path}/ready HTTP/1.1") {
        (204, "")
    } else {
        (404, "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runner_cannot_redirect_to_arbitrary_hosts_or_profiles() {
        let id = "123abcde".repeat(4);
        assert!(Session::parse("42", &id).is_none());
        assert!(Session::parse("12345", "../../User Data").is_none());
        assert!(Session::parse("12345/abc", &id).is_none());
        let s = Session::parse("55555", &id).unwrap();
        assert!(s.url.starts_with("http://127.0.0.1:55555/measure-"));
    }
    #[test]
    fn local_page_has_two_routes_only() {
        let p = "/abc";
        assert_eq!(response("GET /abc HTTP/1.1", p).0, 200);
        assert_eq!(response("POST /abc/ready HTTP/1.1", p).0, 204);
        for req in [
            "GET /abc/ready HTTP/1.1",
            "GET /other HTTP/1.1",
            "GET /abc/../foo HTTP/1.1",
        ] {
            assert_eq!(response(req, p).0, 404);
        }
    }
    #[test]
    fn round_isolated_and_median_resists_outlier() {
        assert_eq!(
            descendants(10, &[(8, 6), (6, 2), (2, 10), (7, 44), (44, 4), (15, 10)]),
            HashSet::from([10, 2, 6, 8, 15])
        );
        assert_eq!(median(vec![3, 50, 4, 1, 5, 7, 2]), Some(4));
    }
}

pub mod server {
    use std::{
        io::{self, BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        sync::{
            Arc,
            atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        },
        thread,
        time::Duration,
    };
    #[derive(Default)]
    pub struct Counters {
        pub documents: AtomicUsize,
        pub ready: AtomicUsize,
        open: AtomicUsize,
        pub stopped: AtomicBool,
    }
    impl Counters {
        pub fn count(&self) -> (usize, usize) {
            (self.documents.load(SeqCst), self.ready.load(SeqCst))
        }
    }
    fn handle(mut conn: TcpStream, path: &str, meter: &Counters) -> io::Result<()> {
        conn.set_read_timeout(Some(Duration::from_secs(3)))?;
        conn.set_write_timeout(Some(Duration::from_secs(3)))?;
        let mut lines = BufReader::new((&conn).take(16384)).lines();
        let Some(Ok(first)) = lines.next() else {
            return Ok(());
        };
        let mut complete = false;
        for row in lines {
            if row?.is_empty() {
                complete = true;
                break;
            }
        }
        if !complete {
            return Ok(());
        }
        let (code, body) = super::response(&first, path);
        let status = match code {
            200 => "200 OK",
            204 => "204 No Content",
            _ => "404 Not Found",
        };
        write!(
            conn,
            "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )?;
        if code == 200 {
            meter.documents.fetch_add(1, SeqCst);
        }
        if code == 204 {
            meter.ready.fetch_add(1, SeqCst);
        }
        Ok(())
    }
    pub fn start(listener: TcpListener, path: String) -> io::Result<Arc<Counters>> {
        listener.set_nonblocking(true)?;
        let counters = Arc::new(Counters::default());
        let shared = counters.clone();
        thread::spawn(move || {
            while !shared.stopped.load(SeqCst) {
                if let Ok((conn, peer)) = listener.accept() {
                    if !peer.ip().is_loopback() || shared.open.load(SeqCst) >= 48 {
                        continue;
                    }
                    shared.open.fetch_add(1, SeqCst);
                    let route = path.clone();
                    let counter = shared.clone();
                    thread::spawn(move || {
                        let _ = handle(conn, &route, &counter);
                        counter.open.fetch_sub(1, SeqCst);
                    });
                } else {
                    thread::sleep(Duration::from_millis(10))
                }
            }
        });
        Ok(counters)
    }
}
