// One transfer by HTTP/1.1, over TLS 1.3 or without. Connections are used again for the next transfer from the same place
use rustls::pki_types::{pem::PemObject, CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// The numbers are those of curl, as cargo decides by them what is worth another attempt
#[derive(Debug, Clone)]
pub struct Failure(pub i32, pub String);
type Result<T> = std::result::Result<T, Failure>;
pub const UNSUPPORTED_PROTOCOL: i32 = 1;
pub const MALFORMED_URL: i32 = 3;
pub const NO_PROXY: i32 = 5;
pub const NO_HOST: i32 = 6;
pub const NO_CONNECTION: i32 = 7;
pub const HTTP_ERROR: i32 = 22;
pub const WRITE_ERROR: i32 = 23;
pub const TIMEOUT: i32 = 28;
pub const TLS_ERROR: i32 = 35;
pub const ABORTED: i32 = 42;
pub const BAD_ARGUMENT: i32 = 43;
pub const TOO_MANY_REDIRECTS: i32 = 47;
pub const SEND_ERROR: i32 = 55;
pub const RECEIVE_ERROR: i32 = 56;
pub const WRONG_CERTIFICATE: i32 = 60;
pub const NO_ROOTS: i32 = 77;

fn fail<T>(code: i32, text: impl ToString) -> Result<T> {
    Err(Failure(code, text.to_string()))
}

#[derive(Clone)]
pub struct Request {
    pub url: String,
    pub method: String,
    pub headers: Vec<String>,
    pub body: Option<Vec<u8>>,
    pub redirects: usize,
    pub errors_fail: bool,
    pub connecting: Duration,
    pub silence: Duration,
    pub end: Option<Instant>,
    pub roots: Option<PathBuf>,
}

pub enum Event {
    Place { url: String, address: String },
    Status(u16),
    Header(Vec<u8>),
    Body(Vec<u8>),
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Place {
    pub tls: bool,
    pub host: String,
    pub port: u16,
}

pub struct Url {
    pub place: Place,
    path: String,
}

impl Url {
    pub fn parse(url: &str) -> Result<Url> {
        let wrong = || Failure(MALFORMED_URL, format!("not a URL: {url:?}"));
        // No space or line end may get into the request
        if url.bytes().any(|byte| byte <= b' ' || byte == 127) {
            return Err(wrong());
        }
        let (scheme, rest) = url.split_once("://").ok_or_else(wrong)?;
        let tls = match scheme.to_ascii_lowercase().as_str() {
            "https" => true,
            "http" => false,
            _ => return fail(UNSUPPORTED_PROTOCOL, format!("only http and https are known: {url}")),
        };
        let rest = rest.split('#').next().unwrap();
        let (place, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
        if place.contains('@') {
            return fail(UNSUPPORTED_PROTOCOL, "names and passwords in a URL are not supported");
        }
        let (host, port) = match place.rsplit_once(':') {
            Some((host, port)) if !port.ends_with(']') => (host, port.parse().map_err(|_| wrong())?),
            _ => (place, if tls { 443 } else { 80 }),
        };
        if host.is_empty() {
            return Err(wrong());
        }
        let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
        Ok(Url { place: Place { tls, host: host.to_ascii_lowercase(), port }, path })
    }

    fn text(&self) -> String {
        format!("{}://{}{}", if self.place.tls { "https" } else { "http" }, self.host(), self.path)
    }

    fn host(&self) -> String {
        let Place { tls, host, port } = &self.place;
        if *port == if *tls { 443 } else { 80 } { host.clone() } else { format!("{host}:{port}") }
    }

    // A redirect names a whole URL, or leaves out the parts that stay
    fn join(&self, target: &str) -> Result<Url> {
        let target = target.split('#').next().unwrap();
        let all = self.text();
        let place = &all[..all.len() - self.path.len()];
        let path = self.path.split('?').next().unwrap();
        Url::parse(&if target.split(['/', '?']).next().unwrap().ends_with(':') {
            target.to_string()
        } else if target.starts_with("//") {
            format!("{}:{target}", if self.place.tls { "https" } else { "http" })
        } else if target.starts_with('/') {
            format!("{place}{target}")
        } else if target.starts_with('?') {
            format!("{place}{path}{target}")
        } else {
            format!("{place}{}{target}", &path[..=path.rfind('/').unwrap()])
        })
    }
}

enum Stream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Stream {
    fn socket(&self) -> &TcpStream {
        match self {
            Stream::Plain(socket) => socket,
            Stream::Tls(tls) => &tls.sock,
        }
    }
}

impl Read for Stream {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(socket) => socket.read(bytes),
            Stream::Tls(tls) => tls.read(bytes),
        }
    }
}

struct Connection {
    stream: BufReader<Stream>,
    address: String,
}

// What went wrong in a connection: a certificate, TLS, no answer in time, or `code`
fn broken(code: i32) -> impl Fn(io::Error) -> Failure {
    move |error| {
        let tls = error.get_ref().and_then(|inner| inner.downcast_ref::<rustls::Error>());
        let code = match (tls, error.kind()) {
            (Some(rustls::Error::InvalidCertificate(_)), _) => WRONG_CERTIFICATE,
            (Some(_), _) => TLS_ERROR,
            (_, ErrorKind::WouldBlock | ErrorKind::TimedOut) => TIMEOUT,
            _ => code,
        };
        Failure(code, error.to_string())
    }
}

// Free connections, and what TLS needs to trust a server
#[derive(Default)]
pub struct Pool {
    free: Mutex<HashMap<Place, Vec<Connection>>>,
    trust: Mutex<HashMap<PathBuf, Arc<ClientConfig>>>,
}

const ROOTS: [&str; 5] = [
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/ca-bundle.pem",
    "/etc/ssl/cert.pem",
    "/etc/pki/tls/cacert.pem",
];

impl Pool {
    fn trust(&self, roots: &Option<PathBuf>) -> Result<Arc<ClientConfig>> {
        let named = roots.clone().or_else(|| std::env::var_os("SSL_CERT_FILE").map(PathBuf::from));
        let path = match named.or_else(|| ROOTS.iter().map(PathBuf::from).find(|path| Path::exists(path))) {
            Some(path) => path,
            None => return fail(NO_ROOTS, "this computer has no file of trusted certificates"),
        };
        let mut known = self.trust.lock().unwrap();
        if let Some(config) = known.get(&path) {
            return Ok(config.clone());
        }
        let mut store = RootCertStore::empty();
        let wrong = |error| Failure(NO_ROOTS, format!("{}: {error}", path.display()));
        // One that rustls cannot read is left out, as others remain
        for certificate in CertificateDer::pem_file_iter(&path).map_err(wrong)? {
            let _ = store.add(certificate.map_err(wrong)?);
        }
        let mut config = ClientConfig::builder_with_provider(Arc::new(crate::crypto::provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|error| Failure(TLS_ERROR, error.to_string()))?
            .with_root_certificates(store)
            .with_no_client_auth();
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(known.entry(path).or_insert(Arc::new(config)).clone())
    }

    fn connect(&self, place: &Place, request: &Request) -> Result<Connection> {
        let host = place.host.trim_start_matches('[').trim_end_matches(']');
        let addresses = (host, place.port).to_socket_addrs().map_err(|error| Failure(NO_HOST, format!("{host}: {error}")))?;
        let mut last = Failure(NO_HOST, format!("{host} has no address"));
        for address in addresses {
            let socket = match TcpStream::connect_timeout(&address, request.connecting) {
                Ok(socket) => socket,
                Err(error) => {
                    last = broken(NO_CONNECTION)(io::Error::new(error.kind(), format!("{host}: {error}")));
                    continue;
                }
            };
            let _ = socket.set_nodelay(true);
            let _ = socket.set_read_timeout(Some(request.connecting));
            let _ = socket.set_write_timeout(Some(request.silence));
            let stream = if place.tls {
                let name = ServerName::try_from(host.to_string()).map_err(|error| Failure(MALFORMED_URL, error.to_string()))?;
                let client = ClientConnection::new(self.trust(&request.roots)?, name);
                let mut tls = StreamOwned::new(client.map_err(|error| Failure(TLS_ERROR, error.to_string()))?, socket);
                while tls.conn.is_handshaking() {
                    tls.conn.complete_io(&mut tls.sock).map_err(broken(TLS_ERROR))?;
                }
                Stream::Tls(Box::new(tls))
            } else {
                Stream::Plain(socket)
            };
            return Ok(Connection { stream: BufReader::with_capacity(1 << 14, stream), address: address.ip().to_string() });
        }
        Err(last)
    }

    // `tell` gives the parts to the caller and answers whether to go on
    pub fn transfer(&self, request: &Request, tell: &mut dyn FnMut(Event) -> bool) -> Result<()> {
        let mut url = Url::parse(&request.url)?;
        let mut request = request.clone();
        for _ in 0..=request.redirects {
            let mut answer = None;
            // The other side may have closed a connection that waited here. Then a new one is made
            while let Some(mut old) = self.take(&url.place) {
                match exchange(&mut old, &url, &request, tell) {
                    Err((false, Failure(SEND_ERROR | RECEIVE_ERROR, _))) => continue,
                    other => answer = Some((other, old)),
                }
                break;
            }
            let (result, connection) = match answer {
                Some(answer) => answer,
                None => {
                    let mut new = self.connect(&url.place, &request)?;
                    (exchange(&mut new, &url, &request, tell), new)
                }
            };
            let Answer { again, target, status } = result.map_err(|(_, failure)| failure)?;
            if again {
                self.free.lock().unwrap().entry(url.place.clone()).or_default().push(connection);
            }
            let Some(target) = target else {
                return Ok(());
            };
            let next = url.join(&target)?;
            // What was meant for one server is not told to another one
            if next.place != url.place {
                request.headers.retain(|line| {
                    let name = line.split([':', ';']).next().unwrap().trim();
                    !["authorization", "cookie", "host"].contains(&name.to_ascii_lowercase().as_str())
                });
            }
            if matches!((status, request.method.as_str()), (301 | 302, "POST")) || status == 303 && request.method != "HEAD" {
                request.method = "GET".into();
                request.body = None;
            }
            url = next;
        }
        fail(TOO_MANY_REDIRECTS, format!("more than {} redirects", request.redirects))
    }

    fn take(&self, place: &Place) -> Option<Connection> {
        self.free.lock().unwrap().get_mut(place)?.pop()
    }
}

struct Answer {
    again: bool,
    target: Option<String>,
    status: u16,
}

fn head(url: &Url, request: &Request) -> Result<Vec<u8>> {
    let mut lines = vec![format!("{} {} HTTP/1.1", request.method, url.path)];
    let named = |name: &str| {
        request.headers.iter().any(|line| line.split([':', ';']).next().unwrap().trim().eq_ignore_ascii_case(name))
    };
    if !named("Host") {
        lines.push(format!("Host: {}", url.host()));
    }
    if !named("Accept") {
        lines.push("Accept: */*".into());
    }
    if let Some(body) = &request.body {
        lines.push(format!("Content-Length: {}", body.len()));
        if request.method == "POST" && !named("Content-Type") {
            lines.push("Content-Type: application/x-www-form-urlencoded".into());
        }
    }
    for line in &request.headers {
        // As for curl, "Name:" leaves a line out, and "Name;" sends it without a value
        match (line.split_once(':'), line.strip_suffix(';')) {
            (Some((_, value)), _) if value.trim().is_empty() => {}
            (Some(_), _) => lines.push(line.clone()),
            (None, Some(name)) => lines.push(format!("{name}:")),
            (None, None) => {}
        }
    }
    if lines.iter().any(|line| line.contains(['\r', '\n', '\0'])) {
        return fail(BAD_ARGUMENT, "a line end inside a header");
    }
    Ok((lines.join("\r\n") + "\r\n\r\n").into_bytes())
}

// One request and its answer. The failure tells also whether a part of the answer had arrived
fn exchange(
    connection: &mut Connection, url: &Url, request: &Request, tell: &mut dyn FnMut(Event) -> bool,
) -> std::result::Result<Answer, (bool, Failure)> {
    let before = |failure| (false, failure);
    let after = |failure| (true, failure);
    let aborted = || (true, Failure(ABORTED, "stopped by the caller".into()));
    let _ = connection.stream.get_ref().socket().set_read_timeout(Some(request.silence));
    let mut bytes = head(url, request).map_err(before)?;
    bytes.extend(request.body.iter().flatten());
    let sent = match connection.stream.get_mut() {
        Stream::Plain(socket) => socket.write_all(&bytes),
        Stream::Tls(tls) => tls.write_all(&bytes).and_then(|()| tls.flush()),
    };
    sent.map_err(broken(SEND_ERROR)).map_err(before)?;
    let from = &mut connection.stream;
    from.fill_buf().map_err(broken(RECEIVE_ERROR)).map_err(before)?;
    if from.buffer().is_empty() {
        return Err((false, Failure(RECEIVE_ERROR, "the server closed the connection".into())));
    }
    if !tell(Event::Place { url: url.text(), address: connection.address.clone() }) {
        return Err(aborted());
    }

    // Answers from 100 to 199 only announce the one that counts
    let (mut status, mut newer, mut headers);
    loop {
        let first = line(from).map_err(after)?;
        let text = String::from_utf8_lossy(&first).into_owned();
        let mut words = text.split_ascii_whitespace();
        newer = words.next() == Some("HTTP/1.1");
        status = match words.next().and_then(|word| word.parse().ok()) {
            Some(status) if text.starts_with("HTTP/1.") => status,
            _ => return Err((true, Failure(RECEIVE_ERROR, format!("not an answer of HTTP/1.1: {:?}", text.trim())))),
        };
        headers = Vec::<(String, String)>::new();
        if !tell(Event::Status(status)) || !tell(Event::Header(first)) {
            return Err(aborted());
        }
        loop {
            let line = line(from).map_err(after)?;
            let text = String::from_utf8_lossy(&line).trim().to_string();
            if !tell(Event::Header(line)) {
                return Err(aborted());
            }
            match text.split_once(':') {
                Some((name, value)) => headers.push((name.trim().to_ascii_lowercase(), value.trim().into())),
                None if text.is_empty() => break,
                None => {}
            }
            if headers.len() > 1000 {
                return Err((true, Failure(RECEIVE_ERROR, "too many headers".into())));
            }
        }
        if status >= 200 {
            break;
        }
    }
    let value = |name: &str| headers.iter().find(|(other, _)| other == name).map(|(_, value)| value.as_str());
    let has = |name: &str, word: &str| {
        headers.iter().filter(|(other, _)| other == name).any(|(_, value)| value.split(',').any(|part| part.trim().eq_ignore_ascii_case(word)))
    };
    let target = value("location").filter(|_| matches!(status, 301 | 302 | 303 | 307 | 308) && request.redirects > 0).map(String::from);
    if request.errors_fail && status >= 400 {
        return Err((true, Failure(HTTP_ERROR, format!("the server answered {status}"))));
    }

    // The body has the announced length, comes in chunks, or lasts until the server closes the connection
    let silent = target.is_some();
    let late = || request.end.map_or(false, |end| Instant::now() > end);
    let mut copy = |from: &mut dyn BufRead, length: Option<u64>| -> Result<()> {
        let mut left = length.unwrap_or(u64::MAX);
        while left > 0 {
            let part = from.fill_buf().map_err(broken(RECEIVE_ERROR))?;
            let size = left.min(part.len() as u64) as usize;
            if size == 0 {
                return if length.is_none() { Ok(()) } else { fail(RECEIVE_ERROR, "the server closed the connection too early") };
            }
            if late() {
                return fail(TIMEOUT, "the transfer took too long");
            }
            if !silent && !tell(Event::Body(part[..size].to_vec())) {
                return fail(ABORTED, "stopped by the caller");
            }
            from.consume(size);
            left -= size as u64;
        }
        Ok(())
    };
    let mut again = newer && !has("connection", "close");
    if request.method == "HEAD" || matches!(status, 204 | 304) {
    } else if has("transfer-encoding", "chunked") {
        loop {
            let text = String::from_utf8_lossy(&line(from).map_err(after)?).into_owned();
            let digits = text.split(';').next().unwrap().trim();
            let Ok(length) = u64::from_str_radix(digits, 16) else {
                return Err((true, Failure(RECEIVE_ERROR, format!("not the length of a chunk: {digits:?}"))));
            };
            copy(from, Some(length)).map_err(after)?;
            // An empty line ends each chunk. After the last one there may be headers before it
            while line(from).map_err(after)?.trim_ascii() != b"" {
                if length > 0 {
                    return Err((true, Failure(RECEIVE_ERROR, "a chunk is longer than announced".into())));
                }
            }
            if length == 0 {
                break;
            }
        }
    } else if let Some(length) = value("content-length") {
        let length = length.parse().map_err(|_| (true, Failure(RECEIVE_ERROR, format!("not a length: {length:?}"))))?;
        copy(from, Some(length)).map_err(after)?;
    } else {
        again = false;
        copy(from, None).map_err(after)?;
    }
    Ok(Answer { again, target, status })
}

fn line(from: &mut BufReader<Stream>) -> Result<Vec<u8>> {
    let mut line = Vec::new();
    from.take(1 << 16).read_until(b'\n', &mut line).map_err(broken(RECEIVE_ERROR))?;
    if line.last() != Some(&b'\n') {
        return fail(RECEIVE_ERROR, "the server closed the connection inside a line");
    }
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    // A server on this computer. For each connection it has a list of answers and gives one per request. It returns the requests
    fn server(connections: Vec<Vec<&'static str>>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let place = format!("http://{}", listener.local_addr().unwrap());
        let work = move || {
            let mut requests = Vec::new();
            for answers in connections {
                let mut from = BufReader::new(listener.accept().unwrap().0);
                for answer in answers {
                    let (mut request, mut length) = (String::new(), 0);
                    while !request.ends_with("\r\n\r\n") {
                        let start = request.len();
                        assert_ne!(from.read_line(&mut request).unwrap(), 0, "the client left");
                        if let Some(size) = request[start..].strip_prefix("Content-Length: ") {
                            length = size.trim().parse().unwrap();
                        }
                    }
                    let mut body = vec![0; length];
                    from.read_exact(&mut body).unwrap();
                    requests.push(request + std::str::from_utf8(&body).unwrap());
                    from.get_mut().write_all(answer.as_bytes()).unwrap();
                }
            }
            requests
        };
        (place, std::thread::spawn(work))
    }

    fn request(url: String) -> Request {
        let second = Duration::from_secs(1);
        Request {
            url,
            method: "GET".into(),
            headers: vec!["Authorization: secret".into()],
            body: None,
            redirects: 5,
            errors_fail: false,
            connecting: second,
            silence: second,
            end: None,
            roots: None,
        }
    }

    fn get(pool: &Pool, request: &Request) -> std::result::Result<(u16, String), i32> {
        let (mut last, mut body) = (0, Vec::new());
        let result = pool.transfer(request, &mut |event| {
            match event {
                Event::Status(status) => last = status,
                Event::Body(part) => body.extend(part),
                _ => {}
            }
            true
        });
        result.map(|()| (last, String::from_utf8(body).unwrap())).map_err(|failure| failure.0)
    }

    #[test]
    fn bodies() {
        let (place, server) = server(vec![
            vec![
                "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\none",
                "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4;x\r\ntwo \r\nA\r\n0123456789\r\n0\r\nEnd: 1\r\n\r\n",
                "HTTP/1.1 304 Not Modified\r\nContent-Length: 9\r\n\r\n",
                "HTTP/1.1 200 OK\r\n\r\nuntil the end",
            ],
            vec!["HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nshort"],
            vec!["HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\ntoo long\r\n0\r\n\r\n"],
            vec!["HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nfour\r\n"],
        ]);
        let (pool, request) = (Pool::default(), request(place));
        let answers: Vec<_> = (0..7).map(|_| get(&pool, &request)).collect();
        let good = |status, text: &str| Ok((status, text.to_string()));
        assert_eq!(answers[..4], [good(200, "one"), good(200, "two 0123456789"), good(304, ""), good(200, "until the end")]);
        assert_eq!(answers[4..], [Err(RECEIVE_ERROR), Err(RECEIVE_ERROR), Err(RECEIVE_ERROR)]);
        assert_eq!(server.join().unwrap().len(), 7);
    }

    #[test]
    fn a_closed_connection_is_replaced() {
        let answer = "HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\n.";
        let (place, server) = server(vec![vec![answer], vec![answer]]);
        let (pool, request) = (Pool::default(), request(place));
        assert_eq!(get(&pool, &request), Ok((200, ".".into())));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(get(&pool, &request), Ok((200, ".".into())));
        assert_eq!(server.join().unwrap().len(), 2);
    }

    #[test]
    fn redirects() {
        let (other, last) = server(vec![vec!["HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"]]);
        let away = format!("HTTP/1.1 302 Found\r\nLocation: {other}/d?e#f\r\nContent-Length: 4\r\n\r\naway");
        let (place, first) = server(vec![vec!["HTTP/1.1 307 Same\r\nLocation: c\r\nContent-Length: 0\r\n\r\n", away.leak()]]);
        let mut request = request(format!("{place}/a/b?q=/"));
        request.method = "POST".into();
        request.body = Some(b"text".to_vec());
        assert_eq!(get(&Pool::default(), &request), Ok((200, "ok".into())));
        let (first, last) = (first.join().unwrap(), last.join().unwrap());
        assert!(first[0].starts_with("POST /a/b?q=/ HTTP/1.1\r\n") && first[0].ends_with("\r\n\r\ntext"));
        assert!(first[1].starts_with("POST /a/c HTTP/1.1\r\n") && first[1].contains("secret") && first[1].ends_with("text"));
        assert!(last[0].starts_with("GET /d?e HTTP/1.1\r\n") && last[0].ends_with("\r\n\r\n"));
        assert!(!last[0].contains("secret"), "another server learns the secret");
    }

    #[test]
    fn no_endless_redirects_and_waiting() {
        let again = "HTTP/1.1 301 Moved\r\nLocation: /\r\nContent-Length: 0\r\n\r\n";
        let (place, _server) = server(vec![vec![again; 6], vec!["HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\n", ""]]);
        let (pool, mut request) = (Pool::default(), request(place));
        assert_eq!(get(&pool, &request), Err(TOO_MANY_REDIRECTS));
        pool.free.lock().unwrap().clear();
        request.silence = Duration::from_millis(100);
        assert_eq!(get(&pool, &request), Err(TIMEOUT));
    }

    #[test]
    fn lines_cannot_be_smuggled() {
        let pool = Pool::default();
        assert_eq!(get(&pool, &request("http://127.0.0.1/ HTTP/1.1\r\nX: y".into())), Err(MALFORMED_URL));
        let url = Url::parse("http://x").unwrap();
        let mut request = request(String::new());
        request.headers.push("A: b\r\nC: d".into());
        assert!(matches!(head(&url, &request), Err(Failure(BAD_ARGUMENT, _))));
    }
}
