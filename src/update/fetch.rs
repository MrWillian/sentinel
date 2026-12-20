//! GET over https with a deadline, no automatic redirects and a classified error
//! (UPD-23, UPD-24, UPD-27).

use std::fmt;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Longest chain of redirects followed, each hop checked by hand.
const MAX_HOPS: usize = 5;

/// What the scheme of a URL, and of each redirect, may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    HttpsOnly,
    /// Plain http too; only for the tests and `SENTINEL_INSECURE_TEST=1`.
    AllowHttp,
}

/// How long to wait to connect and for each read; a silent server fails after `read`.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub connect: Duration,
    pub read: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Timeouts {
            connect: Duration::from_secs(10),
            read: Duration::from_secs(30),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum FetchError {
    /// No connection, a broken one, or no data within the deadline.
    Network(String),
    /// Any other status than 200 and 404.
    Status(String, u16),
    NotFound(String),
    /// The URL or a redirect asks for plain http.
    InsecureScheme,
    /// The interrupt flag went up between two blocks.
    Interrupted,
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FetchError::Network(url) => write!(f, "sem rede: não foi possível baixar {url}"),
            FetchError::Status(url, code) => {
                write!(f, "o servidor respondeu {code} para {url}")
            }
            FetchError::NotFound(url) => write!(f, "não encontrado: {url}"),
            FetchError::InsecureScheme => write!(f, "só https"),
            FetchError::Interrupted => write!(f, "interrompido"),
        }
    }
}

fn allowed(url: &str, policy: Scheme) -> bool {
    url.starts_with("https://") || (policy == Scheme::AllowHttp && url.starts_with("http://"))
}

/// The absolute target of a `Location`, which may be a path on the same origin.
fn resolve(current: &str, location: &str) -> String {
    if location.contains("://") {
        return location.to_string();
    }
    let after_scheme = current.find("://").map_or(0, |i| i + 3);
    let origin_end = current[after_scheme..]
        .find('/')
        .map_or(current.len(), |i| after_scheme + i);
    let origin = &current[..origin_end];
    if location.starts_with('/') {
        format!("{origin}{location}")
    } else {
        format!("{origin}/{location}")
    }
}

/// Downloads `url` into `sink`, following up to five redirects that stay within `policy`.
pub fn get(
    url: &str,
    policy: Scheme,
    timeouts: Timeouts,
    interrupted: &AtomicBool,
    sink: impl Write,
) -> Result<(), FetchError> {
    follow(url, policy, policy, timeouts, interrupted, sink)
}

/// `get` with a separate policy for the first URL, so a test can start on a local http server
/// and still hold every redirect to https.
fn follow(
    url: &str,
    first: Scheme,
    policy: Scheme,
    timeouts: Timeouts,
    interrupted: &AtomicBool,
    mut sink: impl Write,
) -> Result<(), FetchError> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(timeouts.connect)
        .timeout_read(timeouts.read)
        .build();
    let mut current = url.to_string();
    for hop in 0..=MAX_HOPS {
        if interrupted.load(Ordering::SeqCst) {
            return Err(FetchError::Interrupted);
        }
        if !allowed(&current, if hop == 0 { first } else { policy }) {
            return Err(FetchError::InsecureScheme);
        }
        let response = match agent.get(&current).set("User-Agent", "sentinel").call() {
            Ok(response) => response,
            Err(ureq::Error::Status(404, _)) => return Err(FetchError::NotFound(current)),
            Err(ureq::Error::Status(code, _)) => return Err(FetchError::Status(current, code)),
            Err(ureq::Error::Transport(_)) => return Err(FetchError::Network(current)),
        };
        match response.status() {
            200 => {
                let mut body = response.into_reader();
                let mut block = [0u8; 16 * 1024];
                loop {
                    if interrupted.load(Ordering::SeqCst) {
                        return Err(FetchError::Interrupted);
                    }
                    let read = body
                        .read(&mut block)
                        .map_err(|_| FetchError::Network(current.clone()))?;
                    if read == 0 {
                        return Ok(());
                    }
                    sink.write_all(&block[..read])
                        .map_err(|_| FetchError::Network(current.clone()))?;
                }
            }
            301 | 302 | 303 | 307 | 308 => match response.header("Location") {
                Some(location) => current = resolve(&current, location),
                None => return Err(FetchError::Status(current, response.status())),
            },
            code => return Err(FetchError::Status(current, code)),
        }
    }
    Err(FetchError::Network(current))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    /// Serves one canned reply per connection, taken from `replies` in turn; `None` stays
    /// silent until the test ends. Returns the base URL.
    fn serve(replies: Vec<Option<Vec<u8>>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for reply in replies {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut request = [0u8; 4096];
                let _ = stream.read(&mut request);
                match reply {
                    Some(bytes) => {
                        let _ = stream.write_all(&bytes);
                    }
                    None => held.push(stream),
                }
            }
            std::thread::sleep(Duration::from_secs(3));
        });
        base
    }

    fn http(status: &str, extra: &str, body: &str) -> Option<Vec<u8>> {
        Some(
            format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
                body.len()
            )
            .into_bytes(),
        )
    }

    fn fast() -> Timeouts {
        Timeouts {
            connect: Duration::from_millis(300),
            read: Duration::from_millis(300),
        }
    }

    fn fetch(url: &str, policy: Scheme) -> Result<String, FetchError> {
        let mut out = Vec::new();
        get(url, policy, fast(), &AtomicBool::new(false), &mut out)
            .map(|()| String::from_utf8(out).unwrap())
    }

    #[test]
    fn fetch_classifies_ok_not_found_and_network() {
        let base = serve(vec![
            http("200 OK", "", "corpo"),
            http("404 Not Found", "", ""),
        ]);
        assert_eq!(
            fetch(&format!("{base}/a"), Scheme::AllowHttp).unwrap(),
            "corpo"
        );
        assert_eq!(
            fetch(&format!("{base}/b"), Scheme::AllowHttp),
            Err(FetchError::NotFound(format!("{base}/b")))
        );
        // Nothing listens on the port the listener just gave up.
        let closed = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}/x", l.local_addr().unwrap())
        };
        assert_eq!(
            fetch(&closed, Scheme::AllowHttp),
            Err(FetchError::Network(closed.clone()))
        );
    }

    #[test]
    fn update_other_http_status_is_reported() {
        for code in [
            "403 Forbidden",
            "429 Too Many Requests",
            "503 Service Unavailable",
        ] {
            let base = serve(vec![http(code, "", "")]);
            let url = format!("{base}/x");
            let number: u16 = code[..3].parse().unwrap();
            assert_eq!(
                fetch(&url, Scheme::AllowHttp),
                Err(FetchError::Status(url.clone(), number))
            );
        }
    }

    #[test]
    fn fetch_refuses_redirect_to_http() {
        let base = serve(vec![http(
            "302 Found",
            "Location: http://127.0.0.1:1/x\r\n",
            "",
        )]);
        let mut out = Vec::new();
        let result = follow(
            &format!("{base}/x"),
            Scheme::AllowHttp,
            Scheme::HttpsOnly,
            fast(),
            &AtomicBool::new(false),
            &mut out,
        );
        assert_eq!(result, Err(FetchError::InsecureScheme));
        // A plain-http URL is refused before any connection under HttpsOnly.
        assert_eq!(
            fetch("http://127.0.0.1:1/x", Scheme::HttpsOnly),
            Err(FetchError::InsecureScheme)
        );
        assert_eq!(resolve("https://a.test/p/q", "/r"), "https://a.test/r");
        assert_eq!(
            resolve("https://a.test/p", "http://evil.test/x"),
            "http://evil.test/x"
        );
    }

    #[test]
    fn update_stalled_server_times_out_as_sem_rede() {
        let base = serve(vec![None]);
        let url = format!("{base}/x");
        let started = std::time::Instant::now();
        assert_eq!(
            fetch(&url, Scheme::AllowHttp),
            Err(FetchError::Network(url.clone()))
        );
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn fetch_stops_when_interrupted_mid_body() {
        let base = serve(vec![http("200 OK", "", &"x".repeat(100_000))]);
        let flag = Arc::new(AtomicBool::new(false));
        struct Raise(Arc<AtomicBool>, Arc<AtomicUsize>);
        impl Write for Raise {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.1.fetch_add(buf.len(), Ordering::SeqCst);
                self.0.store(true, Ordering::SeqCst);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let written = Arc::new(AtomicUsize::new(0));
        let result = get(
            &format!("{base}/x"),
            Scheme::AllowHttp,
            fast(),
            &flag,
            Raise(flag.clone(), written.clone()),
        );
        assert_eq!(result, Err(FetchError::Interrupted));
        assert!(written.load(Ordering::SeqCst) < 100_000);
    }
}
