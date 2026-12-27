use serde_json::{Value, json};

use super::test_support::{server, server_bytes};
use super::{ListAllCommentsParams, SearchQueryParams};

fn reply(value: Value) -> (&'static str, String) {
    (
        "200 OK\r\nContent-Type: application/json",
        value.to_string(),
    )
}

fn comment() -> Value {
    json!({"id":"comment-1","content":"body","commentableType":"objective",
        "commentableId":"goal-1","author":{"id":"member-1","name":"Tester","isAIAgent":true},
        "createdAt":"2026-10-11T00:00:00Z","updatedAt":"2026-10-11T00:00:00Z"})
}

fn node() -> Value {
    json!({"id":"node-1","name":"PR #1","kind":"link","url":"https://example.test/pr/1",
        "parentId":"folder-1","goals":[{"objectiveId":"goal-1"}]})
}

fn body(request: &str) -> Value {
    serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap()
}

#[tokio::test]
async fn current_comments_use_v2_bare_responses_and_preserve_long_text_and_mentions() {
    let (client, task) = server(vec![
        reply(comment()),
        reply(comment()),
        reply(comment()),
        reply(comment()),
        reply(json!({"comments":[comment()],"totalCount":1})),
    ]);
    let content = "長".repeat(4_001);
    let created = client
        .create_comment_with_options(
            "goal-1",
            &content,
            Some("parent-1".to_string()),
            vec!["member-1".to_string()],
        )
        .await
        .unwrap();
    assert_eq!(created.id(), "comment-1");
    assert!(created.author.is_ai_agent);
    client.get_comment("comment-1").await.unwrap();
    client
        .update_comment("comment-1", "updated", vec!["member-2".to_string()])
        .await
        .unwrap();
    client.resolve_comment("comment-1").await.unwrap();
    let page = client
        .list_all_comments(ListAllCommentsParams {
            author_id: "member-1",
            resolved: Some(false),
            limit: Some(20),
            offset: Some(40),
        })
        .await
        .unwrap();
    assert_eq!(page.total_count, 1);
    let requests = task.join().unwrap();
    assert!(requests[0].starts_with("POST /api/v2/objectives/goal-1/comments "));
    assert_eq!(body(&requests[0])["content"], content);
    assert_eq!(body(&requests[0])["mentions"], json!(["member-1"]));
    assert_eq!(body(&requests[0])["parentId"], "parent-1");
    assert!(body(&requests[0]).get("commentableId").is_none());
    assert!(requests[1].starts_with("GET /api/v2/comments/comment-1 "));
    assert!(requests[2].starts_with("PUT /api/v2/comments/comment-1 "));
    assert!(requests[3].starts_with("PATCH /api/v2/comments/comment-1/resolve "));
    assert!(
        requests[4].starts_with(
            "GET /api/v2/comments?author_id=member-1&resolved=false&limit=20&offset=40 "
        )
    );
}

#[tokio::test]
async fn current_meeting_bot_preserves_drive_output_and_uses_recording_stop() {
    let response = json!({"id":"job-1","meetingUrl":"https://meet.example.test/meeting",
        "botName":"Addness","status":"pending","createdAt":"2026-10-11T00:00:00Z",
        "updatedAt":"2026-10-11T00:00:00Z","driveFolderId":"folder-1","videoStatus":"pending"});
    let (client, task) = server(vec![reply(response), ("202 Accepted", String::new())]);
    let created = client
        .create_meeting_bot_job(&crate::api::MeetingBotJobCreateRequest {
            meeting_url: "https://meet.example.test/meeting".to_string(),
            meeting_title: Some("Review".to_string()),
            drive_folder_id: Some("folder-1".to_string()),
            objective_id: None,
            record_video: Some(false),
        })
        .await
        .unwrap();
    assert_eq!(created.id, "job-1");
    assert_eq!(created.details["driveFolderId"], "folder-1");
    assert_eq!(created.details["videoStatus"], "pending");
    client.stop_meeting_bot_job("job-1").await.unwrap();
    let requests = task.join().unwrap();
    assert_eq!(
        body(&requests[0]),
        json!({"meetingUrl":"https://meet.example.test/meeting",
        "meetingTitle":"Review","driveFolderId":"folder-1","recordVideo":false})
    );
    assert!(requests[1].starts_with("POST /api/v1/team/meeting-bot/jobs/job-1/stop "));
}

#[tokio::test]
async fn current_pr_links_use_drive_goal_folder_and_return_created_id() {
    let (client, task) = server(vec![
        reply(json!({"nodeId":"folder-1"})),
        reply({
            let mut created = node();
            created["goals"] = Value::Null;
            created
        }),
        reply(json!({"items":[node()],"total":1})),
    ]);
    let created = client
        .create_link_deliverable("goal-1", "https://example.test/pr/1", "org/repo#1")
        .await
        .unwrap();
    assert_eq!(created.data.id, "node-1");
    assert_eq!(created.data.objective_id, "goal-1");
    let list = client.get_goal_deliverables("goal-1").await.unwrap();
    assert_eq!(
        list.data.deliverables[0].link_url.as_deref(),
        Some("https://example.test/pr/1")
    );
    let requests = task.join().unwrap();
    assert!(requests[0].starts_with("POST /api/v2/drive/nodes/goal-folder "));
    assert_eq!(body(&requests[0]), json!({"objectiveId":"goal-1"}));
    assert!(requests[1].starts_with("POST /api/v2/drive/nodes/links "));
    assert_eq!(
        body(&requests[1]),
        json!({"name":"org／repo#1","url":"https://example.test/pr/1","parentId":"folder-1"})
    );
    assert!(
        requests[2]
            .starts_with("GET /api/v2/drive/nodes/search?objectiveId=goal-1&limit=100&page=1 ")
    );
}

#[tokio::test]
async fn current_drive_lists_all_pages_and_rejects_stalled_pagination() {
    let mut second = node();
    second["id"] = json!("node-2");
    let (client, task) = server(vec![
        reply(json!({"items":[node()],"total":2})),
        reply(json!({"items":[second],"total":2})),
    ]);
    let result = client.get_goal_deliverables("goal-1").await.unwrap();
    assert_eq!(result.data.deliverables.len(), 2);
    assert_eq!(result.data.deliverables[1].id, "node-2");
    assert!(task.join().unwrap()[1].contains("&page=2 "));
    let (client, task) = server(vec![
        reply(json!({"items":[node()],"total":2})),
        reply(json!({"items":[],"total":2})),
    ]);
    assert!(
        client
            .get_goal_deliverables("goal-1")
            .await
            .unwrap_err()
            .to_string()
            .contains("before all")
    );
    task.join().unwrap();
}

#[tokio::test]
async fn timed_out_writes_are_not_replayed_while_reads_remain_retryable() {
    use std::net::TcpListener;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::Duration;
    for (method, expected) in [(reqwest::Method::POST, 1), (reqwest::Method::GET, 3)] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let finished = Arc::new(AtomicBool::new(false));
        let stop = finished.clone();
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            loop {
                match listener.accept() {
                    Ok((socket, _)) => requests.push(socket), // Accept the write but never acknowledge it.
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        if stop.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    Err(error) => panic!("{error}"),
                }
            }
            requests.len()
        });
        let request = reqwest::Client::new()
            .request(method.clone(), &url)
            .timeout(Duration::from_millis(100))
            .json(&json!({"value": 1}));
        let client = super::ApiClient::new("test-token", &url).unwrap();
        let result = client.send_request(request, &url).await;
        finished.store(true, Ordering::SeqCst);
        let received = server.join().unwrap();
        assert!(result.is_err());
        assert_eq!(received, expected, "{method}");
    }
}

#[tokio::test]
async fn current_drive_rejects_wrong_goal_before_mutation() {
    let (client, task) = server(vec![reply(node())]);
    let error = client
        .delete_deliverable("other-goal", "node-1")
        .await
        .unwrap_err();
    assert!(error.to_string().contains("not linked"));
    assert_eq!(task.join().unwrap().len(), 1);
}

#[tokio::test]
async fn current_drive_trashes_only_after_all_targets_are_verified() {
    let (client, task) = server(vec![reply(node()), reply(json!({"affectedCount":1}))]);
    client.delete_deliverable("goal-1", "node-1").await.unwrap();
    let requests = task.join().unwrap();
    assert!(requests[0].starts_with("GET /api/v2/drive/nodes/node-1 "));
    assert!(requests[1].starts_with("POST /api/v2/drive/nodes/trash "));
    assert_eq!(body(&requests[1]), json!({"nodeIds":["node-1"]}));
}

#[tokio::test]
async fn current_share_reads_wrapped_v2_response() {
    let (client, task) = server(vec![reply(
        json!({"data":{"shareUrl":"https://example.test/shared","publicId":"public-1"}}),
    )]);
    let result = client.create_share_link("goal-1").await.unwrap();
    assert_eq!(result.public_id.as_deref(), Some("public-1"));
    assert!(task.join().unwrap()[0].starts_with("POST /api/v2/objectives/goal-1/share "));
}

#[tokio::test]
async fn current_search_uses_authorized_v2_route() {
    // 現行検索は既存の data wrapper を保つ。
    let (client, task) = server(vec![reply(
        json!({"data":{"items":[{"type":"objective","data":{"id":"goal-1"}}],"hasMore":true}}),
    )]);
    let result = client
        .unified_search(SearchQueryParams {
            query: "hello",
            organization_id: "test-org",
            limit: None,
            offset: None,
        })
        .await
        .unwrap();
    assert!(result.has_more);
    assert_eq!(result.items[0].kind, "objective");
    let requests = task.join().unwrap();
    assert!(requests[0].starts_with("GET /api/v2/search?q=hello&organizationId=test-org "));
    assert!(requests[0].contains("x-organization-id: test-org"));
}

#[tokio::test]
async fn api_client_advertises_and_decompresses_gzip_and_brotli() {
    // comment() JSON の gzip / brotli 圧縮済みバイト列。
    const GZIP_COMMENT_JSON: &[u8] = &[
        31, 139, 8, 0, 0, 0, 0, 0, 2, 255, 125, 142, 177, 14, 195, 32, 12, 68, 255, 133, 185, 145,
        32, 67, 7, 54, 198, 236, 76, 221, 32, 88, 41, 85, 128, 136, 152, 74, 81, 148, 127, 175,
        113, 167, 46, 149, 60, 156, 239, 217, 103, 159, 34, 6, 161, 197, 92, 82, 130, 140, 131, 18,
        55, 210, 25, 73, 147, 235, 75, 56, 216, 96, 232, 252, 10, 246, 216, 128, 64, 241, 47, 152,
        49, 190, 225, 151, 78, 61, 106, 41, 110, 229, 28, 215, 240, 89, 170, 208, 231, 247, 68,
        130, 228, 161, 50, 201, 46, 245, 20, 11, 59, 66, 165, 62, 238, 102, 50, 11, 223, 196, 218,
        224, 162, 208, 10, 14, 33, 152, 254, 197, 40, 199, 251, 160, 228, 160, 148, 149, 82, 115,
        61, 104, 169, 109, 225, 255, 200, 245, 1, 127, 19, 96, 42, 220, 0, 0, 0,
    ];
    const BROTLI_COMMENT_JSON: &[u8] = &[
        31, 219, 0, 128, 28, 7, 185, 217, 228, 58, 194, 162, 243, 91, 129, 116, 110, 169, 63, 195,
        6, 213, 70, 164, 147, 204, 48, 71, 85, 155, 179, 88, 116, 66, 196, 102, 135, 16, 136, 117,
        81, 222, 106, 109, 89, 212, 22, 62, 200, 239, 1, 236, 245, 100, 133, 80, 180, 59, 199, 156,
        175, 19, 199, 88, 86, 16, 144, 72, 48, 0, 65, 198, 39, 248, 99, 94, 124, 60, 95, 3, 117,
        68, 136, 97, 11, 217, 44, 140, 37, 127, 96, 212, 185, 181, 161, 143, 185, 173, 158, 172,
        189, 62, 149, 99, 247, 39, 7, 171, 4, 105, 136, 140, 158, 160, 41, 94, 83, 244, 3,
    ];

    let (client, task) = server_bytes(vec![
        (
            "200 OK\r\nContent-Type: application/json\r\nContent-Encoding: gzip",
            GZIP_COMMENT_JSON.to_vec(),
        ),
        (
            "200 OK\r\nContent-Type: application/json\r\nContent-Encoding: br",
            BROTLI_COMMENT_JSON.to_vec(),
        ),
    ]);

    let gzip_comment = client.get_comment("comment-1").await.unwrap();
    assert_eq!(gzip_comment.comment.id(), "comment-1");
    assert_eq!(gzip_comment.comment.content, "body");

    let brotli_comment = client.get_comment("comment-1").await.unwrap();
    assert_eq!(brotli_comment.comment.id(), "comment-1");
    assert_eq!(brotli_comment.comment.content, "body");

    let requests = task.join().unwrap();
    for request in &requests {
        let encodings: Vec<String> = request
            .lines()
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .strip_prefix("accept-encoding:")
                    .map(|value| {
                        value
                            .split(',')
                            .map(|token| token.split(';').next().unwrap_or("").trim().to_string())
                            .collect()
                    })
            })
            .expect("Accept-Encoding header must be sent");
        assert!(encodings.iter().any(|encoding| encoding == "gzip"));
        assert!(encodings.iter().any(|encoding| encoding == "br"));
    }
}

const EDIT_TOKEN: &str = "0b6f7c1e-3a52-4d0c-9a53-1f1f5d1c2a10";

fn file_node(edit_token: Option<&str>) -> Value {
    let mut node = json!({"id":"node-1","name":"memo.md","kind":"file",
        "parentId":"folder-1","goals":[{"objectiveId":"goal-1"}]});
    if let Some(edit_token) = edit_token {
        node["editToken"] = json!(edit_token);
    }
    node
}

fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    let headers = request.split_once("\r\n\r\n").unwrap().0;
    headers.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(": ")?;
        key.eq_ignore_ascii_case(name).then_some(value)
    })
}

#[tokio::test]
async fn drive_content_update_sends_edit_token_and_a_fresh_operation_id() {
    let mut operation_ids = std::collections::HashSet::new();
    for _ in 0..2 {
        let (client, task) = server(vec![
            reply(file_node(Some(EDIT_TOKEN))),
            reply(json!({"editToken":"next"})),
        ]);
        let updated = client
            .update_deliverable("goal-1", "node-1", "new body")
            .await
            .unwrap();
        assert_eq!(updated.data.content.as_deref(), Some("new body"));
        let requests = task.join().unwrap();
        assert!(requests[1].starts_with("PUT /api/v2/drive/nodes/node-1/content "));
        assert_eq!(
            header(&requests[1], "if-match"),
            Some(format!("\"{EDIT_TOKEN}\"").as_str())
        );
        let operation_id = header(&requests[1], "idempotency-key").unwrap();
        uuid::Uuid::parse_str(operation_id).unwrap();
        operation_ids.insert(operation_id.to_string());
        assert_eq!(body(&requests[1]), json!({"content":"new body"}));
    }
    assert_eq!(operation_ids.len(), 2, "each update needs its own ID");
}

#[tokio::test]
async fn drive_content_update_without_edit_token_keeps_the_plain_request() {
    let (client, task) = server(vec![reply(file_node(None)), reply(json!({}))]);
    client
        .update_deliverable("goal-1", "node-1", "new body")
        .await
        .unwrap();
    let requests = task.join().unwrap();
    assert!(requests[1].starts_with("PUT /api/v2/drive/nodes/node-1/content "));
    assert_eq!(header(&requests[1], "if-match"), None);
    assert_eq!(header(&requests[1], "idempotency-key"), None);
    assert_eq!(body(&requests[1]), json!({"content":"new body"}));
}

#[tokio::test]
async fn drive_content_update_rejections_lead_with_the_server_message() {
    for (status, code, hint) in [
        (
            "412 Precondition Failed",
            "drive_edit_conflict",
            "上書きします",
        ),
        ("409 Conflict", "drive_save_busy", "少し待って"),
        (
            "409 Conflict",
            "drive_content_unverified",
            "Webの画面でファイルの状態",
        ),
        (
            "503 Service Unavailable\r\nRetry-After: 30",
            "drive_save_paused",
            "一時的に止まっている",
        ),
        (
            "503 Service Unavailable\r\nRetry-After: 30",
            "drive_version_paused",
            "一時的に止まっている",
        ),
        (
            "428 Precondition Required",
            "drive_save_info_required",
            "addness update",
        ),
        (
            "500 Internal Server Error",
            "drive_save_unconfirmed",
            "確認できませんでした",
        ),
    ] {
        // 応答は 2 つだけ用意する。送り直すと接続に失敗し、下の文にならない。
        let (client, task) = server(vec![
            reply(file_node(Some(EDIT_TOKEN))),
            (
                status,
                json!({"message":"サーバーからの説明","code":code}).to_string(),
            ),
        ]);
        let error = client
            .update_deliverable("goal-1", "node-1", "new body")
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "サーバーからの説明", "{code}");
        let detail = format!("{error:#}");
        assert!(detail.contains(hint), "{detail}");
        task.join().unwrap();
    }
}

#[tokio::test]
async fn drive_content_update_treats_an_empty_edit_token_as_missing() {
    let (client, task) = server(vec![reply(file_node(Some(""))), reply(json!({}))]);
    client
        .update_deliverable("goal-1", "node-1", "new body")
        .await
        .unwrap();
    let requests = task.join().unwrap();
    assert_eq!(header(&requests[1], "if-match"), None);
    assert_eq!(header(&requests[1], "idempotency-key"), None);
    assert_eq!(body(&requests[1]), json!({"content":"new body"}));
}

#[tokio::test]
async fn drive_rejections_outside_the_list_keep_the_usual_error_layout() {
    let (client, task) = server(vec![
        reply(file_node(Some(EDIT_TOKEN))),
        (
            "409 Conflict",
            json!({"message":"操作 ID の衝突","code":"idempotency_key_conflict"}).to_string(),
        ),
    ]);
    let error = client
        .update_deliverable("goal-1", "node-1", "new body")
        .await
        .unwrap_err();
    assert!(error.to_string().starts_with("Request path: "), "{error}");
    assert!(format!("{error:#}").contains("操作 ID の衝突"));
    task.join().unwrap();
}
