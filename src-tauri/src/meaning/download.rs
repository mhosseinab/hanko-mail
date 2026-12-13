//! Fetches a model's files from huggingface.co, and lets nothing else through.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::redirect::Policy;
use sha2::{Digest, Sha256};

use super::models::{File, Model};
use crate::error::{Error, Result};

/// How the app names itself to the server. Nothing in it is about the user.
const CLIENT: &str = "HankoMail";

/// Why a download ended when another attempt does not help by itself.
pub(super) const DAMAGED: &str = "The downloaded file was damaged, so it was deleted.";
pub(super) const NOT_SAVED: &str = "The model could not be saved. Is the disk full?";

/// Whether `fetch` has finished for this model: a file has its final name only once it was checked.
pub(super) fn downloaded(model: &Model, root: &Path) -> bool {
    let folder = model.folder(root);
    [&model.model, &model.tokenizer].iter().all(|file| file.within(&folder).exists())
}

/// Delete the files of a model that are no longer what was downloaded. True when there was one.
pub(super) fn delete_damaged(model: &Model, root: &Path) -> Result<bool> {
    let mut found = false;
    for file in [&model.model, &model.tokenizer] {
        let path = file.within(&model.folder(root));
        let mut hash = Sha256::new();
        std::io::copy(&mut std::fs::File::open(&path)?, &mut hash)?;
        if format!("{:x}", hash.finalize()) != file.sha256 {
            std::fs::remove_file(&path)?;
            found = true;
        }
    }
    Ok(found)
}

/// Download what is missing of a model, into its folder under `root`. `progress` is told the bytes
/// there are and the bytes there will be. To cancel, drop the future: what has arrived is kept under
/// a temporary name, and the next call goes on from there.
pub(super) async fn fetch(client: &reqwest::Client, model: &Model, root: &Path, progress: impl Fn(u64, u64)) -> Result<()> {
    let folder = model.folder(root);
    make_private(root).map_err(not_saved)?;
    make_private(&folder).map_err(not_saved)?;
    let mut before = 0;
    for file in [&model.model, &model.tokenizer] {
        let target = file.within(&folder);
        if !target.exists() {
            let url = format!("https://huggingface.co/{}/resolve/{}/{}", model.repository, model.revision, file.path);
            fetch_file(client, &url, file, &target, |there| progress(before + there, model.size())).await?;
        }
        before += file.size;
    }
    progress(before, model.size());
    Ok(())
}

/// One file, under a temporary name until its SHA-256 is found to be the right one.
async fn fetch_file(
    client: &reqwest::Client,
    url: &str,
    file: &File,
    target: &Path,
    progress: impl Fn(u64),
) -> Result<()> {
    let part = PathBuf::from(format!("{}.part", target.display()));
    let (mut out, mut hash, mut there) = open_part(part.clone()).await.map_err(|_| NOT_SAVED)?;
    progress(there);
    if there < file.size {
        let mut request = client.get(url);
        if there > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={there}-"));
        }
        let mut response = request.send().await?;
        if !response.status().is_success() {
            if there == 0 {
                std::fs::remove_file(&part)?;
            }
            return Err(format!("The download was answered with {}.", response.status()).into());
        }
        if there > 0 && response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            // It sends the whole file again.
            out = private_file(&part, true)?;
            (hash, there) = (Sha256::new(), 0);
        }
        while let Some(bytes) = response.chunk().await? {
            there += bytes.len() as u64;
            if there > file.size {
                break;
            }
            out.write_all(&bytes).map_err(not_saved)?;
            hash.update(&bytes);
            progress(there);
        }
    }
    if there != file.size || format!("{:x}", hash.finalize()) != file.sha256 {
        drop(out);
        std::fs::remove_file(&part)?;
        return Err(DAMAGED.into());
    }
    // On the disk before it gets its name, which says that it was checked.
    out.sync_all().map_err(not_saved)?;
    drop(out);
    std::fs::rename(&part, target).map_err(not_saved)?;
    Ok(())
}

fn not_saved(_: std::io::Error) -> Error {
    Error(NOT_SAVED.into())
}

/// What an earlier download left, open to be added to, with its hash so far and its size.
async fn open_part(part: PathBuf) -> Result<(std::fs::File, Sha256, u64)> {
    // Half a gigabyte takes a second to read.
    tokio::task::spawn_blocking(move || {
        let mut file = private_file(&part, false)?;
        let mut hash = Sha256::new();
        let there = std::io::copy(&mut file, &mut hash)?;
        Ok((file, hash, there))
    })
    .await?
}

fn private_file(path: &Path, empty: bool) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(empty);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

/// The folder, readable by the user only. (On Windows the app's data folder already is.)
fn make_private(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    #[cfg(unix)]
    std::fs::set_permissions(folder, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(())
}

/// The client the app downloads with.
pub(super) fn app_client() -> Result<reqwest::Client> {
    Ok(client(CLIENT).build()?)
}

fn client(name: &str) -> reqwest::ClientBuilder {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .user_agent(name)
        .referer(false)
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(30))
        // Hugging Face answers with the address of the server that has the file.
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() > 5 || !allowed(attempt.url()) {
                attempt.error("The download was sent to another server than Hugging Face's.")
            } else {
                attempt.follow()
            }
        }))
}

/// Hugging Face, and the servers it keeps its files on.
fn allowed(url: &reqwest::Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    url.scheme() == "https" && url.port().is_none() && (host == "huggingface.co" || host.ends_with(".hf.co"))
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::RefCell;
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio_rustls::rustls::{self, pki_types::PrivatePkcs8KeyDer};

    use super::*;
    use crate::meaning::models::MODELS;

    const MODEL: &[u8] = b"made-up model bytes, twenty-nine+";
    const TOKENIZER: &[u8] = b"{}";

    /// A model whose files are the two texts above.
    fn made_up() -> Model {
        let file = |path, bytes: &[u8]| File {
            path,
            size: bytes.len() as u64,
            sha256: Box::leak(format!("{:x}", Sha256::digest(bytes)).into_boxed_str()),
        };
        Model { model: file("onnx/model.onnx", MODEL), tokenizer: file("tokenizer.json", TOKENIZER), ..MODELS[1] }
    }

    pub(in crate::meaning) fn folder(name: &str) -> PathBuf {
        // Tests run side by side, and some share a name.
        static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let number = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("embed-{}-{number}-{name}", std::process::id())).join("models");
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    /// What is in the model's folder, by name.
    fn files(model: &Model, root: &Path) -> Vec<String> {
        let Ok(list) = std::fs::read_dir(model.folder(root)) else { return Vec::new() };
        let mut names: Vec<String> = list.map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    /// A server that answers as huggingface.co and every other name in `hosts`, over TLS, and a client
    /// that finds it there. `answer` gets each request's head and returns the raw response; the
    /// connection then closes. Returned with them: the heads, in order.
    pub(in crate::meaning) async fn server(answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> (reqwest::Client, Arc<Mutex<Vec<String>>>) {
        let hosts = ["huggingface.co", "us.aws.cdn.hf.co", "elsewhere.example"];
        let client = client("test");
        let cert = rcgen::generate_simple_self_signed(hosts.map(String::from)).unwrap();
        let key = PrivatePkcs8KeyDer::from(cert.key_pair.serialize_der());
        let config = rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![cert.cert.der().clone()], key.into())
            .unwrap();
        let tls = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let heads = Arc::new(Mutex::new(Vec::new()));
        let seen = heads.clone();
        tokio::spawn(async move {
            loop {
                let (tcp, _) = listener.accept().await.unwrap();
                let Ok(mut stream) = tls.accept(tcp).await else { continue };
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(stream.read_u8().await.unwrap());
                }
                let head = String::from_utf8(head).unwrap().to_lowercase();
                seen.lock().unwrap().push(head.clone());
                let _ = stream.write_all(&answer(&head)).await;
                let _ = stream.shutdown().await;
            }
        });
        let root = reqwest::Certificate::from_der(cert.cert.der()).unwrap();
        let mut client = client.tls_certs_only([root]);
        for host in hosts {
            client = client.resolve(host, address);
        }
        (client.build().unwrap(), heads)
    }

    pub(in crate::meaning) fn reply(status: &str, body: &[u8]) -> Vec<u8> {
        let head = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
        [head.as_bytes(), body].concat()
    }

    fn redirect(to: &str) -> Vec<u8> {
        format!("HTTP/1.1 302 Found\r\nlocation: {to}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").into_bytes()
    }

    fn asked_for(head: &str) -> &'static [u8] {
        if head.contains("tokenizer.json") { TOKENIZER } else { MODEL }
    }

    #[tokio::test]
    async fn a_model_is_downloaded_checked_and_private_to_the_user() {
        let (client, heads) = server(|head| {
            if head.contains("host: huggingface.co") {
                return redirect(&format!("https://us.aws.cdn.hf.co/{}", head.split(' ').nth(1).unwrap()));
            }
            reply("200 OK", asked_for(head))
        })
        .await;
        let (model, root) = (made_up(), folder("whole"));
        let steps = RefCell::new(Vec::new());
        assert!(!downloaded(&model, &root));
        fetch(&client, &model, &root, |done, all| steps.borrow_mut().push((done, all))).await.unwrap();
        assert!(downloaded(&model, &root));
        assert_eq!(files(&model, &root), ["model.onnx", "tokenizer.json"]);
        assert_eq!(std::fs::read(model.model.within(&model.folder(&root))).unwrap(), MODEL);
        let steps = steps.into_inner();
        assert!(steps.is_sorted());
        assert_eq!(*steps.last().unwrap(), (model.size(), model.size()));
        {
            let heads = heads.lock().unwrap();
            let path = format!("get /{}/resolve/{}/onnx/model.onnx ", model.repository, model.revision);
            assert!(heads.iter().any(|h| h.starts_with(&path)), "{heads:?}");
            for line in heads.iter().flat_map(|h| h.lines().skip(1)).filter(|l| !l.is_empty()) {
                let name = line.split(':').next().unwrap();
                assert!(["host", "accept", "user-agent"].contains(&name), "{line}");
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            let own = model.folder(&root);
            assert_eq!((mode(&root), mode(&own), mode(&own.join("model.onnx"))), (0o700, 0o700, 0o600));
        }
        // What is there is not asked for again.
        let before = heads.lock().unwrap().len();
        fetch(&client, &model, &root, |_, _| ()).await.unwrap();
        assert_eq!(heads.lock().unwrap().len(), before);
    }

    #[tokio::test]
    async fn a_file_with_another_content_is_deleted() {
        for body in [&b"Made-up model bytes, twenty-nine+"[..], b"made-up model bytes, twenty-nine+ and more"] {
            let (client, _) = server(move |_| reply("200 OK", body)).await;
            let (model, root) = (made_up(), folder("wrong"));
            assert!(fetch(&client, &model, &root, |_, _| ()).await.is_err());
            assert!(files(&model, &root).is_empty(), "{:?}", files(&model, &root));
            assert!(!downloaded(&model, &root));
        }
    }

    #[tokio::test]
    async fn a_download_that_broke_off_goes_on_where_it_was() {
        let (client, heads) = server(|head| {
            if head.contains("range: bytes=7-") {
                return reply("206 Partial Content", &MODEL[7..]);
            }
            if head.contains("tokenizer.json") {
                return reply("200 OK", TOKENIZER);
            }
            // Says it sends everything, then closes after 7 bytes.
            let mut whole = reply("200 OK", MODEL);
            whole.truncate(whole.len() - MODEL.len() + 7);
            whole
        })
        .await;
        let (model, root) = (made_up(), folder("resumed"));
        assert!(fetch(&client, &model, &root, |_, _| ()).await.is_err());
        assert!(!downloaded(&model, &root));
        assert_eq!(files(&model, &root), ["model.onnx.part"]);
        let first = std::cell::Cell::new(None);
        fetch(&client, &model, &root, |done, _| first.set(first.get().or(Some(done)))).await.unwrap();
        assert!(downloaded(&model, &root));
        assert_eq!(first.get(), Some(7));
        assert_eq!(std::fs::read(model.model.within(&model.folder(&root))).unwrap(), MODEL);
        assert!(heads.lock().unwrap()[1].contains("range: bytes=7-"));
    }

    #[tokio::test]
    async fn a_server_that_starts_over_is_followed() {
        let (client, _) = server(|head| reply("200 OK", asked_for(head))).await;
        let (model, root) = (made_up(), folder("over"));
        let own = model.folder(&root);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("model.onnx.part"), &MODEL[..7]).unwrap();
        fetch(&client, &model, &root, |_, _| ()).await.unwrap();
        assert_eq!(std::fs::read(own.join("model.onnx")).unwrap(), MODEL);
    }

    #[tokio::test]
    async fn a_spoilt_beginning_is_not_kept() {
        let (client, _) = server(|head| {
            if head.contains("range:") { reply("206 Partial Content", &MODEL[7..]) } else { reply("200 OK", asked_for(head)) }
        })
        .await;
        let (model, root) = (made_up(), folder("spoilt"));
        let own = model.folder(&root);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("model.onnx.part"), b"MADE-UP").unwrap();
        assert!(fetch(&client, &model, &root, |_, _| ()).await.is_err());
        assert!(files(&model, &root).is_empty());
        fetch(&client, &model, &root, |_, _| ()).await.unwrap();
        assert!(downloaded(&model, &root));
    }

    #[tokio::test]
    async fn cancelled_it_stops_and_keeps_what_it_has() {
        let (client, _) = server(|head| reply("200 OK", asked_for(head))).await;
        let (model, root) = (made_up(), folder("cancelled"));
        let begun = tokio::sync::Notify::new();
        tokio::select! {
            biased;
            _ = begun.notified() => (),
            _ = fetch(&client, &model, &root, |done, _| if done > 0 { begun.notify_one() }) => panic!("not cancelled"),
        }
        assert!(!downloaded(&model, &root));
        fetch(&client, &model, &root, |_, _| ()).await.unwrap();
        assert!(downloaded(&model, &root));
    }

    #[tokio::test]
    async fn a_redirect_elsewhere_is_not_followed() {
        for to in ["https://elsewhere.example/x", "http://us.aws.cdn.hf.co/x", "https://huggingface.co:8443/x"] {
            let (client, heads) = server(move |_| redirect(to)).await;
            let (model, root) = (made_up(), folder("redirected"));
            assert!(fetch(&client, &model, &root, |_, _| ()).await.is_err());
            assert_eq!(heads.lock().unwrap().len(), 1, "{to}");
            assert!(!downloaded(&model, &root));
        }
        let (client, heads) = server(|_| redirect("https://huggingface.co/round")).await;
        assert!(fetch(&client, &made_up(), &folder("round"), |_, _| ()).await.is_err());
        assert!(heads.lock().unwrap().len() < 10);
    }

    #[tokio::test]
    async fn a_refusal_is_an_error_and_leaves_nothing() {
        let (client, _) = server(|_| reply("404 Not Found", b"no")).await;
        let (model, root) = (made_up(), folder("refused"));
        let error = fetch(&client, &model, &root, |_, _| ()).await.unwrap_err();
        assert!(error.0.contains("404"), "{}", error.0);
        assert!(files(&model, &root).is_empty());
    }

    #[tokio::test]
    async fn a_server_that_is_busy_costs_nothing_already_there() {
        let (client, _) = server(|_| reply("503 Service Unavailable", b"later")).await;
        let (model, root) = (made_up(), folder("busy"));
        let own = model.folder(&root);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("model.onnx.part"), &MODEL[..7]).unwrap();
        assert!(fetch(&client, &model, &root, |_, _| ()).await.is_err());
        assert_eq!(std::fs::read(own.join("model.onnx.part")).unwrap(), &MODEL[..7]);
    }

    #[test]
    fn only_hugging_face_is_allowed() {
        let ok = |url: &str| allowed(&reqwest::Url::parse(url).unwrap());
        assert!(ok("https://huggingface.co/a"));
        assert!(ok("https://us.aws.cdn.hf.co/a"));
        for bad in [
            "http://huggingface.co/a",
            "https://huggingface.co.example/a",
            "https://nothuggingface.co/a",
            "https://www.huggingface.co/a",
            "https://nothf.co/a",
            "https://hf.co.example/a",
            "https://hf.co@elsewhere.example/a",
            "https://127.0.0.1/a",
            "https://cdn.hf.co:444/a",
        ] {
            assert!(!ok(bad), "{bad}");
        }
    }
}
