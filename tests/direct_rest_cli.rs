use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Output};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use serde_json::{Value, json};

const ID: &str = "11111111-2222-4333-8444-555555555555";

struct Fixture {
    url: String,
    cache: std::path::PathBuf,
    requests: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    server: Option<std::thread::JoinHandle<()>>,
}

impl Fixture {
    fn new(replies: Vec<(&'static str, Value)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = requests.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let finished = stop.clone();
        let server = std::thread::spawn(move || {
            let mut replies = VecDeque::from(replies);
            while !finished.load(Ordering::SeqCst) {
                let (mut socket, _) = match listener.accept() {
                    Ok(socket) => socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    Err(error) => panic!("{error}"),
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut bytes = Vec::new();
                loop {
                    let mut buffer = [0; 4096];
                    let count = socket.read(&mut buffer).unwrap();
                    assert!(count > 0);
                    bytes.extend_from_slice(&buffer[..count]);
                    if let Some(end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&bytes[..end]).to_ascii_lowercase();
                        let length = headers
                            .lines()
                            .find_map(|line| line.strip_prefix("content-length: "))
                            .map_or(0, |value| value.parse::<usize>().unwrap());
                        if bytes.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                recorded
                    .lock()
                    .unwrap()
                    .push(String::from_utf8(bytes).unwrap());
                let (status, body) = replies
                    .pop_front()
                    .unwrap_or(("500 Unexpected request", json!({})));
                let body = body.to_string();
                write!(socket, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        Self {
            url,
            requests,
            stop,
            server: Some(server),
            cache: std::env::temp_dir().join(format!("addness-rest-{}", uuid::Uuid::new_v4())),
        }
    }

    fn run(&self, token: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_addness"))
            .args(args)
            .arg("--json")
            .env("ADDNESS_API_TOKEN", token)
            .env("ADDNESS_API_URL", &self.url)
            .env("ADDNESS_ORG_ID", ID)
            .env("ADDNESS_CACHE_DIR", &self.cache)
            .output()
            .unwrap()
    }

    fn paths(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| request.lines().next().unwrap().to_string())
            .collect()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let result = self.server.take().unwrap().join();
        if !std::thread::panicking() {
            result.unwrap();
        }
        let _ = std::fs::remove_dir_all(&self.cache);
    }
}

#[test]
fn native_reads_make_one_rest_request_each_and_preserve_full_json_and_cursors() {
    let detail = json!({"data":{"id":ID,"body":"長".repeat(12_000),"version":"v1"}});
    let rows = json!({"data":{"rows":[{"name":"日本語"}],"nextCursor":"opaque+/="}});
    let fixture = Fixture::new(vec![
        ("200 OK", detail.clone()),
        ("200 OK", rows.clone()),
        ("200 OK", json!({"total":101,"items":[{"id":ID}]})),
        ("200 OK", json!({"data":{"list":{"id":ID}}})),
        ("200 OK", json!({"data":{"lists":[]}})),
    ]);
    let output = fixture.run("test-token", &["goal", "detail", ID]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        detail
    );
    let output = fixture.run(
        "test-token",
        &["crm", "rows", ID, "--cursor", "opaque+/=", "--limit", "20"],
    );
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        rows
    );
    assert!(
        fixture
            .run(
                "test-token",
                &[
                    "member",
                    "objectives",
                    ID,
                    "--offset",
                    "100",
                    "--limit",
                    "20",
                    "--org",
                    ID
                ]
            )
            .status
            .success()
    );
    assert!(
        fixture
            .run("test-token", &["crm", "get", ID])
            .status
            .success()
    );
    assert!(
        fixture
            .run(
                "test-token",
                &[
                    "crm",
                    "list",
                    "--query",
                    "商談 & X",
                    "--folder-path",
                    "",
                    "--org",
                    ID
                ]
            )
            .status
            .success()
    );
    assert_eq!(
        fixture.paths(),
        vec![
            format!("GET /api/v2/objectives/{ID}?include_version=true HTTP/1.1"),
            format!(
                "GET /api/v2/crm/lists/{ID}/rows?limit=20&filter=all&cursor=opaque%2B%2F%3D HTTP/1.1"
            ),
            format!(
                "GET /api/v2/members/{ID}/objectives?limit=20&offset=100&include_completed=false&include_counts=false HTTP/1.1"
            ),
            format!("GET /api/v2/crm/lists/{ID} HTTP/1.1"),
            "GET /api/v2/crm/lists?limit=50&q=%E5%95%86%E8%AB%87+%26+X&folder_path= HTTP/1.1"
                .to_string(),
        ]
    );
    assert!(
        fixture
            .requests
            .lock()
            .unwrap()
            .iter()
            .all(|request| request.contains(&format!("x-organization-id: {ID}")))
    );
}

#[test]
fn quick_memo_list_preserves_status_and_cursor_with_one_scoped_rest_request() {
    let page = json!({
        "items": [{"id": ID, "content": "日本語のメモ", "status": "ready", "revision": 2,
                   "recommendations": [{"goal_id": ID}]}],
        "next_cursor": "next+/="
    });
    let fixture = Fixture::new(vec![("200 OK", json!({"data": page.clone()}))]);
    let organization = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    let output = fixture.run(
        "test-token",
        &[
            "quick-memo",
            "list",
            "--cursor",
            "opaque+/=",
            "--limit",
            "5",
            "--org",
            organization,
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        page
    );
    assert_eq!(
        fixture.paths(),
        vec!["GET /api/v2/quick-memos?limit=5&cursor=opaque%2B%2F%3D HTTP/1.1"]
    );
    assert!(
        fixture.requests.lock().unwrap()[0].contains(&format!("x-organization-id: {organization}"))
    );
}

#[test]
fn org_root_reads_use_v2_routes_with_the_argument_organization_header() {
    // 既定の組織（ADDNESS_ORG_ID）と違う組織を引数で渡し、その組織が URL とヘッダーの両方に載ることを確かめる。
    const OTHER: &str = "99999999-8888-4777-8666-555555555555";
    let root = json!({"data":{"id":ID,"title":"起点"},"message":"success"});
    let owner = json!({"data":{"id":ID,"name":"責任者"},"message":"success"});
    let fixture = Fixture::new(vec![("200 OK", root.clone()), ("200 OK", owner.clone())]);
    for (args, reply) in [
        (["org", "accessible-root", OTHER], &root),
        (["org", "root-owner", OTHER], &owner),
    ] {
        let output = fixture.run("test-token", &args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stdout).unwrap(),
            reply["data"]
        );
    }
    assert_eq!(
        fixture.paths(),
        vec![
            format!("GET /api/v2/organizations/{OTHER}/accessible-root HTTP/1.1"),
            format!("GET /api/v2/organizations/{OTHER}/root-owner HTTP/1.1"),
        ]
    );
    for request in fixture.requests.lock().unwrap().iter() {
        assert!(request.contains(&format!("x-organization-id: {OTHER}")));
        assert!(request.contains("authorization: Bearer test-token"));
    }
}

#[test]
fn activity_reads_use_v2_routes_with_the_flag_organization_header() {
    // 既定の組織（ADDNESS_ORG_ID）と違う組織を --org で渡し、その組織が URL とヘッダーの両方に載ることを確かめる。
    // --member を省いた list は、自分のメンバーを探す要求も同じ組織のヘッダーで送る。
    const OTHER: &str = "99999999-8888-4777-8666-555555555555";
    let members = json!({"data":{"members":[{"id":ID,"name":"自分","isCurrentUser":true}]},"message":"success"});
    let list = json!({"data":{"items":[],"hasMore":false},"message":"success"});
    let summary = json!({"data":{"totalCount":0,"countByCategory":{},"mostActiveMembers":[]},"message":"success"});
    let goal_summary =
        json!({"data":{"members":[],"createdTotal":0,"completedTotal":0},"message":"success"});
    let fixture = Fixture::new(vec![
        ("200 OK", members),
        ("200 OK", list.clone()),
        ("200 OK", list),
        ("200 OK", summary),
        ("200 OK", goal_summary),
    ]);
    for args in [
        vec!["activity", "list", "--org", OTHER],
        vec!["activity", "goal", ID, "--org", OTHER],
        vec!["activity", "summary", "--org", OTHER],
        vec!["activity", "goal-summary", ID, "--org", OTHER],
    ] {
        let output = fixture.run("test-token", &args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert_eq!(
        fixture.paths(),
        vec![
            format!("GET /api/v2/organizations/{OTHER}/members?pageSize=100 HTTP/1.1"),
            format!(
                "GET /api/v2/organizations/{OTHER}/activity-logs/by-member?member_id={ID} HTTP/1.1"
            ),
            format!("GET /api/v2/organizations/{OTHER}/activity-logs/objectives/{ID} HTTP/1.1"),
            format!("GET /api/v2/organizations/{OTHER}/activity-logs/summary HTTP/1.1"),
            format!(
                "GET /api/v2/organizations/{OTHER}/activity-logs/objectives/{ID}/summary HTTP/1.1"
            ),
        ]
    );
    for request in fixture.requests.lock().unwrap().iter() {
        assert!(request.contains(&format!("x-organization-id: {OTHER}")));
        assert!(request.contains("authorization: Bearer test-token"));
    }
}

#[test]
fn activity_reads_without_org_flag_use_the_default_organization() {
    let summary = json!({"data":{"totalCount":0,"countByCategory":{},"mostActiveMembers":[]},"message":"success"});
    let fixture = Fixture::new(vec![("200 OK", summary)]);
    let output = fixture.run("test-token", &["activity", "summary"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fixture.paths(),
        vec![format!(
            "GET /api/v2/organizations/{ID}/activity-logs/summary HTTP/1.1"
        )]
    );
    let requests = fixture.requests.lock().unwrap();
    assert!(requests[0].contains(&format!("x-organization-id: {ID}")));
}

#[test]
fn a_429_blocks_later_processes_before_network_but_not_other_api_keys() {
    let fixture = Fixture::new(vec![
        (
            "429 Too Many Requests\r\nRetry-After: 120",
            json!({"error":"rate limited"}),
        ),
        ("200 OK", json!({"data":{"id":ID}})),
    ]);
    let first = fixture.run("limited-token", &["crm", "get", ID]);
    assert!(!first.status.success());
    assert!(String::from_utf8_lossy(&first.stderr).contains("120s"));
    for _ in 0..3 {
        let next = fixture.run("limited-token", &["goal", "detail", ID]);
        assert!(!next.status.success());
        assert!(String::from_utf8_lossy(&next.stderr).contains("No request was sent"));
    }
    assert_eq!(fixture.paths().len(), 1);
    assert!(
        fixture
            .run("other-token", &["goal", "detail", ID])
            .status
            .success()
    );
    assert_eq!(fixture.paths().len(), 2);
}

#[test]
fn parallel_cli_processes_stop_successful_polling_before_the_server_limits_them() {
    let fixture = Fixture::new(vec![("200 OK", json!({"data":{"id":ID}})); 81]);
    let outputs = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let fixture = &fixture;
                scope.spawn(move || {
                    (0..10)
                        .map(|_| fixture.run("polling-token", &["goal", "detail", ID]))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(
        outputs
            .iter()
            .filter(|output| output.status.success())
            .count(),
        60
    );
    for output in outputs.iter().filter(|output| !output.status.success()) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("Local request budget"), "{stderr}");
        assert!(stderr.contains("No request was sent"), "{stderr}");
    }
    assert_eq!(fixture.paths().len(), 60);
    // コマンドを変えても同じ上限が適用され、別キーは巻き込まない。
    assert!(
        !fixture
            .run("polling-token", &["crm", "get", ID])
            .status
            .success()
    );
    assert_eq!(fixture.paths().len(), 60);
    assert!(
        fixture
            .run("other-token", &["crm", "get", ID])
            .status
            .success()
    );
    assert_eq!(fixture.paths().len(), 61);
}

#[test]
fn cache_failures_stop_the_cli_before_network() {
    let fixture = Fixture::new(vec![]);
    std::fs::write(&fixture.cache, "not a directory").unwrap();
    assert!(
        !fixture
            .run("test-token", &["goal", "detail", ID])
            .status
            .success()
    );
    assert!(fixture.paths().is_empty());
    std::fs::remove_file(&fixture.cache).unwrap();
}

#[test]
fn removed_mcp_and_invalid_native_arguments_fail_without_network() {
    let fixture = Fixture::new(vec![]);
    for args in [
        vec!["mcp", "call", "get_goal"],
        vec!["crm", "get", "bad-id"],
        vec!["crm", "rows", ID, "--limit", "0"],
        vec!["member", "objectives", ID, "--created-after", "yesterday"],
    ] {
        assert!(!fixture.run("test-token", &args).status.success());
    }
    assert!(fixture.paths().is_empty());
}

#[test]
fn attachment_download_keeps_api_credentials_off_the_file_host_and_preserves_existing_files() {
    let body = json!({"attachment":"日本語の添付"});
    let assets = Fixture::new(vec![("200 OK", body.clone())]);
    let api = Fixture::new(vec![(
        "200 OK",
        json!({"data":{"url":format!("{}/image", assets.url)}}),
    )]);
    std::fs::create_dir_all(&api.cache).unwrap();
    let output_path = api.cache.join("image.png");
    let args = [
        "chat",
        "attachment",
        "--room",
        ID,
        "--message",
        ID,
        "--attachment",
        ID,
        "--output",
        output_path.to_str().unwrap(),
    ];
    let output = api.run("private-api-token", &args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read(&output_path).unwrap(),
        body.to_string().as_bytes()
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["bytes"], body.to_string().len());
    assert_eq!(
        api.paths(),
        [format!(
            "GET /api/v2/chat/rooms/{ID}/messages/{ID}/attachments/{ID}/url HTTP/1.1"
        )]
    );
    let asset_request = &assets.requests.lock().unwrap()[0];
    assert!(!asset_request.contains("authorization:"));
    assert!(!asset_request.contains("x-organization-id:"));
    assert!(!api.run("private-api-token", &args).status.success());
    assert_eq!(api.paths().len(), 1);
    assert_eq!(
        std::fs::read(&output_path).unwrap(),
        body.to_string().as_bytes()
    );
}

#[test]
fn attachment_failure_removes_the_incomplete_file() {
    let api = Fixture::new(vec![("404 Not Found", json!({"error":"not found"}))]);
    std::fs::create_dir_all(&api.cache).unwrap();
    let output_path = api.cache.join("image.png");
    let output = api.run(
        "test-token",
        &[
            "chat",
            "attachment",
            "--room",
            ID,
            "--message",
            ID,
            "--attachment",
            ID,
            "--output",
            output_path.to_str().unwrap(),
        ],
    );
    assert!(!output.status.success());
    assert!(!output_path.exists());
}

#[test]
fn direct_chat_delivers_one_matching_answer_without_exposing_credentials() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    for agent in ["dots", "duet"] {
        let fixture = Fixture::new(vec![
            (
                "200 OK",
                json!({"data":{"request":{"request_id":ID,"text":"本人の質問"}}}),
            ),
            ("200 OK", json!({"data":{"request_id":ID}})),
        ]);
        let mut child = Command::new(env!("CARGO_BIN_EXE_addness"))
            .args([
                "chat", "direct", "--agent", agent, "--org", ID, "--native", "--once",
            ])
            .env("ADDNESS_API_TOKEN", "private-addness-key")
            .env("ADDNESS_API_URL", &fixture.url)
            .env("ADDNESS_CACHE_DIR", &fixture.cache)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let mut send = |value: Value| {
            let message = value.to_string();
            stdin
                .write_all(&(message.len() as u32).to_ne_bytes())
                .unwrap();
            stdin.write_all(message.as_bytes()).unwrap();
        };
        let mut read = || {
            let mut size = [0; 4];
            stdout.read_exact(&mut size).unwrap();
            let length = u32::from_ne_bytes(size) as usize;
            assert!(length < 128 * 1024);
            let mut bytes = vec![0; length];
            stdout.read_exact(&mut bytes).unwrap();
            serde_json::from_slice::<Value>(&bytes).unwrap()
        };
        send(json!({"ready":agent}));
        let request = read();
        assert_eq!(request["agent"], agent);
        assert_eq!(request["status"], "request");
        let prompt = request["prompt"].as_str().unwrap();
        assert!(prompt.contains("本人の質問"));
        assert!(!prompt.contains(ID) && !prompt.contains("private-addness-key"));
        let marker = request["marker"].as_str().unwrap();
        send(json!({"answer":format!("{marker}\n本人への回答\nEND-{marker}")}));
        assert_eq!(read(), json!({"status":"replied","agent":agent}));
        assert!(child.wait().unwrap().success());
        assert!(stdout.fill_buf().unwrap().is_empty());
        let base = format!("/api/v2/organizations/{ID}/chat-agent-requests");
        assert_eq!(
            fixture.paths(),
            [
                format!("POST {base}/listen HTTP/1.1"),
                format!("POST {base}/{ID}/reply HTTP/1.1")
            ]
        );
        let requests = fixture.requests.lock().unwrap();
        let body = |i: usize| {
            serde_json::from_str::<Value>(requests[i].split_once("\r\n\r\n").unwrap().1).unwrap()
        };
        assert_eq!(body(0)["agent"], agent);
        assert_eq!(body(0)["once"], true);
        assert_eq!(body(1), json!({"text":"本人への回答"}));
    }
}

#[test]
fn direct_chat_does_not_retry_a_rate_limited_listen() {
    let fixture = Fixture::new(vec![(
        "429 Too Many Requests",
        json!({"message":"rate limited"}),
    )]);
    let output = fixture.run(
        "test-token",
        &["chat", "direct", "--agent", "dots", "--org", ID, "--once"],
    );
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(fixture.paths().len(), 1);
}

#[test]
fn deliverable_update_reports_a_conflict_without_resending() {
    let fixture = Fixture::new(vec![
        (
            "200 OK",
            json!({"id":"node-1","name":"memo.md","kind":"file","editToken":ID,
                "goals":[{"objectiveId":"goal-1"}]}),
        ),
        (
            "412 Precondition Failed",
            json!({"message":"ほかの人が先に保存しました","code":"drive_edit_conflict"}),
        ),
    ]);
    let output = fixture.run(
        "drive-conflict",
        &[
            "deliverable",
            "update",
            "--goal",
            "goal-1",
            "node-1",
            "--content",
            "new",
        ],
    );
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("ほかの人が先に保存しました"), "{stderr}");
    assert_eq!(
        fixture.paths(),
        [
            "GET /api/v2/drive/nodes/node-1 HTTP/1.1",
            "PUT /api/v2/drive/nodes/node-1/content HTTP/1.1",
        ]
    );
}
