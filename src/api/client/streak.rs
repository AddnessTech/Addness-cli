use crate::api::{
    ApiClient, ApiResponse, FreezeResult, PublicStreakResponse, ReviveResult, Streak,
    StreakShareLink, StreakShareStatus,
};
use anyhow::Result;

impl ApiClient {
    pub async fn get_streak(
        &self,
        org_id: &str,
        member_id: &str,
        days: Option<u32>,
    ) -> Result<Streak> {
        let suffix = match days {
            Some(days) => format!("?days={days}"),
            None => String::new(),
        };
        let path = format!("/api/v2/organizations/{org_id}/members/{member_id}/streak{suffix}");
        let resp: ApiResponse<Streak> = self.scoped_to(org_id).get(&path).await?;
        Ok(resp.data)
    }

    pub async fn get_streak_share_status(
        &self,
        org_id: &str,
        member_id: &str,
    ) -> Result<StreakShareStatus> {
        let path = format!("/api/v2/organizations/{org_id}/members/{member_id}/streak/share");
        let resp: ApiResponse<StreakShareStatus> = self.scoped_to(org_id).get(&path).await?;
        Ok(resp.data)
    }

    pub async fn create_streak_share_link(
        &self,
        org_id: &str,
        member_id: &str,
    ) -> Result<StreakShareLink> {
        let path = format!("/api/v2/organizations/{org_id}/members/{member_id}/streak/share");
        let resp: ApiResponse<StreakShareLink> = self.scoped_to(org_id).post_empty(&path).await?;
        Ok(resp.data)
    }

    pub async fn revoke_streak_share_link(&self, org_id: &str, member_id: &str) -> Result<()> {
        let path = format!("/api/v2/organizations/{org_id}/members/{member_id}/streak/share");
        self.scoped_to(org_id).delete_no_body(&path).await
    }

    pub async fn freeze_streak(&self, org_id: &str, member_id: &str) -> Result<FreezeResult> {
        let path = format!("/api/v2/organizations/{org_id}/members/{member_id}/streak/freeze");
        let resp: ApiResponse<FreezeResult> = self.scoped_to(org_id).post_empty(&path).await?;
        Ok(resp.data)
    }

    pub async fn unfreeze_streak(&self, org_id: &str, member_id: &str) -> Result<()> {
        let path = format!("/api/v2/organizations/{org_id}/members/{member_id}/streak/freeze");
        self.scoped_to(org_id).delete_no_body(&path).await
    }

    pub async fn revive_streak(&self, org_id: &str, member_id: &str) -> Result<ReviveResult> {
        let path = format!("/api/v2/organizations/{org_id}/members/{member_id}/streak/revive");
        let resp: ApiResponse<ReviveResult> = self.scoped_to(org_id).post_empty(&path).await?;
        Ok(resp.data)
    }

    /// 共有トークンによる公開ストリーク取得。認証不要のエンドポイントだが、
    /// 他コマンドと同じ認証済みクライアント経由で呼び出しても問題ない
    /// （サーバー側はこのルートに認証ミドルウェアを適用していない）。
    pub async fn get_public_streak(&self, token: &str) -> Result<PublicStreakResponse> {
        let path = format!("/api/v1/public/streaks/{token}");
        self.get_without_org(&path).await
    }
}

#[cfg(test)]
mod tests {
    use crate::api::client::test_support::{assert_requests_use_path_organization, server};

    const OTHER_ORG: &str = "11111111-2222-3333-4444-555555555555";

    // ストリークの口も、今の組織（test-org）と別の組織を path に入れた時はヘッダーを path にそろえる。
    #[tokio::test]
    async fn streak_routes_send_the_path_organization_in_the_header() {
        let replies = (0..7)
            .map(|_| ("200 OK\r\nContent-Type: application/json", "{}".to_string()))
            .collect();
        let (client, task) = server(replies);
        let org = OTHER_ORG;
        let _ = client.get_streak(org, "member-1", None).await;
        let _ = client.get_streak_share_status(org, "member-1").await;
        let _ = client.create_streak_share_link(org, "member-1").await;
        let _ = client.revoke_streak_share_link(org, "member-1").await;
        let _ = client.freeze_streak(org, "member-1").await;
        let _ = client.unfreeze_streak(org, "member-1").await;
        let _ = client.revive_streak(org, "member-1").await;

        let requests = task.join().unwrap();
        assert_requests_use_path_organization(
            &requests,
            OTHER_ORG,
            &[
                ("GET", "members/member-1/streak"),
                ("GET", "members/member-1/streak/share"),
                ("POST", "members/member-1/streak/share"),
                ("DELETE", "members/member-1/streak/share"),
                ("POST", "members/member-1/streak/freeze"),
                ("DELETE", "members/member-1/streak/freeze"),
                ("POST", "members/member-1/streak/revive"),
            ],
        );
    }
}
