use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use super::ApiClient;

// 本番データを触らず、HTTPの経路・認証・ページ送りを一緒に検証する。
pub(crate) fn server(
    replies: Vec<(&'static str, String)>,
) -> (ApiClient, thread::JoinHandle<Vec<String>>) {
    server_bytes(
        replies
            .into_iter()
            .map(|(headers, body)| (headers, body.into_bytes()))
            .collect(),
    )
}

pub(crate) fn server_bytes(
    replies: Vec<(&'static str, Vec<u8>)>,
) -> (ApiClient, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task = thread::spawn(move || {
        let mut requests = Vec::new();
        for (headers, body) in replies {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let count = stream.read(&mut buffer).unwrap();
                assert!(count > 0, "request ended early");
                bytes.extend_from_slice(&buffer[..count]);
                if let Some(end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
                    let header = String::from_utf8_lossy(&bytes[..end]);
                    let length = header
                        .lines()
                        .find_map(|line| {
                            line.to_lowercase()
                                .strip_prefix("content-length: ")
                                .and_then(|s| s.parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if bytes.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            requests.push(String::from_utf8(bytes).unwrap());
            write!(
                stream,
                "HTTP/1.1 {headers}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(&body).unwrap();
        }
        requests
    });
    (
        ApiClient::new("test-token", &url)
            .unwrap()
            .with_org_id(Some("test-org".to_string())),
        task,
    )
}

/// 今の組織（test-org）と別の組織を path に入れて送った要求が、期待どおりの順の「メソッド path」で、
/// X-Organization-ID が path の組織になっていて、今の組織が残っていないことを確かめる。
/// `expected` は (メソッド, `/api/v2/organizations/{org}/` の後ろの path) の並び（クエリは含めない）。
pub(crate) fn assert_requests_use_path_organization(
    requests: &[String],
    org_id: &str,
    expected: &[(&str, &str)],
) {
    let actual: Vec<String> = requests
        .iter()
        .map(|request| {
            let mut parts = request.lines().next().unwrap().split(' ');
            let method = parts.next().unwrap();
            let path = parts.next().unwrap().split('?').next().unwrap();
            format!("{method} {path}")
        })
        .collect();
    let wanted: Vec<String> = expected
        .iter()
        .map(|(method, rest)| format!("{method} /api/v2/organizations/{org_id}/{rest}"))
        .collect();
    assert_eq!(actual, wanted);
    let header = format!("x-organization-id: {org_id}");
    for request in requests {
        let request_line = request.lines().next().unwrap();
        assert!(
            request.contains(&header),
            "header must match path: {request_line}"
        );
        assert!(
            !request.contains("x-organization-id: test-org"),
            "current organization leaked into the header: {request_line}"
        );
    }
}
