//! Requests and answers over HTTP, between a client and the service of a host.

mod support;

use std::{
    convert::Infallible,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::Duration,
};

use axum::{
    Extension, Router,
    body::{Body as AxumBody, Bytes},
    extract::DefaultBodyLimit,
    http::{HeaderMap, Method, Uri},
    routing::{any, get, post},
};
use http_body_util::{BodyExt, channel::Channel};
use hyper::body::Frame;
use support::paired;
use tokio::{sync::Notify, time::timeout};
use xshell_link_core::{
    Body, Client, Device, StreamError,
    http::{Request, Response, StatusCode},
    iroh::{EndpointId, SecretKey},
};

const SOON: Duration = Duration::from_secs(5);

fn get_request(path: &str) -> Request<String> {
    Request::get(path).body(String::new()).unwrap()
}

async fn fetch(client: &Client, host: EndpointId, path: &str) -> Response<Body> {
    client.fetch(host, get_request(path)).await.unwrap()
}

async fn text(answer: Response<Body>) -> String {
    let bytes = answer.into_body().bytes().await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// Says that it was dropped.
struct TellsDrop(Arc<Notify>);

impl Drop for TellsDrop {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}

/// A body that brings one piece, then nothing, and doesn't end.
struct Endless(Option<&'static str>, #[allow(dead_code)] TellsDrop);

impl axum::body::HttpBody for Endless {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match self.0.take() {
            Some(piece) => Poll::Ready(Some(Ok(Frame::data(piece.into())))),
            None => Poll::Pending,
        }
    }
}

#[tokio::test]
async fn a_request_arrives_whole_with_the_device_that_sent_it() {
    let (host, phone, _folders) = paired().await;
    let tell = async |method: Method,
                      uri: Uri,
                      headers: HeaderMap,
                      Extension(device): Extension<Device>,
                      body: String| {
        let kind = headers["x-kind"].to_str().unwrap().to_owned();
        let answer = format!("{method} {uri} {kind} {body} {}", device.name);
        (StatusCode::CREATED, [("x-answer", "yes")], answer)
    };
    host.serve(Router::new().route("/tasks/{id}", any(tell)));

    let request = Request::put("https://ignored.example/tasks/7?full=1")
        .header("x-kind", "note")
        .body("hello".to_owned())
        .unwrap();
    let answer = phone.fetch(host.id(), request).await.unwrap();

    assert_eq!(answer.status(), StatusCode::CREATED);
    assert_eq!(answer.headers()["x-answer"], "yes");
    assert_eq!(
        text(answer).await,
        "PUT /tasks/7?full=1 note hello Aning's phone"
    );
    host.rename(phone.id(), "Phone").await.unwrap();
    let request = Request::get("/tasks/7").header("x-kind", "note");
    let request = request.body(String::new()).unwrap();
    let answer = phone.fetch(host.id(), request).await.unwrap();
    assert_eq!(text(answer).await, "GET /tasks/7 note  Phone");
}

#[tokio::test]
async fn a_host_that_serves_nothing_yet_says_so() {
    let (host, phone, _folders) = paired().await;

    let before = fetch(&phone, host.id(), "/").await;
    host.serve(Router::new().route("/", get(async || "here")));
    let after = fetch(&phone, host.id(), "/").await;
    let elsewhere = fetch(&phone, host.id(), "/other").await;

    assert_eq!(before.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(text(after).await, "here");
    assert_eq!(elsewhere.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_answer_comes_piece_by_piece_while_others_are_answered() {
    let (host, phone, _folders) = paired().await;
    let (more, body) = Channel::<Bytes, Infallible>::new(1);
    let body = Arc::new(Mutex::new(Some(body)));
    let stream = async move || AxumBody::new(body.lock().unwrap().take().unwrap());
    let app = Router::new()
        .route("/stream", get(stream))
        .route("/", get(async || "at once"));
    host.serve(app);

    let mut more = more;
    more.send_data("one".into()).await.unwrap();
    let mut answer = fetch(&phone, host.id(), "/stream").await.into_body();
    assert_eq!(answer.chunk().await.unwrap().unwrap(), "one");
    assert_eq!(text(fetch(&phone, host.id(), "/").await).await, "at once");
    more.send_data("two".into()).await.unwrap();
    assert_eq!(answer.chunk().await.unwrap().unwrap(), "two");
    drop(more);
    assert_eq!(answer.chunk().await.unwrap(), None);
}

#[tokio::test]
async fn a_request_can_be_sent_piece_by_piece_and_be_large() {
    let (host, phone, _folders) = paired().await;
    let measure = async |body: Bytes| body.len().to_string();
    let app = Router::new().route("/", post(measure));
    host.serve(app.layer(DefaultBodyLimit::disable()));

    let (mut more, body) = Channel::<Bytes, Infallible>::new(1);
    let sending = async move {
        for _ in 0..64 {
            more.send_data(vec![0; 256 * 1024].into()).await.unwrap();
        }
    };
    let request = Request::post("/").body(body).unwrap();
    let (answer, ()) = tokio::join!(phone.fetch(host.id(), request), sending);

    assert_eq!(text(answer.unwrap()).await, (16 * 1024 * 1024).to_string());
}

#[tokio::test]
async fn an_answer_that_comes_before_the_request_was_read_counts() {
    let (host, phone, _folders) = paired().await;
    let refuse = async || (StatusCode::PAYLOAD_TOO_LARGE, "too long");
    host.serve(Router::new().route("/", post(refuse)));

    for _ in 0..20 {
        let request = Request::post("/").body("a".repeat(8 * 1024 * 1024));
        let answer = phone.fetch(host.id(), request.unwrap()).await.unwrap();
        assert_eq!(answer.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(text(answer).await, "too long");
    }
}

#[tokio::test]
async fn the_host_lets_go_of_what_the_device_gives_up() {
    let (host, phone, _folders) = paired().await;
    let dropped = Arc::new(Notify::new());
    let of_body = Arc::clone(&dropped);
    let of_handler = Arc::clone(&dropped);
    let begun = Arc::new(Notify::new());
    let beginning = Arc::clone(&begun);
    let app = Router::new()
        .route(
            "/stream",
            get(async move || AxumBody::new(Endless(Some("one"), TellsDrop(of_body)))),
        )
        .route(
            "/slow",
            get(async move || {
                let _tells = TellsDrop(of_handler);
                beginning.notify_one();
                std::future::pending::<()>().await;
            }),
        );
    host.serve(app);

    let mut answer = fetch(&phone, host.id(), "/stream").await.into_body();
    assert_eq!(answer.chunk().await.unwrap().unwrap(), "one");
    drop(answer);
    timeout(SOON, dropped.notified()).await.expect("the body");

    tokio::select! {
        _ = phone.fetch(host.id(), get_request("/slow")) => panic!("it never answers"),
        () = begun.notified() => {}
    }
    timeout(SOON, dropped.notified())
        .await
        .expect("the handler");

    let answer = fetch(&phone, host.id(), "/stream").await;
    phone.stop().await;
    timeout(SOON, dropped.notified())
        .await
        .expect("the body of a device that is gone");
    drop(answer);
}

#[tokio::test]
async fn a_request_says_why_it_has_no_answer() {
    let (host, phone, _folders) = paired().await;
    let endless = async || AxumBody::new(Endless(Some("one"), TellsDrop(Arc::default())));
    let (mut more, body) = Channel::<Bytes, &str>::new(1);
    let body = Arc::new(Mutex::new(Some(body)));
    let breaks = async move || AxumBody::new(body.lock().unwrap().take().unwrap());
    let app = Router::new()
        .route("/endless", get(endless))
        .route("/breaks", get(breaks));
    host.serve(app);

    let stranger = SecretKey::generate().public();
    assert!(matches!(
        phone.fetch(stranger, get_request("/")).await,
        Err(StreamError::UnknownHost(id)) if id == stranger
    ));

    more.send_data("one".into()).await.unwrap();
    let mut answer = fetch(&phone, host.id(), "/breaks").await.into_body();
    assert_eq!(answer.chunk().await.unwrap().unwrap(), "one");
    more.abort("no more");
    let error = answer.bytes().await.unwrap_err();
    assert!(matches!(error, StreamError::Interrupted(_)), "{error:?}");

    let answer = fetch(&phone, host.id(), "/endless").await;
    host.revoke(phone.id()).await.unwrap();
    let error = answer.into_body().collect().await.unwrap_err();
    assert!(matches!(error, StreamError::NotPaired), "{error:?}");
    let error = phone.fetch(host.id(), get_request("/")).await.unwrap_err();
    assert!(matches!(error, StreamError::NotPaired), "{error:?}");
}
