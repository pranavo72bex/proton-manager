//! Downloads an archive to the cache folder: resumes, retries and checks it.

use std::{
    fs, io,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

use sha2::{Digest, Sha256};

use crate::{
    optiscaler,
    proton::{Metered, Net, Progress, Result, agent, cache_dir, download_url},
    store,
};

/// Failures in a row, without a new byte, that end a download.
const TRIES: u32 = 5;
/// How long a connection may send nothing.
const STALL: Duration = Duration::from_secs(60);
const KEEP: Duration = Duration::from_secs(7 * 24 * 60 * 60);

enum Failure {
    /// The network or the server, which another try can get past.
    Passing(String),
    Final(String),
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self::Final(e.to_string())
    }
}

pub fn fetch(url: &str, sha256: Option<&str>, net: &Net, progress: &Arc<Progress>) -> Result<fs::File> {
    let dir = cache_dir().ok_or("no home folder")?.join("downloads");
    fetch_in(&dir, url, sha256, net, progress)
}

fn fetch_in(dir: &Path, url: &str, sha256: Option<&str>, net: &Net, progress: &Arc<Progress>) -> Result<fs::File> {
    fs::create_dir_all(dir)?;
    sweep(dir);
    let part = dir.join(format!("{}.part", hex(&Sha256::digest(url))));
    let tag = part.with_extension("etag");
    let mut file = fs::File::options().read(true).write(true).create(true).truncate(false).open(&part)?;
    if file.try_lock().is_err() {
        return Err("this version is already being downloaded".into());
    }
    let forget = || {
        let _ = fs::remove_file(&part);
        let _ = fs::remove_file(&tag);
    };
    let from = download_url(url, net.mirror.as_deref());
    let (mut failures, mut longest) = (0, file.metadata()?.len());
    loop {
        let result = attempt(&mut file, &tag, &from, net, progress);
        if progress.is_cancelled() {
            forget();
            return Err("cancelled".into());
        }
        let why = match result {
            Ok(()) => break,
            Err(Failure::Final(why)) => return Err(why.into()),
            Err(Failure::Passing(why)) => why,
        };
        // A server that cannot resume starts at zero again, so only a new record counts.
        let length = file.metadata()?.len();
        failures = if length > longest { 1 } else { failures + 1 };
        longest = longest.max(length);
        if failures >= TRIES {
            return Err(why.into());
        }
        progress.retry();
        let until = Instant::now() + Duration::from_secs(1 << (failures - 1));
        while Instant::now() < until && !progress.is_cancelled() {
            thread::sleep(Duration::from_millis(100));
        }
    }
    file.rewind()?;
    if let Some(wanted) = sha256 {
        if !optiscaler::copy(&mut file, &mut io::sink())?.eq_ignore_ascii_case(wanted) {
            forget();
            return Err("the download does not match its SHA-256 checksum".into());
        }
        file.rewind()?;
    }
    // The open file stays readable.
    forget();
    Ok(file)
}

/// Asks for what is missing and adds it to the file.
fn attempt(file: &mut fs::File, tag: &Path, url: &str, net: &Net, progress: &Arc<Progress>) -> std::result::Result<(), Failure> {
    let mut have = file.metadata()?.len();
    let known = fs::read_to_string(tag).ok().filter(|tag| have > 0 && !tag.is_empty());
    // A compressed answer would have other byte positions.
    let mut request = agent(net).get(url).header("Accept-Encoding", "identity");
    if let Some(known) = &known {
        request = request.header("Range", format!("bytes={have}-")).header("If-Range", known);
    }
    let response = match request.call() {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(416)) if known.is_some() => {
            file.set_len(0)?;
            return Err(Failure::Passing("the server cannot resume this download".into()));
        }
        Err(e @ ureq::Error::StatusCode(code)) if code < 500 && code != 408 && code != 429 => {
            return Err(Failure::Final(e.to_string()));
        }
        Err(e @ (ureq::Error::BadUri(_) | ureq::Error::InvalidProxyUrl)) => return Err(Failure::Final(e.to_string())),
        Err(e) => return Err(Failure::Passing(e.to_string())),
    };
    let header = |name: &str| response.headers().get(name).and_then(|value| value.to_str().ok());
    let resumed = response.status() == 206;
    if resumed && !header("content-range").is_some_and(|range| range.starts_with(&format!("bytes {have}-"))) {
        file.set_len(0)?;
        return Err(Failure::Passing("the server sent another part of the file".into()));
    }
    if !resumed {
        have = 0;
        file.set_len(0)?;
        // A weak tag does not promise the same bytes.
        let _ = match header("etag").filter(|tag| tag.starts_with('"')) {
            Some(value) => fs::write(tag, value),
            None => fs::remove_file(tag),
        };
    }
    file.seek(SeekFrom::Start(have))?;
    let body = response.into_body();
    let total = body.content_length().map(|length| have + length);
    if let (Some(total), Some(dir)) = (total, tag.parent()) {
        store::has_space(dir, total - have).map_err(|e| Failure::Final(e.to_string()))?;
    }
    progress.start(have, total.unwrap_or(0));

    let mut body = Metered::new(Chunks::new(body.into_reader(), progress.clone()), progress.clone(), net.limit_kb);
    let mut buffer = vec![0; 1 << 16];
    loop {
        match body.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => file.write_all(&buffer[..count])?,
            Err(e) => return Err(Failure::Passing(e.to_string())),
        }
    }
    let length = file.metadata()?.len();
    match total {
        Some(total) if total != length => Err(Failure::Passing("the connection was closed early".into())),
        _ => Ok(()),
    }
}

/// Reads on another thread, so that a silent connection can be given up or cancelled.
struct Chunks {
    from: mpsc::Receiver<io::Result<Vec<u8>>>,
    chunk: io::Cursor<Vec<u8>>,
    progress: Arc<Progress>,
}

impl Chunks {
    fn new(mut body: impl Read + Send + 'static, progress: Arc<Progress>) -> Self {
        let (to, from) = mpsc::sync_channel(4);
        thread::spawn(move || {
            loop {
                let mut chunk = vec![0; 1 << 16];
                let read = body.read(&mut chunk).map(|count| {
                    chunk.truncate(count);
                    chunk
                });
                let last = !matches!(&read, Ok(chunk) if !chunk.is_empty());
                if to.send(read).is_err() || last {
                    return;
                }
            }
        });
        Self { from, chunk: io::Cursor::default(), progress }
    }
}

impl Read for Chunks {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let start = Instant::now();
        while self.chunk.position() == self.chunk.get_ref().len() as u64 {
            match self.from.recv_timeout(Duration::from_millis(100)) {
                Ok(chunk) => {
                    self.chunk = io::Cursor::new(chunk?);
                    if self.chunk.get_ref().is_empty() {
                        return Ok(0);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Err(_) if self.progress.is_cancelled() => return Err(io::Error::other("cancelled")),
                Err(_) if start.elapsed() > STALL => return Err(io::ErrorKind::TimedOut.into()),
                Err(_) => {}
            }
        }
        self.chunk.read(buffer)
    }
}

/// Removes parts nobody came back for.
fn sweep(dir: &Path) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let age = entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|time| time.elapsed().ok());
        let part = fs::File::open(entry.path().with_extension("part"));
        if age.is_some_and(|age| age > KEEP) && part.map_or(true, |part| part.try_lock().is_ok()) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
    };

    use super::*;

    /// Sends one prepared answer for each connection, and returns the requests it got.
    fn serve(answers: Vec<Vec<u8>>) -> (String, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a.tar.gz", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let mut requests = Vec::new();
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                while !request.ends_with("\r\n\r\n") {
                    reader.read_line(&mut request).unwrap();
                }
                requests.push(request.to_lowercase());
                stream.write_all(&answer).unwrap();
            }
            requests
        });
        (url, server)
    }

    fn answer(status: &str, headers: &str, length: usize, body: &str) -> Vec<u8> {
        format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n{headers}\r\n{body}").into_bytes()
    }

    const SUM: &str = "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9";

    fn text(file: fs::File) -> String {
        io::read_to_string(file).unwrap()
    }

    #[test]
    fn resumes_after_a_lost_connection_and_checks_the_sum() {
        let dir = tempfile::tempdir().unwrap();
        let (url, server) = serve(vec![
            answer("200 OK", "ETag: \"v1\"\r\n", 11, "hello "),
            answer("503 Busy", "", 0, ""),
            answer("206 Partial Content", "Content-Range: bytes 6-10/11\r\n", 5, "world"),
        ]);
        let progress = Arc::default();
        let file = fetch_in(dir.path(), &url, Some(SUM), &Net::default(), &progress).unwrap();
        assert_eq!(text(file), "hello world");
        assert_eq!(progress.fraction(), 1.);
        assert!(!progress.is_retrying());
        let requests = server.join().unwrap();
        assert!(!requests[0].contains("range:"));
        assert!(requests[2].contains("range: bytes=6-") && requests[2].contains("if-range: \"v1\""), "{}", requests[2]);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn says_that_it_tries_again() {
        let dir = tempfile::tempdir().unwrap();
        let (url, server) = serve(vec![answer("503 Busy", "", 0, "")]);
        let progress = Arc::<Progress>::default();
        let seen = progress.clone();
        let watch = thread::spawn(move || {
            server.join().unwrap();
            let end = Instant::now() + Duration::from_secs(5);
            while !seen.is_retrying() && Instant::now() < end {
                thread::sleep(Duration::from_millis(5));
            }
            seen.cancel();
            seen.is_retrying()
        });
        assert!(fetch_in(dir.path(), &url, None, &Net::default(), &progress).is_err());
        assert!(watch.join().unwrap());
    }

    #[test]
    fn a_later_run_resumes_and_a_changed_file_starts_over() {
        let dir = tempfile::tempdir().unwrap();
        let (url, server) = serve(vec![answer("200 OK", "ETag: \"v2\"\r\n", 11, "hello world")]);
        let part = dir.path().join(format!("{}.part", hex(&Sha256::digest(&url))));
        fs::write(&part, "old bytes, longer than the new file").unwrap();
        fs::write(part.with_extension("etag"), "\"v1\"").unwrap();
        let file = fetch_in(dir.path(), &url, Some(SUM), &Net::default(), &Arc::default()).unwrap();
        assert_eq!(text(file), "hello world");
        assert!(server.join().unwrap()[0].contains("if-range: \"v1\""));
    }

    #[test]
    fn refuses_a_wrong_sum_a_missing_file_and_a_second_download() {
        let dir = tempfile::tempdir().unwrap();
        let fetch = |url: &str| fetch_in(dir.path(), url, Some(SUM), &Net::default(), &Arc::default());
        let (url, _server) = serve(vec![answer("200 OK", "", 5, "hello"), answer("404 Not Found", "", 0, "")]);
        assert!(fetch(&url).unwrap_err().to_string().contains("SHA-256"));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0, "the bad file is gone");
        assert!(fetch(&url).unwrap_err().to_string().contains("404"));

        let part = dir.path().join(format!("{}.part", hex(&Sha256::digest(&url))));
        let other = fs::File::create(part).unwrap();
        other.lock().unwrap();
        assert!(fetch(&url).unwrap_err().to_string().contains("already"));
    }
}
