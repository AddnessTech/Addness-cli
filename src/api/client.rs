mod activity;
mod assignment;
mod challenge;
mod chat;
mod comment;
mod consent;
mod core_values;
#[cfg(test)]
mod current_api_tests;
mod deliverable;
mod desktop_auth;
mod diagnosis;
mod form;
mod goal;
mod goal_execution;
mod goalreport;
mod inlinemedia;
mod invitation;
mod issue;
mod master_plan;
mod meeting;
mod member;
mod notification;
mod org;
#[cfg(test)]
mod org_routing_tests;
mod personal;
mod quick_memo;
mod rate_limit;
mod referral;
mod related;
mod search;
mod sse;
mod streak;
#[cfg(test)]
pub(crate) mod test_support;
mod user;

pub use activity::{
    ActivityLogByGoalParams, ActivityLogByMemberParams, ActivityLogSummaryParams,
    GoalActivitySummaryParams,
};
pub use chat::{ChatMessageListParams, ChatRoomListParams, ChatSearchParams};
pub use comment::{ListAllCommentsParams, ListCommentsParams};
pub use form::{FormListParams, FormResponseListParams};
pub use issue::{GoalSectionListParams, IssueListParams};
pub use meeting::HuddleInviteableMembersParams;
pub use member::{BrowseMembersParams, MemberObjectivesParams};
mod crm;
pub use crm::{CrmListParams, CrmRowsParams};
pub use notification::ListNotificationsParams;
pub use org::{CreateOrganizationParams, ListAllOrganizationsParams};
pub use search::SearchQueryParams;

use anyhow::{Context, Result};
use reqwest::Client;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use reqwest::{Method, RequestBuilder, Response, StatusCode, Url};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

const API_RESOLVE_ENV: &str = "ADDNESS_API_RESOLVE";
const DEFAULT_HTTP_TIMEOUT_SECS: u64 = 120;
const REQUEST_SEND_ATTEMPTS: usize = 3;
/// Long-lived SSE connections (e.g. chat event streams) outlive the
/// default per-request timeout, so `get_stream` overrides it with this much
/// larger budget instead of leaving the whole request unbounded.
const EVENT_STREAM_TIMEOUT_SECS: u64 = 1800;

fn http_timeout_from_env_value(value: Option<&str>) -> Duration {
    value
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|secs| *secs > 0)
        .map(Duration::from_secs)
        .unwrap_or_else(|| Duration::from_secs(DEFAULT_HTTP_TIMEOUT_SECS))
}

fn configured_http_timeout() -> Duration {
    http_timeout_from_env_value(std::env::var("ADDNESS_HTTP_TIMEOUT_SECS").ok().as_deref())
}

#[derive(Clone)]
pub struct ApiClient {
    client: Client,
    base_url: String,
    org_id: Option<String>,
    /// 保存済みの組織ごとの API キー（組織 ID → キー）。API キーの組織に固定された口で、
    /// `--org` の組織のキーを選ぶために使う。環境変数のキーだけで動く時は空。
    org_keys: Arc<HashMap<String, String>>,
    rate_limit: rate_limit::RateLimitGuard,
}

/// `/api/v2/organizations/:id/...`・`/api/v1/team/organizations/:id/...` の path から組織 ID を取り出す。
/// UUID の形でなければ（`/organizations/me` など）組織の口とは見なさない。
fn organization_in_path(path: &str) -> Option<&str> {
    let rest = ["/api/v2/organizations/", "/api/v1/team/organizations/"]
        .iter()
        .find_map(|prefix| path.strip_prefix(prefix))?;
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let candidate = &rest[..end];
    uuid::Uuid::parse_str(candidate).ok().map(|_| candidate)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedFetchError {
    pub kind: &'static str,
    pub goal_id: String,
    pub message: String,
}

fn dns_override_for_base_url(base_url: &str) -> Result<Option<(String, Vec<SocketAddr>)>> {
    let override_value = match std::env::var(API_RESOLVE_ENV) {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return Ok(None),
    };
    let url = Url::parse(base_url).context("Invalid API URL")?;
    let host = url
        .host_str()
        .ok_or_else(|| anyhow::anyhow!("Invalid API URL: missing host"))?;
    let port = url
        .port_or_known_default()
        .ok_or_else(|| anyhow::anyhow!("Invalid API URL: missing port"))?;
    let addrs = parse_dns_override_addrs(&override_value, host, port)?;
    if addrs.is_empty() {
        return Ok(None);
    }
    Ok(Some((host.to_string(), addrs)))
}

fn parse_dns_override_addrs(raw: &str, host: &str, port: u16) -> Result<Vec<SocketAddr>> {
    let mut addrs = Vec::new();
    for entry in raw
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        let addr_text = match entry.split_once('=') {
            Some((entry_host, value)) if entry_host.trim() == host => value.trim(),
            Some(_) => continue,
            None => entry,
        };
        addrs.push(parse_dns_override_addr(addr_text, port)?);
    }
    Ok(addrs)
}

fn parse_dns_override_addr(raw: &str, port: u16) -> Result<SocketAddr> {
    if let Ok(addr) = raw.parse::<SocketAddr>() {
        return Ok(addr);
    }
    let ip = raw
        .parse::<IpAddr>()
        .with_context(|| format!("Invalid {API_RESOLVE_ENV} address: {raw}"))?;
    Ok(SocketAddr::new(ip, port))
}

/// パース失敗時の診断用に、レスポンスボディの先頭を短く整形して返す。
/// 文字境界を壊さないよう chars 単位で切り、改行は潰す。
fn body_snippet(bytes: &[u8]) -> String {
    const MAX_CHARS: usize = 160;
    let text = String::from_utf8_lossy(bytes);
    let mut snippet: String = text
        .chars()
        .filter(|c| *c != '\n' && *c != '\r')
        .take(MAX_CHARS)
        .collect();
    if text.chars().count() > MAX_CHARS {
        snippet.push('…');
    }
    if snippet.is_empty() {
        snippet.push_str("<empty>");
    }
    snippet
}

fn send_failure_context(url: &str, attempts: usize) -> String {
    format!(
        "Failed to send request to {url} after {attempts} attempt(s). \
         If this is a DNS error in a restricted environment, set \
         {API_RESOLVE_ENV}=<host>=<ip> to temporarily bypass local name resolution."
    )
}

/// Drive の本文の保存が断られた時の、サーバーの `message` と次にすること。
/// ほかの API エラーの出し方を変えないよう、保存の断りの `code` だけを対象にする。
fn drive_save_rejection(body: &str) -> Option<(Option<String>, &'static str)> {
    let body: serde_json::Value = serde_json::from_str(body).ok()?;
    let hint = match body["code"].as_str()? {
        "drive_edit_conflict" => {
            "読み込んだ後に別の保存が入ったため、更新していません。\n\
             もう一度実行すると今の内容を上書きします。先に最新の内容を確かめ、必要な変更を取り込んでから実行してください。"
        }
        "drive_save_busy" => {
            "ほかの操作と重なったため、更新していません。少し待ってからもう一度実行してください。"
        }
        "drive_content_unverified" => {
            "今の本文を確かめられなかったため、更新していません。\n\
             時間をおいてもう一度実行し、続く場合はWebの画面でファイルの状態を確かめてください。"
        }
        "drive_save_paused" | "drive_version_paused" => {
            "保存が一時的に止まっているため、更新していません。しばらく待ってからもう一度実行してください。"
        }
        "drive_save_unconfirmed" => {
            "更新できたかどうかを確認できませんでした。\n\
             今の内容を確かめ、更新されていない時だけもう一度実行してください。"
        }
        "drive_save_info_required" => {
            "保存に必要な情報が足りないため、更新していません。もう一度実行し、続く場合はCLIを最新版にしてください（Run: addness update）。"
        }
        _ => return None,
    };
    let message = body["message"]
        .as_str()
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .map(str::to_owned);
    Some((message, hint))
}

/// `ApiClient::api_error` が 404 から作ったエラーか。
pub fn is_not_found_error(err: &anyhow::Error) -> bool {
    err.chain()
        .any(|cause| cause.to_string().starts_with("API error (404"))
}

impl ApiClient {
    pub fn new(token: &str, base_url: &str) -> Result<Self> {
        let mut headers = HeaderMap::new();
        let auth_value = format!("Bearer {token}");
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&auth_value).context("Invalid token format")?,
        );

        let mut client_builder = Client::builder()
            .default_headers(headers)
            .user_agent(format!("addness-cli/{}", env!("CARGO_PKG_VERSION")))
            .timeout(configured_http_timeout());

        if let Some((host, addrs)) = dns_override_for_base_url(base_url)? {
            client_builder = client_builder.resolve_to_addrs(&host, &addrs);
        }

        let client = client_builder
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
            org_id: None,
            org_keys: Arc::new(HashMap::new()),
            rate_limit: rate_limit::RateLimitGuard::new(token, base_url)?,
        })
    }

    pub fn with_org_id(mut self, org_id: Option<String>) -> Self {
        self.org_id = org_id;
        self
    }

    pub fn set_org_id(&mut self, org_id: Option<String>) {
        self.org_id = org_id;
    }

    /// 保存済みの組織ごとの API キーを渡す。[`ApiClient::keyed_to`] が使う。
    pub fn with_org_keys(mut self, org_keys: HashMap<String, String>) -> Self {
        self.org_keys = Arc::new(org_keys);
        self
    }

    /// 組織を path ではなく query や本文で渡す口に送るときは、X-Organization-ID にもその組織を載せる。
    /// go-api は query・本文の組織がヘッダーの組織（所属・課金を確かめた組織）と違うと断る。
    /// `/organizations/:id/...` の口は、送る時に path の組織をヘッダーへ載せる（[`ApiClient::request`]）。
    pub(super) fn scoped_to(&self, org_id: &str) -> ApiClient {
        let mut scoped = self.clone();
        scoped.set_org_id(Some(org_id.to_string()));
        scoped
    }

    /// go-api が API キーの組織にも固定する口（招待リンク・招待中のメンバー・招待の概要・自分のメンバー情報・
    /// プッシュ通知のトークン）に送るときは、`org_id` の組織のキーが保存されていればそのキーで送る。
    /// 保存されていなければ今のキーのまま送り、断られた 403（AUTH_API_KEY_ORG_MISMATCH）の案内で通し方を示す。
    pub(super) fn keyed_to(&self, org_id: &str) -> Result<ApiClient> {
        let Some(token) = self.org_keys.get(org_id) else {
            return Ok(self.scoped_to(org_id));
        };
        let mut keyed = ApiClient::new(token, &self.base_url)?;
        keyed.org_keys = Arc::clone(&self.org_keys);
        keyed.set_org_id(Some(org_id.to_string()));
        Ok(keyed)
    }

    fn is_json_content_type(content_type: Option<&str>) -> bool {
        content_type.is_some_and(|value| value.to_ascii_lowercase().contains("application/json"))
    }

    fn api_error(status: StatusCode, body: &str, content_type: Option<&str>) -> anyhow::Error {
        let hint = Self::error_hint(status, body, content_type);
        let display_body =
            if status == StatusCode::FORBIDDEN && !Self::is_json_content_type(content_type) {
                "<non-JSON response body omitted>"
            } else {
                body
            };
        match hint {
            Some(h) => anyhow::anyhow!("API error ({status}): {display_body}\n\nHint: {h}"),
            None => anyhow::anyhow!("API error ({status}): {display_body}"),
        }
    }

    fn error_hint(status: StatusCode, body: &str, content_type: Option<&str>) -> Option<String> {
        if let Some((_, hint)) = drive_save_rejection(body) {
            return Some(hint.to_string());
        }
        match status {
            // 401 Unauthorized
            StatusCode::UNAUTHORIZED => {
                if body.contains("AUTH_INVALID_API_KEY") {
                    Some(
                        "API Keyが無効です。再ログインしてください。\n\
                         Run: addness login"
                            .to_string(),
                    )
                } else if body.contains("AUTH_USER_NOT_FOUND") {
                    Some(
                        "API Keyに紐づくユーザーが見つかりません。再ログインしてください。\n\
                         Run: addness login"
                            .to_string(),
                    )
                } else {
                    Some(
                        "認証に失敗しました。再ログインしてください。\n\
                         Run: addness login"
                            .to_string(),
                    )
                }
            }
            // 403 Forbidden
            StatusCode::FORBIDDEN => {
                if !Self::is_json_content_type(content_type) {
                    Some(
                        "Addness API がJSONではない403レスポンスを返しました。画面側と同じ判定では、WAFまたはセキュリティルールによる一時ブロックの可能性があります。ゴールのOWNER/EDITOR権限を変更しても解決しません。しばらく待って再試行し、続く場合は発生時刻とRequest pathを添えて運用担当に確認してください。"
                            .to_string(),
                    )
                } else if body.contains("AUTH_API_KEY_SCOPE_FORBIDDEN") {
                    Some(
                        "このエンドポイントは現在のAPI Keyのスコープでは呼び出せません。\n\
                         （例: `addness login` で発行されるキーは organization スコープのため、\n\
                         personal スコープ必須のエンドポイントには使えません。\n\
                         `addness api-key create` で作成したキーを `addness configure` で設定してください。）"
                            .to_string(),
                    )
                } else if body.contains("AUTH_CLERK_ONLY") {
                    Some(
                        "このエンドポイントはブラウザ（Clerk）認証専用です。\n\
                         API Keyによる代理実行は禁止されているため、CLIからは呼び出せません。\n\
                         Webアプリから操作してください。"
                            .to_string(),
                    )
                } else if body.contains("ORG_NOT_MEMBER") || body.contains("AUTH_ORG_NOT_MEMBER") {
                    Some(
                        "指定された組織に所属していません。\n\
                         Run `addness org list` で所属組織を確認し、\n\
                         `addness org switch <id>` で切り替えてください。"
                            .to_string(),
                    )
                } else if body.contains("AUTH_API_KEY_ORG_MISMATCH") {
                    Some(
                        "この操作は、API Keyを作った組織でしか使えません（--org で別の組織を指すと出ます）。\n\
                         その組織のキーを保存すると、--org の時もそのキーで送ります:\n\
                         Run: addness org switch <組織ID> のあと addness login"
                            .to_string(),
                    )
                } else if body.contains("AUTH_ORGANIZATION_MISMATCH") {
                    Some(
                        "URLの組織とX-Organization-IDの組織が違います。CLIを最新版にしてください（Run: addness update）。\n\
                         最新版でも出る場合は、`addness org switch <組織ID>` で組織を切り替えてから実行してください。"
                            .to_string(),
                    )
                } else if body.contains("Service not available") {
                    Some(
                        "送り先の組織の契約が有効でないため使えません（ゴールの権限の問題ではありません）。\n\
                         組織の契約を確かめるか、`addness org switch <組織ID>` で契約中の組織に切り替えてください。"
                            .to_string(),
                    )
                } else if body.contains("objective.update") {
                    Some(
                        "親ゴールに対する編集権限（OWNER または EDITOR）が必要です。\n\
                         自分がOWNER/EDITORとしてアサインされているゴールの配下にのみ作成・更新できます。"
                            .to_string(),
                    )
                } else if body.contains("objective.delete") {
                    Some(
                        "このゴールの削除権限がありません。\n\
                         OWNER ロールが必要です。"
                            .to_string(),
                    )
                } else if body.contains("objective.create") {
                    Some(
                        "このゴールへのアサイン変更権限がありません。\n\
                         OWNER または EDITOR ロールが必要です。"
                            .to_string(),
                    )
                } else if body.contains("ルート目標は削除できません") {
                    Some("ルート目標（組織の最上位ゴール）は削除できません。".to_string())
                } else {
                    Some(
                        "この操作を行う権限がありません。\n\
                         対象ゴールに OWNER または EDITOR としてアサインされているか確認してください。"
                            .to_string(),
                    )
                }
            }
            // 404 Not Found
            StatusCode::NOT_FOUND => {
                if body.contains("目標が見つかりません") {
                    Some(
                        "指定されたゴールが見つかりません。IDが正しいか確認してください。\n\
                         Run: addness goal search <keyword>"
                            .to_string(),
                    )
                } else if body.trim().eq_ignore_ascii_case("404 page not found") {
                    Some(
                        "接続先のAddness APIにこのルートがありません。`addness status --json` でAPI URLを確認してください。URLが正しければ、CLIではなくサーバー側の対応が必要です。"
                            .to_string(),
                    )
                } else {
                    None
                }
            }
            // 410 Gone
            StatusCode::GONE if body.contains("RECURRING_GENERATION_REMOVED") => Some(
                "定常ゴールの回生成は廃止され、テンプレートのルーティンに移行しました。CLIの予定・定期ToDo機能は `addness today planned --help` を確認してください。"
                    .to_string(),
            ),
            // 400 Bad Request
            StatusCode::BAD_REQUEST => {
                if body.contains("タイトルは必須") {
                    Some("タイトルは必須です。--title を指定してください。".to_string())
                } else if body.contains("タイトルは128文字以内") {
                    Some("タイトルは128文字以内にしてください。".to_string())
                } else if body.contains("説明は10000文字以内") {
                    Some("説明は10000文字以内にしてください。".to_string())
                } else if body.contains("無効なステータス") {
                    Some(
                        "無効なステータスです。使用可能: NOT_STARTED, IN_PROGRESS, COMPLETED, CANCELLED"
                            .to_string(),
                    )
                } else if body.contains("ツリーの深さが制限") {
                    Some("ゴールの階層が深すぎます。ツリー構造を見直してください。".to_string())
                } else if body.contains("organization path and header must match") {
                    Some(
                        "URLの組織とX-Organization-IDの組織が違います。CLIを最新版にしてください（Run: addness update）。\n\
                         最新版でも出る場合は、`addness org switch <組織ID>` で組織を切り替えてから実行してください。"
                            .to_string(),
                    )
                } else {
                    None
                }
            }
            // 409 Conflict
            StatusCode::CONFLICT => {
                if body.contains("すでにルート目標が存在") {
                    Some(
                        "この組織にはすでにルート目標があります。\n\
                         サブゴールを作成するには --parent <GOAL_ID> を指定してください。"
                            .to_string(),
                    )
                } else {
                    None
                }
            }
            // 429 Too Many Requests
            StatusCode::TOO_MANY_REQUESTS => Some(
                "リクエスト数の上限に達しました。しばらく待ってから再試行してください。"
                    .to_string(),
            ),
            // 5xx Server Errors
            s if s.is_server_error() => Some(
                "サーバーエラーが発生しました。しばらく待ってから再試行してください。".to_string(),
            ),
            _ => None,
        }
    }

    fn request(
        &self,
        method: Method,
        path: &str,
        include_org_header: bool,
    ) -> Result<(String, RequestBuilder)> {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self.client.request(method, &url);

        // `/organizations/:id/...` の口は、go-api が path とヘッダーの組織の一致を求める（違えば 400・403）。
        // `--org` や `ADDNESS_ORG_ID` で今の組織と別の組織を指しても、ヘッダーは path の組織にそろえる。
        let header_org = organization_in_path(path).or(self.org_id.as_deref());
        if include_org_header && let Some(org_id) = header_org {
            req = req.header(
                HeaderName::from_static("x-organization-id"),
                HeaderValue::from_str(org_id).context("Invalid organization ID")?,
            );
        }

        Ok((url, req))
    }

    async fn send(&self, req: RequestBuilder, url: &str) -> Result<Response> {
        let response = self.send_request(req, url).await?;

        let status = response.status();
        if !status.is_success() {
            let cooldown = if status == StatusCode::TOO_MANY_REQUESTS {
                Some(
                    self.rate_limit.record(
                        response
                            .headers()
                            .get(reqwest::header::RETRY_AFTER)
                            .and_then(|value| value.to_str().ok()),
                    )?,
                )
            } else {
                None
            };
            let diagnostics = request_trace_context(response.headers());
            let content_type = response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            let body = response.text().await.unwrap_or_default();
            let mut error = Self::api_error(status, &body, content_type.as_deref())
                .context(format!("Request path: {}{diagnostics}", request_path(url)));
            // TUI は 1 行で出すため、利用者に見せる文を一番外側に置く。
            if let Some((Some(message), _)) = drive_save_rejection(&body) {
                error = error.context(message);
            }
            if let Some(cooldown) = cooldown {
                error = error.context(cooldown);
            }
            return Err(error);
        }

        Ok(response)
    }

    async fn send_request(&self, req: RequestBuilder, url: &str) -> Result<Response> {
        // 書き込みのタイムアウトは処理済みか判別できないため再送しない。
        let retryable_req = req.try_clone().filter(|request| {
            request
                .try_clone()
                .and_then(|request| request.build().ok())
                .is_some_and(|request| matches!(*request.method(), Method::GET | Method::HEAD))
        });
        let mut first_req = Some(req);

        for attempt in 1..=REQUEST_SEND_ATTEMPTS {
            self.rate_limit.reserve()?;
            let current_req = if attempt == 1 {
                first_req
                    .take()
                    .expect("request builder should be available for first send")
            } else if let Some(retryable_req) = &retryable_req {
                retryable_req
                    .try_clone()
                    .expect("request builder clone should remain cloneable")
            } else {
                break;
            };

            match current_req.send().await {
                Ok(response) => return Ok(response),
                Err(err)
                    if Self::should_retry_send_error(&err, attempt, retryable_req.is_some()) =>
                {
                    tokio::time::sleep(Duration::from_millis(150 * attempt as u64)).await;
                }
                Err(err) => {
                    return Err(err).with_context(|| send_failure_context(url, attempt));
                }
            }
        }

        anyhow::bail!("{}", send_failure_context(url, REQUEST_SEND_ATTEMPTS))
    }

    fn should_retry_send_error(
        err: &reqwest::Error,
        attempt: usize,
        request_cloneable: bool,
    ) -> bool {
        request_cloneable
            && attempt < REQUEST_SEND_ATTEMPTS
            && (err.is_connect() || err.is_timeout())
    }

    /// JSONレスポンスを期待するリクエストを送る。
    ///
    /// `retry_on_body_error` はステータス受信後にボディ読み取りが失敗した場合
    /// （ローリングデプロイ中のコネクション切断等で 2xx でもボディが途中で
    /// 切れることがある）にリクエスト全体を再送するか。サーバー側で処理が
    /// 完了している可能性があるため、冪等な GET でのみ有効にすること。
    async fn send_json_with_retry<T: DeserializeOwned>(
        &self,
        req: RequestBuilder,
        url: &str,
        retry_on_body_error: bool,
    ) -> Result<T> {
        let retryable_req = if retry_on_body_error {
            req.try_clone()
        } else {
            None
        };
        let mut first_req = Some(req);

        for attempt in 1..=REQUEST_SEND_ATTEMPTS {
            let current_req = if attempt == 1 {
                first_req
                    .take()
                    .expect("request builder should be available for first send")
            } else if let Some(retryable_req) = &retryable_req {
                retryable_req
                    .try_clone()
                    .expect("request builder clone should remain cloneable")
            } else {
                unreachable!("retry loop only continues when a cloneable request exists")
            };

            let response = self.send(current_req, url).await?;
            let bytes = match response.bytes().await {
                Ok(bytes) => bytes,
                Err(_) if retryable_req.is_some() && attempt < REQUEST_SEND_ATTEMPTS => {
                    tokio::time::sleep(Duration::from_millis(150 * attempt as u64)).await;
                    continue;
                }
                Err(err) => {
                    return Err(err)
                        .with_context(|| format!("Failed to read response body from {url}"));
                }
            };
            return Self::parse_json_bytes(&bytes, url);
        }

        anyhow::bail!(
            "Failed to read response body from {url} after {REQUEST_SEND_ATTEMPTS} attempts"
        )
    }

    async fn send_json<T: DeserializeOwned>(&self, req: RequestBuilder, url: &str) -> Result<T> {
        self.send_json_with_retry(req, url, false).await
    }

    /// 2xxレスポンスのボディをJSONとしてパースする。失敗時はボディ先頭の
    /// スニペットをエラーメッセージに含め、切断による欠損かスキーマ不一致かを
    /// 切り分けられるようにする。
    fn parse_json_bytes<T: DeserializeOwned>(bytes: &[u8], url: &str) -> Result<T> {
        serde_json::from_slice(bytes).with_context(|| {
            format!(
                "Failed to parse response from {url} (body: {})",
                body_snippet(bytes)
            )
        })
    }

    async fn send_no_content(&self, req: RequestBuilder, url: &str) -> Result<()> {
        self.send(req, url).await?;
        Ok(())
    }

    /// x-organization-id ヘッダーなしでGETリクエストを発行する。
    /// 組織に依存しないエンドポイント（org list等）で使用。
    pub(super) async fn get_without_org<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let (url, req) = self.request(Method::GET, path, false)?;
        self.send_json_with_retry(req, &url, true).await
    }

    /// ApiClient::get() は与えられた path をURLパスとして
    /// GET path リクエストをAPIに発行して
    /// レスポンスを返す
    /// mod api 以下に各エンティティに応じて
    /// このラッパをApiClientのメソッドとして実装する
    pub(super) async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let (url, req) = self.request(Method::GET, path, true)?;
        self.send_json_with_retry(req, &url, true).await
    }

    /// CSV 等の JSON 以外の GET レスポンスを逐次読み込むために返す。
    pub(super) async fn get_raw(&self, path: &str) -> Result<Response> {
        let (url, req) = self.request(Method::GET, path, true)?;
        self.send(req, &url).await
    }

    pub(super) async fn post<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let (url, req) = self.request(Method::POST, path, true)?;
        self.send_json(req.json(body), &url).await
    }

    /// x-organization-id ヘッダーなしでPOSTリクエストを発行する。
    /// 組織作成など、まだ対象組織が存在しない操作で使用。
    pub(super) async fn post_without_org<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let (url, req) = self.request(Method::POST, path, false)?;
        self.send_json(req.json(body), &url).await
    }

    /// DELETE with JSON body. Returns no response body (204 No Content).
    pub(super) async fn delete_with_body<B: Serialize>(&self, path: &str, body: &B) -> Result<()> {
        let (url, req) = self.request(Method::DELETE, path, true)?;
        self.send_no_content(req.json(body), &url).await
    }

    pub(super) async fn patch<T: DeserializeOwned, B: Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let (url, req) = self.request(Method::PATCH, path, true)?;
        self.send_json(req.json(body), &url).await
    }

    /// POST with JSON body, expects 204 No Content response (no body parsing).
    pub(super) async fn post_no_content<B: Serialize>(&self, path: &str, body: &B) -> Result<()> {
        let (url, req) = self.request(Method::POST, path, true)?;
        self.send_no_content(req.json(body), &url).await
    }

    /// POST with no request body, expects JSON response.
    pub(super) async fn post_empty<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let (url, req) = self.request(Method::POST, path, true)?;
        self.send_json(req, &url).await
    }

    /// POST with no request body, expects 204 No Content response.
    pub(super) async fn post_empty_no_content(&self, path: &str) -> Result<()> {
        let (url, req) = self.request(Method::POST, path, true)?;
        self.send_no_content(req, &url).await
    }

    /// PATCH with no request body, expects JSON response (used for resolve/unresolve).
    pub(super) async fn patch_empty<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let (url, req) = self.request(Method::PATCH, path, true)?;
        self.send_json(req, &url).await
    }

    /// PUT with JSON body and JSON response.
    pub(super) async fn put<T: DeserializeOwned, B: Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let (url, req) = self.request(Method::PUT, path, true)?;
        self.send_json(req.json(body), &url).await
    }

    /// PUT with JSON body plus request-specific headers, and JSON response.
    pub(super) async fn put_with_headers<T: DeserializeOwned, B: Serialize>(
        &self,
        path: &str,
        body: &B,
        headers: HeaderMap,
    ) -> Result<T> {
        let (url, req) = self.request(Method::PUT, path, true)?;
        self.send_json(req.json(body).headers(headers), &url).await
    }

    /// PUT with JSON body, expects 204 No Content response.
    pub(super) async fn put_no_content<B: Serialize>(&self, path: &str, body: &B) -> Result<()> {
        let (url, req) = self.request(Method::PUT, path, true)?;
        self.send_no_content(req.json(body), &url).await
    }

    /// PUT with no request body, expects 204 No Content response.
    pub(super) async fn put_empty_no_content(&self, path: &str) -> Result<()> {
        let (url, req) = self.request(Method::PUT, path, true)?;
        self.send_no_content(req, &url).await
    }

    /// PATCH with JSON body, expects 204 No Content response.
    pub(super) async fn patch_no_content<B: Serialize>(&self, path: &str, body: &B) -> Result<()> {
        let (url, req) = self.request(Method::PATCH, path, true)?;
        self.send_no_content(req.json(body), &url).await
    }

    /// DELETE with no request body, expects 204 No Content response.
    pub(super) async fn delete_no_body(&self, path: &str) -> Result<()> {
        let (url, req) = self.request(Method::DELETE, path, true)?;
        self.send_no_content(req, &url).await
    }

    /// DELETE with no request body, expects a JSON response body (unlike
    /// `delete_no_body`; used by endpoints that return a status payload on
    /// deletion, e.g. the goal activity report schedule).
    pub(super) async fn delete_json<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let (url, req) = self.request(Method::DELETE, path, true)?;
        self.send_json(req, &url).await
    }

    /// PUT with a raw binary body (e.g. organization logo upload), expects JSON response.
    /// The backend reads the request body directly as the uploaded file, so this
    /// sends the bytes as-is with an explicit `Content-Type`.
    pub(super) async fn put_bytes<T: DeserializeOwned>(
        &self,
        path: &str,
        bytes: Vec<u8>,
        content_type: &str,
    ) -> Result<T> {
        let (url, req) = self.request(Method::PUT, path, true)?;
        let req = req
            .header(reqwest::header::CONTENT_TYPE, content_type.to_string())
            .body(bytes);
        self.send_json(req, &url).await
    }

    /// POST a `multipart/form-data` body directly to our own API (unlike
    /// `upload_attachment`, which posts to a third-party presigned URL).
    /// Used by endpoints that accept a raw file upload alongside auth headers,
    /// e.g. meeting-note audio transcription.
    pub(super) async fn post_multipart<T: DeserializeOwned>(
        &self,
        path: &str,
        form: reqwest::multipart::Form,
    ) -> Result<T> {
        let (url, req) = self.request(Method::POST, path, true)?;
        self.send_json(req.multipart(form), &url).await
    }

    /// POST a JSON body to a server-sent-events endpoint, returning the raw
    /// `Response` for the caller to consume as a byte stream. Mirrors
    /// `get_stream`, but for endpoints (e.g. mode-specific AI chat) whose SSE stream
    /// is initiated with a POST + JSON payload rather than a GET.
    pub(super) async fn post_stream<B: Serialize>(&self, path: &str, body: &B) -> Result<Response> {
        let (url, req) = self.request(Method::POST, path, true)?;
        let req = req
            .json(body)
            .timeout(Duration::from_secs(EVENT_STREAM_TIMEOUT_SECS));
        self.send(req, &url).await
    }
}

fn request_path(url: &str) -> String {
    Url::parse(url)
        .map(|parsed| parsed.path().to_string())
        .unwrap_or_else(|_| "<unknown>".to_string())
}

fn request_trace_context(headers: &HeaderMap) -> String {
    const DIAGNOSTIC_HEADERS: &[&str] = &[
        "cf-ray",
        "x-amz-cf-id",
        "x-amz-cf-pop",
        "x-amzn-trace-id",
        "x-amzn-requestid",
        "x-request-id",
        "request-id",
        "server",
        "via",
        "date",
    ];

    let values = DIAGNOSTIC_HEADERS
        .iter()
        .filter_map(|name| {
            let value = headers.get(*name)?.to_str().ok()?.trim();
            if value.is_empty()
                || value.len() > 160
                || !value
                    .bytes()
                    .all(|byte| byte.is_ascii_graphic() || byte == b' ')
            {
                return None;
            }
            Some(format!("{name}={value}"))
        })
        .collect::<Vec<_>>();

    if values.is_empty() {
        String::new()
    } else {
        format!("; edge diagnostics: {}", values.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        API_RESOLVE_ENV, ApiClient, DEFAULT_HTTP_TIMEOUT_SECS, body_snippet,
        http_timeout_from_env_value, parse_dns_override_addrs, request_path, request_trace_context,
        send_failure_context,
    };
    use reqwest::StatusCode;
    use reqwest::header::HeaderMap;
    use std::fs;
    use std::net::SocketAddr;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    fn collect_rust_sources(directory: &Path, files: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect_rust_sources(&path, files);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }

    #[test]
    fn retired_legacy_tools_api_path_is_absent_from_source() {
        const LEGACY_ORGANIZATION_PREFIX: &str = "/api/v1/team/organizations/";
        const LEGACY_TOOLS_SEGMENT: &str = "/tools";
        let mut files = Vec::new();
        collect_rust_sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );

        let offenders: Vec<_> = files
            .into_iter()
            .filter(|path| {
                fs::read_to_string(path).unwrap().lines().any(|line| {
                    line.contains(LEGACY_ORGANIZATION_PREFIX) && line.contains(LEGACY_TOOLS_SEGMENT)
                })
            })
            .collect();

        assert!(
            offenders.is_empty(),
            "legacy Tools API paths: {offenders:?}"
        );
    }

    #[test]
    fn legacy_comment_routes_are_centralized_in_the_compatibility_client() {
        let source_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let allowed = source_root.join("api/client/comment.rs");
        let legacy_prefix = ["/api/v1/team", "/comments"].concat();
        let mut files = Vec::new();
        collect_rust_sources(&source_root, &mut files);

        let offenders: Vec<_> = files
            .into_iter()
            .filter(|path| path != &allowed)
            .filter(|path| fs::read_to_string(path).unwrap().contains(&legacy_prefix))
            .collect();

        assert!(
            offenders.is_empty(),
            "legacy comment routes must stay behind the v2-first compatibility client: {offenders:?}"
        );
    }

    #[test]
    fn http_timeout_uses_default_without_valid_override() {
        assert_eq!(
            http_timeout_from_env_value(None),
            Duration::from_secs(DEFAULT_HTTP_TIMEOUT_SECS)
        );
        assert_eq!(
            http_timeout_from_env_value(Some("")),
            Duration::from_secs(DEFAULT_HTTP_TIMEOUT_SECS)
        );
        assert_eq!(
            http_timeout_from_env_value(Some("0")),
            Duration::from_secs(DEFAULT_HTTP_TIMEOUT_SECS)
        );
        assert_eq!(
            http_timeout_from_env_value(Some("abc")),
            Duration::from_secs(DEFAULT_HTTP_TIMEOUT_SECS)
        );
    }

    #[test]
    fn http_timeout_accepts_positive_seconds_override() {
        assert_eq!(
            http_timeout_from_env_value(Some("15")),
            Duration::from_secs(15)
        );
    }

    #[test]
    fn body_snippet_truncates_and_flattens_newlines() {
        let long = "a".repeat(200);
        let snippet = body_snippet(long.as_bytes());
        assert_eq!(snippet.chars().count(), 161); // 160 chars + ellipsis
        assert!(snippet.ends_with('…'));

        assert_eq!(body_snippet(b"line1\nline2\r\n"), "line1line2");
        assert_eq!(body_snippet(b""), "<empty>");
    }

    #[test]
    fn parse_json_bytes_reports_body_snippet_on_mismatch() {
        let err = ApiClient::parse_json_bytes::<serde_json::Value>(
            b"<html>WAF challenge</html>",
            "https://example.com/api",
        )
        .unwrap_err();
        let message = format!("{err:#}");
        assert!(message.contains("Failed to parse response from https://example.com/api"));
        assert!(message.contains("<html>WAF challenge</html>"));
    }

    #[test]
    fn parse_json_bytes_reports_truncated_body() {
        // ローリングデプロイ中の切断で途中までしか届かなかったボディを想定
        let err = ApiClient::parse_json_bytes::<serde_json::Value>(
            br#"{"data":{"members":[{"id":"x"#,
            "https://example.com/api",
        )
        .unwrap_err();
        let message = format!("{err:#}");
        assert!(message.contains(r#"{"data":{"members":[{"id":"x"#));
        // 根本原因(serde)がチェーンに残ること
        assert!(message.contains("EOF") || message.contains("eof"));
    }

    #[test]
    fn is_not_found_error_matches_only_404() {
        let not_found = ApiClient::api_error(
            StatusCode::NOT_FOUND,
            r#"{"error":"目標が見つかりません"}"#,
            Some("application/json"),
        );
        let forbidden = ApiClient::api_error(StatusCode::FORBIDDEN, "denied", None);

        assert!(super::is_not_found_error(&not_found));
        assert!(!super::is_not_found_error(&forbidden));
    }

    #[test]
    fn api_error_keeps_existing_auth_hint() {
        let err = ApiClient::api_error(
            StatusCode::UNAUTHORIZED,
            "AUTH_INVALID_API_KEY",
            Some("application/json"),
        );
        let message = err.to_string();

        assert!(message.contains("API error (401 Unauthorized): AUTH_INVALID_API_KEY"));
        assert!(message.contains("Run: addness login"));
    }

    #[test]
    fn api_error_hints_api_key_scope_forbidden() {
        let err = ApiClient::api_error(
            StatusCode::FORBIDDEN,
            r#"{"code":"AUTH_API_KEY_SCOPE_FORBIDDEN"}"#,
            Some("application/json"),
        );
        let message = err.to_string();

        assert!(message.contains("スコープでは呼び出せません"));
        assert!(message.contains("addness api-key create"));
    }

    #[test]
    fn api_error_hints_update_for_organization_path_header_mismatch() {
        let err = ApiClient::api_error(
            StatusCode::BAD_REQUEST,
            r#"{"error":"organization path and header must match"}"#,
            Some("application/json"),
        );
        let message = err.to_string();

        assert!(message.contains("URLの組織とX-Organization-IDの組織が違います"));
        assert!(message.contains("Run: addness update"));
        assert!(message.contains("addness org switch"));
    }

    #[test]
    fn api_error_explains_api_key_bound_to_another_organization() {
        let err = ApiClient::api_error(
            StatusCode::FORBIDDEN,
            r#"{"code":"AUTH_API_KEY_ORG_MISMATCH","details":"API key is bound to another organization","error":"API key is bound to another organization"}"#,
            Some("application/json"),
        );
        let message = err.to_string();

        assert!(message.contains("API Keyを作った組織でしか使えません"));
        assert!(message.contains("addness org switch <組織ID> のあと addness login"));
        assert!(!message.contains("OWNER"));
    }

    #[test]
    fn api_error_hints_update_for_verified_organization_mismatch() {
        let err = ApiClient::api_error(
            StatusCode::FORBIDDEN,
            r#"{"code":"AUTH_ORGANIZATION_MISMATCH","details":"organization path does not match the verified organization","error":"organization path does not match the verified organization"}"#,
            Some("application/json"),
        );
        let message = err.to_string();

        assert!(message.contains("URLの組織とX-Organization-IDの組織が違います"));
        assert!(!message.contains("OWNER"));
    }

    #[test]
    fn api_error_explains_inactive_subscription_without_role_hint() {
        let err = ApiClient::api_error(
            StatusCode::FORBIDDEN,
            r#"{"error":"Service not available"}"#,
            Some("application/json"),
        );
        let message = err.to_string();

        assert!(message.contains("契約が有効でない"));
        assert!(!message.contains("OWNER"));
    }

    #[test]
    fn api_error_hints_clerk_only_endpoints() {
        let err = ApiClient::api_error(
            StatusCode::FORBIDDEN,
            r#"{"code":"AUTH_CLERK_ONLY"}"#,
            Some("application/json"),
        );
        let message = err.to_string();

        assert!(message.contains("ブラウザ（Clerk）認証専用"));
    }

    #[test]
    fn api_error_classifies_non_json_forbidden_as_waf_without_role_hint() {
        let err = ApiClient::api_error(
            StatusCode::FORBIDDEN,
            "<html><body>blocked</body></html>",
            Some("text/html; charset=utf-8"),
        );
        let message = err.to_string();

        assert!(message.contains("WAFまたはセキュリティルール"));
        assert!(message.contains("OWNER/EDITOR権限を変更しても解決しません"));
        assert!(message.contains("non-JSON response body omitted"));
        assert!(!message.contains("<html>"));
        assert!(!message.contains("対象ゴールに OWNER または EDITOR"));
    }

    #[test]
    fn api_error_explains_unregistered_routes() {
        let err = ApiClient::api_error(
            StatusCode::NOT_FOUND,
            "404 page not found",
            Some("text/plain"),
        );
        let message = err.to_string();

        assert!(message.contains("このルートがありません"));
        assert!(message.contains("addness status --json"));
    }

    #[test]
    fn api_error_explains_removed_recurring_generation() {
        let err = ApiClient::api_error(
            StatusCode::GONE,
            r#"{"code":"RECURRING_GENERATION_REMOVED"}"#,
            Some("application/json"),
        );
        let message = err.to_string();

        assert!(message.contains("テンプレートのルーティン"));
        assert!(message.contains("addness today planned --help"));
    }

    #[test]
    fn request_path_omits_query_parameters() {
        assert_eq!(
            request_path("https://api.example.test/api/v2/search?q=private"),
            "/api/v2/search"
        );
    }

    #[test]
    fn request_trace_context_includes_only_safe_diagnostic_headers() {
        let mut headers = HeaderMap::new();
        headers.insert("cf-ray", "7ab123-lax".parse().unwrap());
        headers.insert("x-request-id", "trace-42".parse().unwrap());
        headers.insert("server", "cloudflare".parse().unwrap());
        headers.insert("set-cookie", "session=private".parse().unwrap());

        assert_eq!(
            request_trace_context(&headers),
            "; edge diagnostics: cf-ray=7ab123-lax, x-request-id=trace-42, server=cloudflare"
        );
    }

    #[test]
    fn dns_override_accepts_plain_ip_for_base_host() {
        let addrs = parse_dns_override_addrs("54.248.80.181", "vt.api.addness.com", 443).unwrap();

        assert_eq!(
            addrs,
            vec!["54.248.80.181:443".parse::<SocketAddr>().unwrap()]
        );
    }

    #[test]
    fn dns_override_filters_host_mapping() {
        let addrs = parse_dns_override_addrs(
            "other.example=10.0.0.1,vt.api.addness.com=54.248.80.181:8443",
            "vt.api.addness.com",
            443,
        )
        .unwrap();

        assert_eq!(
            addrs,
            vec!["54.248.80.181:8443".parse::<SocketAddr>().unwrap()]
        );
    }

    #[test]
    fn dns_override_rejects_invalid_address() {
        let err = parse_dns_override_addrs("not-an-ip", "vt.api.addness.com", 443)
            .unwrap_err()
            .to_string();

        assert!(err.contains("Invalid ADDNESS_API_RESOLVE address"));
    }

    #[test]
    fn send_failure_context_mentions_dns_override_env() {
        let context = send_failure_context("https://vt.api.addness.com/api/v2/objectives", 3);

        assert!(context.contains(API_RESOLVE_ENV));
        assert!(context.contains("after 3 attempt"));
    }
}
