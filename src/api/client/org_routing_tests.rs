//! `--org` で今の組織と別の組織を指した時に、送る要求の組織（path・ヘッダー・API キー）がそろうことを確かめる。
//! go-api は path とヘッダーの組織が違うと 400・403 で断り、一部の口は API キーの組織にも固定する。
use std::collections::HashMap;

use super::test_support::{assert_requests_use_path_organization, server};
use super::{ActivityLogSummaryParams, SearchQueryParams, organization_in_path};
use crate::api::CreateGoalRequest;

const OTHER_ORG: &str = "11111111-2222-3333-4444-555555555555";

fn ok_replies(count: usize) -> Vec<(&'static str, String)> {
    (0..count)
        .map(|_| ("200 OK\r\nContent-Type: application/json", "{}".to_string()))
        .collect()
}

#[test]
fn organization_in_path_reads_only_organization_routes() {
    assert_eq!(
        organization_in_path(&format!(
            "/api/v2/organizations/{OTHER_ORG}/objectives/tree?depth=1"
        )),
        Some(OTHER_ORG)
    );
    assert_eq!(
        organization_in_path(&format!("/api/v2/organizations/{OTHER_ORG}")),
        Some(OTHER_ORG)
    );
    assert_eq!(
        organization_in_path(&format!("/api/v2/organizations/{OTHER_ORG}?x=1")),
        Some(OTHER_ORG)
    );
    assert_eq!(
        organization_in_path(&format!(
            "/api/v1/team/organizations/{OTHER_ORG}/push_tokens"
        )),
        Some(OTHER_ORG)
    );
    // 組織 ID の形でない path（自分の組織の一覧など）と、組織の口でない path はそのまま。
    assert_eq!(organization_in_path("/api/v2/organizations/me"), None);
    assert_eq!(organization_in_path("/api/v2/organizations"), None);
    assert_eq!(
        organization_in_path("/api/v2/organizations/org-1/members"),
        None
    );
    assert_eq!(
        organization_in_path(&format!("/api/v2/objectives/{OTHER_ORG}")),
        None
    );
}

// 呼び出し側が組織をそろえていない口でも、送る時にヘッダーを path の組織にする
// （ゴールの木・要約・レポートの予定・メンバー・活動ログ・組織の設定など）。
#[tokio::test]
async fn every_organization_route_sends_the_path_organization_in_the_header() {
    let (client, task) = server(ok_replies(10));
    let org = OTHER_ORG;
    let _ = client.get_goal_tree(org, 1).await;
    let _ = client.get_goal_tree_with_completed(org, 1).await;
    let _ = client.get_goal_report_schedule(org, "goal-1").await;
    let _ = client
        .upsert_goal_report_schedule(org, "goal-1", "weekly", Some(true))
        .await;
    let _ = client.delete_goal_report_schedule(org, "goal-1").await;
    let _ = client.get_members(org).await;
    let _ = client
        .get_activity_log_summary(org, ActivityLogSummaryParams::default())
        .await;
    let _ = client.get_organization_root_owner(org).await;
    let _ = client.get_member_children(org, None).await;

    let requests = task.join().unwrap();
    assert_requests_use_path_organization(
        &requests,
        OTHER_ORG,
        &[
            ("GET", "objectives/tree"),
            // 完了を含む木は、失敗すると通常の木へ取り直す（応答の形を見ないので 2 本になる）。
            ("GET", "objectives/tree"),
            ("GET", "objectives/tree"),
            ("GET", "objectives/goal-1/report-schedule"),
            ("PUT", "objectives/goal-1/report-schedule"),
            ("DELETE", "objectives/goal-1/report-schedule"),
            ("GET", "members"),
            ("GET", "activity-logs/summary"),
            ("GET", "root-owner"),
            ("GET", "members/children"),
        ],
    );
}

// 組織を query・本文で渡す口（検索・ゴールの作成・実行の履歴）も、ヘッダーをその組織にする。
#[tokio::test]
async fn query_and_body_organization_routes_send_that_organization_in_the_header() {
    let (client, task) = server(ok_replies(3));
    let _ = client
        .unified_search(SearchQueryParams {
            query: "plan",
            organization_id: OTHER_ORG,
            limit: None,
            offset: None,
        })
        .await;
    let _ = client
        .create_goal(&CreateGoalRequest {
            organization_id: OTHER_ORG.to_string(),
            title: "t".to_string(),
            parent_objective_id: None,
            description: None,
        })
        .await;
    let _ = client
        .get_execution_history(OTHER_ORG, "2026-12-01", "2026-12-12", None, None, None)
        .await;

    let requests = task.join().unwrap();
    let lines: Vec<&str> = requests
        .iter()
        .map(|request| request.lines().next().unwrap())
        .collect();
    assert!(lines[0].starts_with("GET /api/v2/search?"), "{lines:?}");
    assert!(
        lines[1].starts_with("POST /api/v2/objectives "),
        "{lines:?}"
    );
    assert!(
        lines[2].starts_with("GET /api/v2/execute-goals/history?"),
        "{lines:?}"
    );
    for request in &requests {
        assert!(request.contains(&format!("x-organization-id: {OTHER_ORG}")));
        assert!(!request.contains("x-organization-id: test-org"));
    }
}

// API キーの組織に固定された口は、--org の組織のキーが保存されていればそのキーで送る。
#[tokio::test]
async fn api_key_bound_routes_use_the_stored_key_of_the_path_organization() {
    let (client, task) = server(ok_replies(6));
    let client = client.with_org_keys(HashMap::from([(
        OTHER_ORG.to_string(),
        "other-org-token".to_string(),
    )]));
    let org = OTHER_ORG;
    let _ = client
        .create_invite_link(org, "code", None, None, false)
        .await;
    let _ = client.list_invite_links(org).await;
    let _ = client.list_invited_members(org, None).await;
    let _ = client.get_invitation_overview(org).await;
    let _ = client.get_organization_current_member(org).await;
    let _ = client.register_organization_push_token(org, "push").await;

    let requests = task.join().unwrap();
    let lines: Vec<&str> = requests
        .iter()
        .map(|request| request.lines().next().unwrap())
        .collect();
    assert_eq!(
        lines,
        vec![
            format!("POST /api/v2/organizations/{org}/invite-links HTTP/1.1"),
            format!("GET /api/v2/organizations/{org}/invite-links HTTP/1.1"),
            format!("GET /api/v2/organizations/{org}/invited-members HTTP/1.1"),
            format!("GET /api/v2/organizations/{org}/invitation-overview HTTP/1.1"),
            format!("GET /api/v2/organizations/{org}/current-member HTTP/1.1"),
            format!("POST /api/v1/team/organizations/{org}/push_tokens HTTP/1.1"),
        ]
    );
    for request in &requests {
        assert!(request.contains("authorization: Bearer other-org-token"));
        assert!(!request.contains("Bearer test-token"));
        assert!(request.contains(&format!("x-organization-id: {org}")));
    }
}

// キーが保存されていない組織では今のキーのまま送り、組織のヘッダーだけ path にそろえる
// （断られたら 403 の案内で通し方を示す）。ほかの組織の口は今のキーのまま。
#[tokio::test]
async fn routes_keep_the_current_key_without_a_stored_key_for_the_organization() {
    let (client, task) = server(ok_replies(2));
    let client = client.with_org_keys(HashMap::from([(
        "22222222-3333-4444-5555-666666666666".to_string(),
        "unrelated-token".to_string(),
    )]));
    let _ = client.list_invite_links(OTHER_ORG).await;
    let _ = client.get_members(OTHER_ORG).await;

    let requests = task.join().unwrap();
    for request in &requests {
        assert!(request.contains("authorization: Bearer test-token"));
        assert!(request.contains(&format!("x-organization-id: {OTHER_ORG}")));
    }
}
