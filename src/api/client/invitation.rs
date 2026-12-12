use anyhow::Result;
use serde_json::Value;

use crate::api::{
    ApiClient, ApiResponse, CreateInvitationsRequest, CreateInviteLinkRequest, Invitation,
    InvitationsData, InviteLink,
};

impl ApiClient {
    pub async fn create_invitations(
        &self,
        org_id: &str,
        emails: Vec<String>,
    ) -> Result<ApiResponse<InvitationsData>> {
        let path = format!("/api/v2/organizations/{org_id}/invitations");
        let body = CreateInvitationsRequest { emails };
        self.scoped_to(org_id).post(&path, &body).await
    }

    pub async fn resend_invitation(
        &self,
        org_id: &str,
        invitation_id: &str,
    ) -> Result<ApiResponse<Invitation>> {
        let path = format!("/api/v2/organizations/{org_id}/invitations/{invitation_id}/resend");
        self.scoped_to(org_id).post_empty(&path).await
    }

    pub async fn revoke_invitation(&self, org_id: &str, invitation_id: &str) -> Result<()> {
        let path = format!("/api/v2/organizations/{org_id}/invitations/{invitation_id}");
        self.scoped_to(org_id).delete_no_body(&path).await
    }

    pub async fn create_invite_link(
        &self,
        org_id: &str,
        code: &str,
        max_uses: Option<i32>,
        expires_at: Option<String>,
        is_external: bool,
    ) -> Result<ApiResponse<InviteLink>> {
        let path = format!("/api/v2/organizations/{org_id}/invite-links");
        let body = CreateInviteLinkRequest {
            code: code.to_string(),
            max_uses,
            expires_at,
            is_external,
        };
        self.keyed_to(org_id)?.post(&path, &body).await
    }

    pub async fn deactivate_invite_link(&self, org_id: &str, link_id: &str) -> Result<()> {
        let path = format!("/api/v2/organizations/{org_id}/invite-links/{link_id}");
        self.scoped_to(org_id).delete_no_body(&path).await
    }

    /// GET /api/v2/organizations/:id/invite-links
    /// Response shape isn't modeled to `InviteLink` (unlike `create_invite_link`)
    /// because the list payload hasn't been confirmed to match that struct;
    /// surfaced as raw JSON like the other read-only `Value` endpoints.
    pub async fn list_invite_links(&self, org_id: &str) -> Result<Value> {
        let path = format!("/api/v2/organizations/{org_id}/invite-links");
        let resp: ApiResponse<Value> = self.keyed_to(org_id)?.get(&path).await?;
        Ok(resp.data)
    }

    /// GET /api/v2/invitations/:token
    /// Public preview endpoint: no auth/organization header required.
    pub async fn preview_invitation(&self, token: &str) -> Result<Value> {
        let path = format!("/api/v2/invitations/{token}");
        let resp: ApiResponse<Value> = self.get_without_org(&path).await?;
        Ok(resp.data)
    }

    /// GET /api/v2/organizations/:id/invited-members?status=
    pub async fn list_invited_members(&self, org_id: &str, status: Option<&str>) -> Result<Value> {
        let suffix = match status {
            Some(status) => format!("?status={status}"),
            None => String::new(),
        };
        let path = format!("/api/v2/organizations/{org_id}/invited-members{suffix}");
        let resp: ApiResponse<Value> = self.keyed_to(org_id)?.get(&path).await?;
        Ok(resp.data)
    }

    /// GET /api/v2/organizations/:id/invitation-overview
    pub async fn get_invitation_overview(&self, org_id: &str) -> Result<Value> {
        let path = format!("/api/v2/organizations/{org_id}/invitation-overview");
        let resp: ApiResponse<Value> = self.keyed_to(org_id)?.get(&path).await?;
        Ok(resp.data)
    }
}

#[cfg(test)]
mod tests {
    use crate::api::client::ListNotificationsParams;
    use crate::api::client::test_support::{assert_requests_use_path_organization, server};

    const OTHER_ORG: &str = "11111111-2222-3333-4444-555555555555";

    // 招待（go-api がすでに path とヘッダーの照合を掛けている）と通知の口も、ヘッダーを path の組織にそろえる。
    #[tokio::test]
    async fn invitation_and_notification_routes_send_the_path_organization_in_the_header() {
        let replies = (0..14)
            .map(|_| ("200 OK\r\nContent-Type: application/json", "{}".to_string()))
            .collect();
        let (client, task) = server(replies);
        let org = OTHER_ORG;
        let ids = vec!["n-1".to_string()];
        let _ = client
            .create_invitations(org, vec!["a@example.test".to_string()])
            .await;
        let _ = client.resend_invitation(org, "inv-1").await;
        let _ = client.revoke_invitation(org, "inv-1").await;
        let _ = client
            .create_invite_link(org, "code", None, None, false)
            .await;
        let _ = client.deactivate_invite_link(org, "link-1").await;
        let _ = client.list_invite_links(org).await;
        let _ = client.list_invited_members(org, None).await;
        let _ = client.get_invitation_overview(org).await;
        let _ = client
            .list_notifications(org, ListNotificationsParams::default())
            .await;
        let _ = client.count_notifications(org, &[]).await;
        let _ = client.count_notifications_by_goal(org).await;
        let _ = client.mark_notifications_read(org, &ids).await;
        let _ = client.mark_notifications_unread(org, &ids).await;
        let _ = client.mark_all_notifications_read(org).await;

        let requests = task.join().unwrap();
        assert_requests_use_path_organization(
            &requests,
            OTHER_ORG,
            &[
                ("POST", "invitations"),
                ("POST", "invitations/inv-1/resend"),
                ("DELETE", "invitations/inv-1"),
                ("POST", "invite-links"),
                ("DELETE", "invite-links/link-1"),
                ("GET", "invite-links"),
                ("GET", "invited-members"),
                ("GET", "invitation-overview"),
                ("GET", "notifications"),
                ("GET", "notifications/count"),
                ("GET", "notifications/counts-by-objective"),
                ("POST", "notifications/mark-read"),
                ("POST", "notifications/mark-unread"),
                ("POST", "notifications/mark-all-read"),
            ],
        );
    }
}
