// The functions of the C library curl that cargo calls, in Rust, for HTTP/1.1 over TLS 1.3. Each transfer has its own thread. What it
// receives goes through a channel to the caller, whose functions are called only while the caller asks for progress, as curl does it
#![allow(clippy::missing_safety_doc)]
mod crypto;
mod absent;
mod http;

use http::{Event, Failure, Pool, Request, Url};
use std::cell::UnsafeCell;
use std::collections::{HashMap, VecDeque};
use std::ffi::{c_char, c_int, c_long, c_void, CStr, CString};
use std::io::Write;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

const NOT_BUILT_IN: c_int = 4;
const UNKNOWN_OPTION: c_int = 48;

type Give = unsafe extern "C" fn(*mut c_char, usize, usize, *mut c_void) -> usize;
type Progress = unsafe extern "C" fn(*mut c_void, f64, f64, f64, f64) -> c_int;

#[repr(C)]
pub struct List {
    data: *mut c_char,
    next: *mut List,
}

// What the caller wants, by curl_easy_setopt
#[derive(Clone)]
struct Options {
    url: String,
    method: Option<String>,
    agent: Option<String>,
    headers: *const List,
    nobody: bool,
    upload: bool,
    post: bool,
    fields: Option<Vec<u8>>,
    fields_at: *const u8,
    fields_size: Option<usize>,
    follow: bool,
    redirects: usize,
    errors_fail: bool,
    connecting: Duration,
    silence: Duration,
    whole: Option<Duration>,
    roots: Option<String>,
    no_proxy: bool,
    progress: bool,
    write: Option<Give>,
    write_data: *mut c_void,
    header: Option<Give>,
    header_data: *mut c_void,
    read: Option<Give>,
    read_data: *mut c_void,
    progress_function: Option<Progress>,
    progress_data: *mut c_void,
    error_text: *mut c_char,
    private: *mut c_void,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            url: String::new(),
            method: None,
            agent: None,
            headers: null(),
            nobody: false,
            upload: false,
            post: false,
            fields: None,
            fields_at: null(),
            fields_size: None,
            follow: false,
            redirects: 30,
            errors_fail: false,
            connecting: Duration::from_secs(300),
            silence: Duration::from_secs(300),
            whole: None,
            roots: None,
            no_proxy: false,
            progress: false,
            write: None,
            write_data: null_mut(),
            header: None,
            header_data: null_mut(),
            read: None,
            read_data: null_mut(),
            progress_function: None,
            progress_data: null_mut(),
            error_text: null_mut(),
            private: null_mut(),
        }
    }
}

// A transfer: what is wanted, and what is known of the answer
#[derive(Default)]
pub struct Easy {
    options: Options,
    pool: Pool,
    status: u16,
    url: CString,
    address: CString,
    content_type: Option<CString>,
    length: Option<f64>,
    received: f64,
}

unsafe fn text(from: usize) -> Option<String> {
    let from = from as *const c_char;
    (!from.is_null()).then(|| CStr::from_ptr(from).to_string_lossy().into_owned())
}

#[no_mangle]
pub extern "C" fn curl_easy_init() -> *mut Easy {
    Box::into_raw(Box::default())
}
#[no_mangle]
pub unsafe extern "C" fn curl_easy_cleanup(easy: *mut Easy) {
    if !easy.is_null() {
        drop(Box::from_raw(easy));
    }
}
#[no_mangle]
pub unsafe extern "C" fn curl_easy_reset(easy: *mut Easy) {
    (*easy).options = Options::default();
}

// C passes the value like any other argument, as it is a whole number or a pointer in all calls
#[no_mangle]
pub unsafe extern "C" fn curl_easy_setopt(easy: *mut Easy, option: c_int, value: usize) -> c_int {
    let o = &mut (*easy).options;
    let yes = value != 0;
    let seconds = |value: usize| if value == 0 { Duration::from_secs(300) } else { Duration::from_secs(value as u64) };
    match option {
        // Numbers
        13 => o.whole = yes.then(|| Duration::from_secs(value as u64)),
        20 => o.silence = seconds(value),
        43 => o.progress = !yes,
        44 => o.nobody = yes,
        45 => o.errors_fail = yes,
        46 | 54 => (o.upload, o.nobody) = (yes, o.nobody && !yes),
        47 => (o.post, o.nobody) = (yes, o.nobody && !yes),
        52 => o.follow = yes,
        60 | 30120 => o.fields_size = (value as isize >= 0).then_some(value),
        64 | 81 if !yes => return NOT_BUILT_IN, // certificates are always verified
        68 => o.redirects = if value as c_long == -1 { usize::MAX - 1 } else { value },
        78 => o.connecting = seconds(value),
        80 => (o.nobody, o.upload, o.post) = (false, false, false),
        155 => o.whole = yes.then(|| Duration::from_millis(value as u64)),
        156 => o.connecting = if yes { Duration::from_millis(value as u64) } else { seconds(0) },
        // Pointers to data. All but POSTFIELDS and the list of headers are copied now
        10001 => o.write_data = value as _,
        10002 => o.url = text(value).unwrap_or_default(),
        10004 => match text(value) {
            Some(proxy) if !proxy.is_empty() => return NOT_BUILT_IN,
            proxy => o.no_proxy = proxy.is_some(),
        },
        10009 => o.read_data = value as _,
        10010 => o.error_text = value as _,
        10015 => (o.fields_at, o.fields, o.post, o.nobody) = (value as _, None, true, false),
        10018 => o.agent = text(value),
        10023 => o.headers = value as _,
        10029 => o.header_data = value as _,
        10036 => o.method = text(value),
        10057 => o.progress_data = value as _,
        10065 => o.roots = text(value),
        10103 => o.private = value as _,
        10165 => {
            o.fields_at = value as _;
            o.fields = o.given();
            (o.post, o.nobody) = (true, false);
        }
        // Pointers to functions
        20011 => o.write = std::mem::transmute::<usize, Option<Give>>(value),
        20012 => o.read = std::mem::transmute::<usize, Option<Give>>(value),
        20056 => o.progress_function = std::mem::transmute::<usize, Option<Progress>>(value),
        20079 => o.header = std::mem::transmute::<usize, Option<Give>>(value),
        // These change nothing here: the slowest speed, the version of TLS and its details, verifying, ways of HTTP/2, the size of
        // buffers, how sockets are kept alive, messages for errors in the program, signals, a folder of roots, compression, the length
        // of an upload, and functions for seeking, sockets and OpenSSL
        19 | 32 | 41 | 64 | 81 | 84 | 92 | 98 | 99 | 119 | 121 | 213..=216 | 237 | 14 | 30115 => {}
        10095 | 10097 | 10102 | 10109 | 10164 | 10168 | 20094 | 20108 | 20163 | 20167 => {}
        _ => return UNKNOWN_OPTION,
    }
    0
}

impl Options {
    unsafe fn given(&self) -> Option<Vec<u8>> {
        if self.fields.is_some() || self.fields_at.is_null() {
            return self.fields.clone();
        }
        let size = self.fields_size.unwrap_or_else(|| CStr::from_ptr(self.fields_at.cast()).count_bytes());
        Some(std::slice::from_raw_parts(self.fields_at, size).to_vec())
    }

    // Everything the thread of a transfer needs. The body is read from the caller now
    unsafe fn request(&self) -> Result<Request, Failure> {
        let proxies = ["http_proxy", "https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"];
        if !self.no_proxy && proxies.iter().any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty())) {
            return Err(Failure(http::NO_PROXY, "proxies are not supported".into()));
        }
        let mut headers: Vec<String> = self.agent.iter().map(|agent| format!("User-Agent: {agent}")).collect();
        let mut line = self.headers;
        while !line.is_null() {
            headers.extend(text((*line).data as usize));
            line = (*line).next;
        }
        let mut body = None;
        if self.post || self.upload {
            body = self.given().filter(|_| self.post);
            if let (None, Some(read)) = (&body, self.read) {
                let (mut all, mut part) = (Vec::new(), vec![0u8; 1 << 14]);
                loop {
                    match read(part.as_mut_ptr().cast(), 1, part.len(), self.read_data) {
                        0 => break,
                        size if size > part.len() => return Err(Failure(http::ABORTED, "stopped by the caller".into())),
                        size => all.extend(&part[..size]),
                    }
                }
                body = Some(all);
            }
            body = body.or(Some(Vec::new()));
        }
        let usual = match () {
            _ if self.nobody => "HEAD",
            _ if self.upload => "PUT",
            _ if self.post => "POST",
            _ => "GET",
        };
        Ok(Request {
            url: self.url.clone(),
            method: self.method.clone().unwrap_or_else(|| usual.into()),
            headers,
            body,
            redirects: if self.follow { self.redirects } else { 0 },
            errors_fail: self.errors_fail,
            connecting: self.connecting,
            silence: self.silence,
            end: self.whole.map(|time| Instant::now() + time),
            roots: self.roots.clone().map(Into::into),
        })
    }
}

// Gives a part of the answer to the functions of the caller
unsafe fn give(easy: *mut Easy, event: Event) -> Result<(), Failure> {
    let (function, data, mut bytes) = match event {
        Event::Place { url, address } => {
            (*easy).url = CString::new(url).unwrap_or_default();
            (*easy).address = CString::new(address).unwrap_or_default();
            return Ok(());
        }
        Event::Status(status) => {
            ((*easy).status, (*easy).received, (*easy).length, (*easy).content_type) = (status, 0.0, None, None);
            return Ok(());
        }
        Event::Header(line) => {
            if let Some((name, value)) = std::str::from_utf8(&line).ok().and_then(|line| line.split_once(':')) {
                match name.to_ascii_lowercase().as_str() {
                    "content-length" => (*easy).length = value.trim().parse().ok(),
                    "content-type" => (*easy).content_type = CString::new(value.trim()).ok(),
                    _ => {}
                }
            }
            ((*easy).options.header, (*easy).options.header_data, line)
        }
        Event::Body(part) => {
            (*easy).received += part.len() as f64;
            if (*easy).options.write.is_none() {
                return std::io::stdout().write_all(&part).map_err(|error| Failure(http::WRITE_ERROR, error.to_string()));
            }
            ((*easy).options.write, (*easy).options.write_data, part)
        }
    };
    match function {
        Some(function) if function(bytes.as_mut_ptr().cast(), 1, bytes.len(), data) != bytes.len() => {
            Err(Failure(http::WRITE_ERROR, "the caller did not take the answer".into()))
        }
        _ => Ok(()),
    }
}

unsafe fn progress(easy: *mut Easy) -> Result<(), Failure> {
    let (options, length, received) = (&(*easy).options, (*easy).length.unwrap_or(0.0), (*easy).received);
    match options.progress_function.filter(|_| options.progress) {
        Some(function) if function(options.progress_data, length, received, 0.0, 0.0) != 0 => {
            Err(Failure(http::ABORTED, "stopped by the caller".into()))
        }
        _ => Ok(()),
    }
}

// The code of a finished transfer. The text of the failure goes to the place the caller named, which has 256 bytes
unsafe fn finish(easy: *mut Easy, result: Result<(), Failure>) -> c_int {
    let Err(Failure(code, text)) = result else {
        return 0;
    };
    let to = (*easy).options.error_text;
    if !to.is_null() {
        let length = text.len().min(255);
        text.as_ptr().copy_to(to.cast(), length);
        *to.add(length) = 0;
    }
    code
}

#[no_mangle]
pub unsafe extern "C" fn curl_easy_perform(easy: *mut Easy) -> c_int {
    let mut stopped = Ok(());
    let result = (*easy).options.request().and_then(|request| {
        let mut tell = |event| {
            stopped = give(easy, event).and_then(|()| progress(easy));
            stopped.is_ok()
        };
        (*std::ptr::addr_of!((*easy).pool)).transfer(&request, &mut tell)
    });
    finish(easy, stopped.and(result))
}

#[no_mangle]
pub unsafe extern "C" fn curl_easy_getinfo(easy: *mut Easy, what: c_int, to: *mut c_void) -> c_int {
    let easy = &*easy;
    match what {
        0x10_0001 => *to.cast() = easy.url.as_ptr(),
        0x10_0012 => *to.cast() = easy.content_type.as_ref().map_or(null(), |kind| kind.as_ptr()),
        0x10_0015 => *to.cast() = easy.options.private,
        0x10_0020 => *to.cast() = easy.address.as_ptr(),
        0x20_0002 => *to.cast() = c_long::from(easy.status),
        0x30_0008 => *to.cast() = easy.received,
        0x30_000f => *to.cast() = easy.length.unwrap_or(-1.0),
        _ => return UNKNOWN_OPTION,
    }
    0
}

// Several transfers at once
enum News {
    Of(u64, Event),
    End(u64, Result<(), Failure>),
    Wake,
}

struct Active {
    easy: *mut Easy,
    stop: Arc<AtomicBool>,
}

#[repr(C)]
pub struct Message {
    kind: c_int,
    easy: *mut Easy,
    result: usize,
}

pub struct Multi {
    // Other threads use only this one, to wake up the caller
    news: SyncSender<News>,
    own: UnsafeCell<Own>,
}

struct Own {
    from: Receiver<News>,
    seen: VecDeque<News>,
    pool: Arc<Pool>,
    waiting: VecDeque<*mut Easy>,
    active: HashMap<u64, Active>,
    places: HashMap<u64, http::Place>,
    count: u64,
    per_host: usize,
    in_total: usize,
    done: VecDeque<Message>,
    last: Message,
}

impl Own {
    unsafe fn start(&mut self, news: &SyncSender<News>) {
        for _ in 0..self.waiting.len() {
            let easy = self.waiting.pop_front().unwrap();
            let request = (*easy).options.request();
            let place = request.as_ref().ok().and_then(|request| Url::parse(&request.url).ok()).map(|url| url.place);
            let same = self.places.values().filter(|other| Some(*other) == place.as_ref()).count();
            if self.places.len() >= self.in_total || same >= self.per_host {
                self.waiting.push_back(easy);
                continue;
            }
            self.count += 1;
            let (number, stop, news, pool) = (self.count, Arc::new(AtomicBool::new(false)), news.clone(), self.pool.clone());
            self.active.insert(number, Active { easy, stop: stop.clone() });
            self.places.extend(place.map(|place| (number, place)));
            let work = move || {
                let mut tell = |event| !stop.load(Ordering::Relaxed) && news.send(News::Of(number, event)).is_ok();
                let result = request.and_then(|request| pool.transfer(&request, &mut tell));
                let _ = news.send(News::End(number, result));
            };
            // Without another thread the transfer fails, as the caller cannot wait for it
            if std::thread::Builder::new().spawn(work).is_err() {
                self.places.remove(&number);
                self.end(number, Err(Failure(http::NO_CONNECTION, "no thread for the transfer".into())));
            }
        }
    }

    unsafe fn end(&mut self, number: u64, result: Result<(), Failure>) {
        if let Some(Active { easy, stop }) = self.active.remove(&number) {
            stop.store(true, Ordering::Relaxed);
            self.done.push_back(Message { kind: 1, easy, result: finish(easy, result) as usize });
        }
    }
}

#[no_mangle]
pub extern "C" fn curl_multi_init() -> *mut Multi {
    let (news, from) = sync_channel(256);
    let own = Own {
        from,
        seen: VecDeque::new(),
        pool: Arc::default(),
        waiting: VecDeque::new(),
        active: HashMap::new(),
        places: HashMap::new(),
        count: 0,
        per_host: 8,
        in_total: 64,
        done: VecDeque::new(),
        last: Message { kind: 0, easy: null_mut(), result: 0 },
    };
    Box::into_raw(Box::new(Multi { news, own: UnsafeCell::new(own) }))
}
#[no_mangle]
pub unsafe extern "C" fn curl_multi_cleanup(multi: *mut Multi) -> c_int {
    // Threads that still run stop, as nobody receives their news
    drop(Box::from_raw(multi));
    0
}
#[no_mangle]
pub unsafe extern "C" fn curl_multi_setopt(multi: *mut Multi, option: c_int, value: usize) -> c_int {
    let own = &mut *(*multi).own.get();
    match option {
        7 => own.per_host = if value == 0 { 8 } else { value },
        13 => own.in_total = if value == 0 { 64 } else { value },
        3 | 6 | 8 | 16 => {} // several transfers in one connection
        _ => return 6,
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn curl_multi_add_handle(multi: *mut Multi, easy: *mut Easy) -> c_int {
    (*(*multi).own.get()).waiting.push_back(easy);
    0
}
#[no_mangle]
pub unsafe extern "C" fn curl_multi_remove_handle(multi: *mut Multi, easy: *mut Easy) -> c_int {
    let own = &mut *(*multi).own.get();
    own.waiting.retain(|&other| other != easy);
    own.done.retain(|message| message.easy != easy);
    own.active.retain(|_, active| {
        let stay = active.easy != easy;
        active.stop.fetch_or(!stay, Ordering::Relaxed);
        stay
    });
    0
}

#[no_mangle]
pub unsafe extern "C" fn curl_multi_perform(multi: *mut Multi, running: *mut c_int) -> c_int {
    let own = &mut *(*multi).own.get();
    own.start(&(*multi).news);
    // Only what is there now, so that the caller gets back control also while much arrives
    for _ in 0..256 {
        let Some(news) = own.seen.pop_front().or_else(|| own.from.try_recv().ok()) else {
            break;
        };
        match news {
            News::Of(number, event) => {
                if let Some(easy) = own.active.get(&number).map(|active| active.easy) {
                    if let Err(failure) = give(easy, event) {
                        own.end(number, Err(failure));
                    }
                }
            }
            News::End(number, result) => {
                own.places.remove(&number);
                own.end(number, result);
            }
            News::Wake => {}
        }
    }
    own.start(&(*multi).news);
    let active: Vec<_> = own.active.iter().map(|(&number, active)| (number, active.easy)).collect();
    for (number, easy) in active {
        if let Err(failure) = progress(easy) {
            own.end(number, Err(failure));
        }
    }
    if !running.is_null() {
        *running = (own.active.len() + own.waiting.len()) as c_int;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn curl_multi_info_read(multi: *mut Multi, left: *mut c_int) -> *const Message {
    let own = &mut *(*multi).own.get();
    let message = own.done.pop_front();
    if !left.is_null() {
        *left = own.done.len() as c_int;
    }
    message.map_or(null(), |message| {
        own.last = message;
        &own.last
    })
}

// Until there is news or the time is over. Files of the caller are not watched
#[no_mangle]
pub unsafe extern "C" fn curl_multi_poll(
    multi: *mut Multi, _: *mut c_void, files: u32, milliseconds: c_int, count: *mut c_int,
) -> c_int {
    let own = &mut *(*multi).own.get();
    if files != 0 {
        return 4;
    }
    if own.seen.is_empty() {
        own.seen.extend(own.from.recv_timeout(Duration::from_millis(milliseconds.max(0) as u64)).ok());
    }
    if !count.is_null() {
        *count = own.seen.len() as c_int;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn curl_multi_wait(
    multi: *mut Multi, more: *mut c_void, files: u32, milliseconds: c_int, count: *mut c_int,
) -> c_int {
    // Unlike the function above, this one does not wait when nothing is under way
    let own = &*(*multi).own.get();
    let time = if own.active.is_empty() && own.places.is_empty() { 0 } else { milliseconds };
    curl_multi_poll(multi, more, files, time, count)
}
#[no_mangle]
pub unsafe extern "C" fn curl_multi_wakeup(multi: *mut Multi) -> c_int {
    // A full channel wakes up the caller anyway
    let _ = (*multi).news.try_send(News::Wake);
    0
}
#[no_mangle]
pub unsafe extern "C" fn curl_multi_timeout(multi: *mut Multi, milliseconds: *mut c_long) -> c_int {
    let own = &*(*multi).own.get();
    *milliseconds = if own.seen.is_empty() && own.waiting.is_empty() { -1 } else { 0 };
    0
}

#[no_mangle]
pub unsafe extern "C" fn curl_slist_append(list: *mut List, line: *const c_char) -> *mut List {
    let new = Box::into_raw(Box::new(List { data: CStr::from_ptr(line).to_owned().into_raw(), next: null_mut() }));
    let mut last = list;
    if last.is_null() {
        return new;
    }
    while !(*last).next.is_null() {
        last = (*last).next;
    }
    (*last).next = new;
    list
}
#[no_mangle]
pub unsafe extern "C" fn curl_slist_free_all(mut list: *mut List) {
    while !list.is_null() {
        let line = Box::from_raw(list);
        drop(CString::from_raw(line.data));
        list = line.next;
    }
}

#[repr(C)]
pub struct Version {
    age: c_int,
    version: *const c_char,
    number: u32,
    host: *const c_char,
    features: c_int,
    tls: *const c_char,
    tls_number: c_long,
    zlib: *const c_char,
    protocols: *const *const c_char,
}
struct Shared<T>(T);
unsafe impl<T> Sync for Shared<T> {}
static PROTOCOLS: Shared<[*const c_char; 3]> = Shared([c"http".as_ptr(), c"https".as_ptr(), null()]);
static VERSION: Shared<Version> = Shared(Version {
    age: 0,
    version: c"8.0.0".as_ptr(),
    number: 0x080000,
    host: c"rustseed".as_ptr(),
    features: 1 | 1 << 2 | 1 << 9, // IPv6, TLS, large files
    tls: c"rustls".as_ptr(),
    tls_number: 0,
    zlib: null(),
    protocols: PROTOCOLS.0.as_ptr(),
});

#[no_mangle]
pub extern "C" fn curl_version_info(_: c_int) -> *const Version {
    &VERSION.0
}
#[no_mangle]
pub extern "C" fn curl_global_init(_: c_long) -> c_int {
    0
}
#[no_mangle]
pub extern "C" fn curl_multi_strerror(_: c_int) -> *const c_char {
    c"wrong use of several transfers".as_ptr()
}
#[no_mangle]
pub extern "C" fn curl_share_strerror(_: c_int) -> *const c_char {
    c"nothing is shared".as_ptr()
}
#[no_mangle]
pub extern "C" fn curl_easy_strerror(code: c_int) -> *const c_char {
    match code {
        NOT_BUILT_IN => c"not built in",
        UNKNOWN_OPTION => c"unknown option",
        http::UNSUPPORTED_PROTOCOL => c"unsupported protocol",
        http::MALFORMED_URL => c"not a URL",
        http::NO_PROXY => c"proxies are not supported",
        http::NO_HOST => c"no address of this host",
        http::NO_CONNECTION => c"no connection to the server",
        http::HTTP_ERROR => c"the server answered with an error",
        http::WRITE_ERROR => c"the answer could not be written",
        http::TIMEOUT => c"no answer in time",
        http::TLS_ERROR => c"TLS failed",
        http::ABORTED => c"stopped by the caller",
        http::BAD_ARGUMENT => c"wrong argument",
        http::TOO_MANY_REDIRECTS => c"too many redirects",
        http::SEND_ERROR => c"sending failed",
        http::RECEIVE_ERROR => c"receiving failed",
        http::WRONG_CERTIFICATE => c"the certificate of the server is not trusted",
        http::NO_ROOTS => c"no trusted certificates",
        _ => c"another error",
    }
    .as_ptr()
}
#[no_mangle]
pub extern "C" fn curl_formfree(_: *mut c_void) {}
