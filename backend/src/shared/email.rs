use std::time::Duration;

use reqwest::Client;
use serde::Serialize;

use crate::config::{AppEnv, EmailSettings};
use crate::shared::{AppError, AppResult};

/// Transactional email service powered by the Resend HTTP API (`POST /emails`).
///
/// In `development` mode without a configured `RESEND_API_KEY`, emails are logged
/// with their verification or reset links so developers can test flows end-to-end.
#[derive(Debug, Clone)]
pub struct EmailService {
    http: Client,
    env: AppEnv,
    settings: EmailSettings,
}

#[derive(Debug, Serialize)]
struct ResendEmailPayload<'a> {
    from: &'a str,
    to: [&'a str; 1],
    subject: &'a str,
    html: &'a str,
    text: &'a str,
}

impl EmailService {
    pub fn new(env: AppEnv, settings: EmailSettings) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            http,
            env,
            settings,
        }
    }

    pub fn is_configured(&self) -> bool {
        self.settings
            .resend_api_key
            .as_deref()
            .is_some_and(|k| !k.trim().is_empty())
    }

    pub fn build_verification_url(&self, raw_token: &str) -> String {
        format!(
            "{}/verify-email?token={}",
            self.settings.app_base_url, raw_token
        )
    }

    pub fn build_password_reset_url(&self, raw_token: &str) -> String {
        format!(
            "{}/reset-password?token={}",
            self.settings.app_base_url, raw_token
        )
    }

    /// Send an email verification link to a newly registered or pending customer.
    pub async fn send_email_verification(
        &self,
        to_email: &str,
        recipient_name: &str,
        raw_token: &str,
        ttl_hours: u64,
    ) -> AppResult<()> {
        let verify_url = self.build_verification_url(raw_token);
        let safe_name = escape_html(recipient_name);
        let safe_url = escape_html(&verify_url);
        let safe_token = escape_html(raw_token);

        let subject = "Verify your Verizon Auction Management account";
        let html = format!(
            r#"<!DOCTYPE html>
<html lang="en">
<body style="margin:0;padding:24px;background-color:#f5f5f7;font-family:-apple-system,BlinkMacSystemFont,'SF Pro Text','Segoe UI',Roboto,Helvetica,Arial,sans-serif;color:#1d1d1f;">
  <table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="max-width:560px;margin:0 auto;background-color:#ffffff;">
    <tr>
      <td style="padding:32px;">
        <p style="margin:0 0 12px 0;font-size:12px;font-weight:600;letter-spacing:0.06em;text-transform:uppercase;color:#636366;">Verizon Auction Management Platform</p>
        <h1 style="margin:0 0 16px 0;font-size:22px;font-weight:600;line-height:1.25;color:#1d1d1f;">Verify your email address</h1>
        <p style="margin:0 0 16px 0;font-size:15px;line-height:1.6;color:#1d1d1f;">Hello {safe_name},</p>
        <p style="margin:0 0 24px 0;font-size:15px;line-height:1.6;color:#636366;">Complete your account registration by confirming your email address. This link expires in {ttl_hours} hours.</p>
        <p style="margin:0 0 24px 0;">
          <a href="{safe_url}" style="display:inline-block;padding:12px 24px;background-color:#0071e3;color:#ffffff;font-size:14px;font-weight:600;text-decoration:none;">Verify Email Address</a>
        </p>
        <p style="margin:0 0 8px 0;font-size:12px;color:#636366;">Or paste this verification token directly on the verification screen:</p>
        <p style="margin:0 0 24px 0;padding:12px;background-color:#f5f5f7;font-family:'SF Mono',ui-monospace,Menlo,monospace;font-size:12px;word-break:break-all;color:#1d1d1f;">{safe_token}</p>
        <p style="margin:0;font-size:12px;line-height:1.5;color:#636366;">If you did not create an account, you can safely ignore this email.</p>
      </td>
    </tr>
  </table>
</body>
</html>"#
        );

        let text = format!(
            "Verizon Auction Management Platform\n\n\
             Hello {recipient_name},\n\n\
             Verify your email address to activate your account (expires in {ttl_hours} hours):\n\
             {verify_url}\n\n\
             Verification token: {raw_token}\n\n\
             If you did not create an account, you can safely ignore this message."
        );

        self.send_via_resend(to_email, subject, &html, &text, Some(&verify_url))
            .await
    }

    /// Send a password reset link to an existing user.
    pub async fn send_password_reset(
        &self,
        to_email: &str,
        recipient_name: &str,
        raw_token: &str,
        ttl_minutes: u64,
    ) -> AppResult<()> {
        let reset_url = self.build_password_reset_url(raw_token);
        let safe_name = escape_html(recipient_name);
        let safe_url = escape_html(&reset_url);
        let safe_token = escape_html(raw_token);

        let subject = "Reset your Verizon Auction Management password";
        let html = format!(
            r#"<!DOCTYPE html>
<html lang="en">
<body style="margin:0;padding:24px;background-color:#f5f5f7;font-family:-apple-system,BlinkMacSystemFont,'SF Pro Text','Segoe UI',Roboto,Helvetica,Arial,sans-serif;color:#1d1d1f;">
  <table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="max-width:560px;margin:0 auto;background-color:#ffffff;">
    <tr>
      <td style="padding:32px;">
        <p style="margin:0 0 12px 0;font-size:12px;font-weight:600;letter-spacing:0.06em;text-transform:uppercase;color:#636366;">Verizon Auction Management Platform</p>
        <h1 style="margin:0 0 16px 0;font-size:22px;font-weight:600;line-height:1.25;color:#1d1d1f;">Password reset requested</h1>
        <p style="margin:0 0 16px 0;font-size:15px;line-height:1.6;color:#1d1d1f;">Hello {safe_name},</p>
        <p style="margin:0 0 24px 0;font-size:15px;line-height:1.6;color:#636366;">Use the button below to choose a new password. This single-use link expires in {ttl_minutes} minutes.</p>
        <p style="margin:0 0 24px 0;">
          <a href="{safe_url}" style="display:inline-block;padding:12px 24px;background-color:#0071e3;color:#ffffff;font-size:14px;font-weight:600;text-decoration:none;">Reset Password</a>
        </p>
        <p style="margin:0 0 8px 0;font-size:12px;color:#636366;">Or enter this single-use reset token manually:</p>
        <p style="margin:0 0 24px 0;padding:12px;background-color:#f5f5f7;font-family:'SF Mono',ui-monospace,Menlo,monospace;font-size:12px;word-break:break-all;color:#1d1d1f;">{safe_token}</p>
        <p style="margin:0;font-size:12px;line-height:1.5;color:#636366;">If you did not request a password reset, no changes have been made to your account.</p>
      </td>
    </tr>
  </table>
</body>
</html>"#
        );

        let text = format!(
            "Verizon Auction Management Platform\n\n\
             Hello {recipient_name},\n\n\
             Reset your password using the single-use link below (expires in {ttl_minutes} minutes):\n\
             {reset_url}\n\n\
             Reset token: {raw_token}\n\n\
             If you did not request a password reset, you can safely ignore this message."
        );

        self.send_via_resend(to_email, subject, &html, &text, Some(&reset_url))
            .await
    }

    /// Send a password reset link triggered by a platform administrator.
    pub async fn send_admin_password_reset(
        &self,
        to_email: &str,
        recipient_name: &str,
        raw_token: &str,
        ttl_minutes: u64,
    ) -> AppResult<()> {
        let reset_url = self.build_password_reset_url(raw_token);
        let safe_name = escape_html(recipient_name);
        let safe_url = escape_html(&reset_url);
        let safe_token = escape_html(raw_token);

        let subject = "Administrator-initiated password reset — Verizon Auctions";
        let html = format!(
            r#"<!DOCTYPE html>
<html lang="en">
<body style="margin:0;padding:24px;background-color:#f5f5f7;font-family:-apple-system,BlinkMacSystemFont,'SF Pro Text','Segoe UI',Roboto,Helvetica,Arial,sans-serif;color:#1d1d1f;">
  <table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="max-width:560px;margin:0 auto;background-color:#ffffff;">
    <tr>
      <td style="padding:32px;">
        <p style="margin:0 0 12px 0;font-size:12px;font-weight:600;letter-spacing:0.06em;text-transform:uppercase;color:#636366;">Verizon Auction Management Platform</p>
        <h1 style="margin:0 0 16px 0;font-size:22px;font-weight:600;line-height:1.25;color:#1d1d1f;">Reset your account password</h1>
        <p style="margin:0 0 16px 0;font-size:15px;line-height:1.6;color:#1d1d1f;">Hello {safe_name},</p>
        <p style="margin:0 0 24px 0;font-size:15px;line-height:1.6;color:#636366;">A platform administrator has issued a password reset link for your account. Use the button below to choose a new password. This single-use link expires in {ttl_minutes} minutes.</p>
        <p style="margin:0 0 24px 0;">
          <a href="{safe_url}" style="display:inline-block;padding:12px 24px;background-color:#0071e3;color:#ffffff;font-size:14px;font-weight:600;text-decoration:none;">Set New Password</a>
        </p>
        <p style="margin:0 0 8px 0;font-size:12px;color:#636366;">Or paste this single-use reset token on the reset screen:</p>
        <p style="margin:0 0 24px 0;padding:12px;background-color:#f5f5f7;font-family:'SF Mono',ui-monospace,Menlo,monospace;font-size:12px;word-break:break-all;color:#1d1d1f;">{safe_token}</p>
        <p style="margin:0;font-size:12px;line-height:1.5;color:#636366;">If you were not expecting this email, contact your platform administrator immediately.</p>
      </td>
    </tr>
  </table>
</body>
</html>"#
        );

        let text = format!(
            "Verizon Auction Management Platform\n\n\
             Hello {recipient_name},\n\n\
             A platform administrator initiated a password reset for your account (expires in {ttl_minutes} minutes):\n\
             {reset_url}\n\n\
             Reset token: {raw_token}\n\n\
             If you were not expecting this message, please contact your administrator."
        );

        self.send_via_resend(to_email, subject, &html, &text, Some(&reset_url))
            .await
    }

    /// Notify a user via Resend when an administrator suspends or reactivates their account.
    pub async fn send_account_status_notification(
        &self,
        to_email: &str,
        recipient_name: &str,
        new_status: &str,
        reason: Option<&str>,
    ) -> AppResult<()> {
        let login_url = format!("{}/login", self.settings.app_base_url);
        let safe_name = escape_html(recipient_name);
        let safe_login_url = escape_html(&login_url);
        let cleaned_reason = reason.map(str::trim).filter(|r| !r.is_empty());

        let (subject, heading, intro, cta_html, cta_text) = match new_status {
            "suspended" => (
                "Your Verizon Auction Management account has been suspended",
                "Account suspended",
                "An administrator has suspended your account and ended all active sessions. You will not be able to sign in or submit bids until your account is reactivated.",
                String::new(),
                String::new(),
            ),
            _ => (
                "Your Verizon Auction Management account is active",
                "Account activated",
                "An administrator has activated your account. You can now sign in and access authorized auctions.",
                format!(
                    r#"<p style="margin:0 0 24px 0;"><a href="{safe_login_url}" style="display:inline-block;padding:12px 24px;background-color:#0071e3;color:#ffffff;font-size:14px;font-weight:600;text-decoration:none;">Sign In to Portal</a></p>"#
                ),
                format!("\nSign in here: {login_url}\n"),
            ),
        };

        let reason_html = match cleaned_reason {
            Some(r) => {
                let safe_reason = escape_html(r);
                format!(
                    r#"<div style="margin:0 0 24px 0;padding:14px 16px;background-color:#f5f5f7;"><p style="margin:0 0 4px 0;font-size:11px;font-weight:600;letter-spacing:0.05em;text-transform:uppercase;color:#636366;">Administrator note</p><p style="margin:0;font-size:14px;line-height:1.5;color:#1d1d1f;">{safe_reason}</p></div>"#
                )
            }
            None => String::new(),
        };

        let reason_text = match cleaned_reason {
            Some(r) => format!("\nAdministrator note: {r}\n"),
            None => String::new(),
        };

        let html = format!(
            r#"<!DOCTYPE html>
<html lang="en">
<body style="margin:0;padding:24px;background-color:#f5f5f7;font-family:-apple-system,BlinkMacSystemFont,'SF Pro Text','Segoe UI',Roboto,Helvetica,Arial,sans-serif;color:#1d1d1f;">
  <table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="max-width:560px;margin:0 auto;background-color:#ffffff;">
    <tr>
      <td style="padding:32px;">
        <p style="margin:0 0 12px 0;font-size:12px;font-weight:600;letter-spacing:0.06em;text-transform:uppercase;color:#636366;">Verizon Auction Management Platform</p>
        <h1 style="margin:0 0 16px 0;font-size:22px;font-weight:600;line-height:1.25;color:#1d1d1f;">{heading}</h1>
        <p style="margin:0 0 16px 0;font-size:15px;line-height:1.6;color:#1d1d1f;">Hello {safe_name},</p>
        <p style="margin:0 0 24px 0;font-size:15px;line-height:1.6;color:#636366;">{intro}</p>
        {reason_html}
        {cta_html}
        <p style="margin:0;font-size:12px;line-height:1.5;color:#636366;">If you have questions regarding your account status, contact your platform administrator.</p>
      </td>
    </tr>
  </table>
</body>
</html>"#
        );

        let text = format!(
            "Verizon Auction Management Platform\n\n\
             Hello {recipient_name},\n\n\
             {intro}\n{reason_text}{cta_text}\n\
             If you have questions regarding your account status, contact your platform administrator."
        );

        self.send_via_resend(to_email, subject, &html, &text, Some(&login_url))
            .await
    }

    async fn send_via_resend(
        &self,
        to_email: &str,
        subject: &str,
        html: &str,
        text: &str,
        dev_action_url: Option<&str>,
    ) -> AppResult<()> {
        let Some(api_key) = self
            .settings
            .resend_api_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
        else {
            if self.env.is_production() {
                tracing::error!(
                    recipient = %to_email,
                    subject = %subject,
                    "RESEND_API_KEY is not configured in production; email could not be sent"
                );
                return Err(AppError::service_unavailable(
                    "Email delivery service is not configured",
                ));
            }

            tracing::info!(
                recipient = %to_email,
                subject = %subject,
                action_url = ?dev_action_url,
                "RESEND_API_KEY not set (development fallback): logged transactional email instead of sending"
            );
            return Ok(());
        };

        let endpoint = format!("{}/emails", self.settings.resend_api_base_url);
        let payload = ResendEmailPayload {
            from: &self.settings.from_email,
            to: [to_email],
            subject,
            html,
            text,
        };

        let response = self
            .http
            .post(&endpoint)
            .bearer_auth(api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|err| {
                tracing::error!(error = %err, recipient = %to_email, "Resend API request failed");
                AppError::service_unavailable("Unable to dispatch email at this time")
            })?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            tracing::error!(
                status = %status,
                response_body = %body,
                recipient = %to_email,
                "Resend API rejected email send request"
            );
            if !self.env.is_production() {
                tracing::warn!(
                    recipient = %to_email,
                    action_url = ?dev_action_url,
                    "development fallback: Resend rejected delivery; use this action URL (or its ?token= value) to test locally"
                );
            }
            return Err(AppError::service_unavailable(
                "Unable to dispatch email at this time",
            ));
        }

        tracing::info!(recipient = %to_email, subject = %subject, "email dispatched via Resend");
        Ok(())
    }
}

fn escape_html(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}
