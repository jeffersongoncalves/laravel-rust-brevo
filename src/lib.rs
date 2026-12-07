//! Brevo (Sendinblue) API v3 client for Laravel for Rust: account, contacts, lists, email and SMS
//! campaigns, senders, transactional email and SMS.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Map, Value, json};

/// Package config, read from `BREVO_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrevoConfig {
    /// `BREVO_API_URL`, default `https://api.brevo.com/v3`.
    pub api_url: String,
    /// `BREVO_API_KEY`, sent as the `api-key` header.
    pub api_key: String,
    /// Page size of list calls. `BREVO_DEFAULT_LIMIT`, default 50.
    pub default_limit: u32,
}

impl Default for BrevoConfig {
    fn default() -> Self {
        Self {
            api_url: "https://api.brevo.com/v3".into(),
            api_key: String::new(),
            default_limit: 50,
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum BrevoError {
    /// A required argument is missing; nothing was sent.
    InvalidArgument(&'static str),
    /// Brevo refused the call: its `message`, the HTTP status and the whole JSON body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for BrevoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message) => f.write_str(message),
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Brevo request failed: {error}"),
        }
    }
}

impl std::error::Error for BrevoError {}

pub type Result<T> = std::result::Result<T, BrevoError>;

/// Query string pairs (`limit`, `offset`, `sort`, filters).
pub type Query<'a> = &'a [(&'a str, String)];

/// A transactional email for [`Brevo::send_email`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Email {
    pub sender_email: String,
    pub sender_name: String,
    /// Recipient addresses.
    pub to: Vec<String>,
    pub subject: String,
    pub html_content: Option<String>,
    pub text_content: Option<String>,
    pub reply_to: Option<String>,
    pub tags: Vec<String>,
}

/// Brevo API v3 client.
#[derive(Debug, Clone, Default)]
pub struct Brevo {
    config: BrevoConfig,
}

fn required(ok: bool, message: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(BrevoError::InvalidArgument(message))
    }
}

#[allow(clippy::missing_errors_doc)]
impl Brevo {
    #[must_use]
    pub fn new(config: BrevoConfig) -> Self {
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let pending = PendingRequest::new()
            .base_url(self.config.api_url.trim_end_matches('/'))
            .accept_json()
            .header("api-key", &self.config.api_key);
        let response = request(pending).send().await.map_err(BrevoError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["message"].as_str().map_or_else(
                || format!("Brevo API error (HTTP {status})."),
                str::to_owned,
            );
            return Err(BrevoError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, query: Query<'_>) -> Result<Value> {
        let query = query.to_vec();
        self.send(|r| r.get(path).query(query)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.post(path).json(body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.put(path).json(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value> {
        self.send(|r| r.delete(path)).await
    }

    /// GET with `limit` (default `default_limit`) and `offset` 0, overridable by `params`.
    async fn list(&self, path: &str, params: Query<'_>) -> Result<Value> {
        let mut query = Vec::new();
        for (key, default) in [
            ("limit", self.config.default_limit.to_string()),
            ("offset", "0".into()),
        ] {
            if !params.iter().any(|(k, _)| *k == key) {
                query.push((key, default));
            }
        }
        query.extend(params.iter().cloned());
        self.get(path, &query).await
    }

    pub async fn account(&self) -> Result<Value> {
        self.get("/account", &[]).await
    }

    #[must_use]
    pub const fn contacts(&self) -> Contacts<'_> {
        Contacts(self)
    }

    #[must_use]
    pub const fn lists(&self) -> Lists<'_> {
        Lists(self)
    }

    #[must_use]
    pub const fn campaigns(&self) -> Campaigns<'_> {
        Campaigns(self)
    }

    pub async fn sms_campaigns(&self, params: Query<'_>) -> Result<Value> {
        self.list("/smsCampaigns", params).await
    }

    pub async fn senders(&self) -> Result<Value> {
        self.get("/senders", &[]).await
    }

    pub async fn create_sender(&self, name: &str, email: &str) -> Result<Value> {
        required(
            !name.is_empty() && !email.is_empty(),
            "Both \"name\" and \"email\" are required.",
        )?;
        self.post("/senders", json!({ "name": name, "email": email }))
            .await
    }

    /// Transactional email (`/smtp/email`); needs HTML or text content.
    pub async fn send_email(&self, email: &Email) -> Result<Value> {
        required(
            email.html_content.is_some() || email.text_content.is_some(),
            "Either \"htmlContent\" or \"textContent\" is required.",
        )?;
        let mut body = Map::new();
        body.insert(
            "sender".into(),
            json!({ "email": email.sender_email, "name": email.sender_name }),
        );
        body.insert(
            "to".into(),
            email.to.iter().map(|to| json!({ "email": to })).collect(),
        );
        body.insert("subject".into(), json!(email.subject));
        if let Some(html) = &email.html_content {
            body.insert("htmlContent".into(), json!(html));
        }
        if let Some(text) = &email.text_content {
            body.insert("textContent".into(), json!(text));
        }
        if let Some(reply_to) = &email.reply_to {
            body.insert("replyTo".into(), json!({ "email": reply_to }));
        }
        if !email.tags.is_empty() {
            body.insert("tags".into(), json!(email.tags));
        }
        self.post("/smtp/email", Value::Object(body)).await
    }

    /// Transactional SMS; `kind` is `transactional` or `marketing`.
    pub async fn send_sms(
        &self,
        sender: &str,
        recipient: &str,
        content: &str,
        kind: &str,
    ) -> Result<Value> {
        self.post(
            "/transactionalSMS/sms",
            json!({ "sender": sender, "recipient": recipient, "content": content, "type": kind }),
        )
        .await
    }
}

/// Contacts, by id or email.
pub struct Contacts<'a>(&'a Brevo);

#[allow(clippy::missing_errors_doc)]
impl Contacts<'_> {
    pub async fn list(&self, params: Query<'_>) -> Result<Value> {
        self.0.list("/contacts", params).await
    }

    pub async fn get(&self, identifier: impl fmt::Display) -> Result<Value> {
        self.0.get(&format!("/contacts/{identifier}"), &[]).await
    }

    /// `attributes` needs `email`.
    pub async fn create(&self, attributes: Value) -> Result<Value> {
        required(
            attributes["email"].as_str().is_some_and(|e| !e.is_empty()),
            "The \"email\" attribute is required.",
        )?;
        self.0.post("/contacts", attributes).await
    }

    pub async fn update(&self, identifier: impl fmt::Display, attributes: Value) -> Result<Value> {
        self.0
            .put(&format!("/contacts/{identifier}"), attributes)
            .await
    }

    pub async fn delete(&self, identifier: impl fmt::Display) -> Result<Value> {
        self.0.delete(&format!("/contacts/{identifier}")).await
    }

    pub async fn import(&self, contacts: Value, list_ids: &[u64]) -> Result<Value> {
        let mut body = json!({ "jsonBody": contacts });
        if !list_ids.is_empty() {
            body["listIds"] = json!(list_ids);
        }
        self.0.post("/contacts/import", body).await
    }
}

/// Contact lists.
pub struct Lists<'a>(&'a Brevo);

#[allow(clippy::missing_errors_doc)]
impl Lists<'_> {
    pub async fn list(&self, params: Query<'_>) -> Result<Value> {
        self.0.list("/contacts/lists", params).await
    }

    pub async fn get(&self, id: u64) -> Result<Value> {
        self.0.get(&format!("/contacts/lists/{id}"), &[]).await
    }

    pub async fn create(&self, name: &str, folder_id: u64) -> Result<Value> {
        required(!name.is_empty(), "The \"name\" attribute is required.")?;
        self.0
            .post(
                "/contacts/lists",
                json!({ "name": name, "folderId": folder_id }),
            )
            .await
    }

    pub async fn update(&self, id: u64, name: &str) -> Result<Value> {
        self.0
            .put(&format!("/contacts/lists/{id}"), json!({ "name": name }))
            .await
    }

    pub async fn delete(&self, id: u64) -> Result<Value> {
        self.0.delete(&format!("/contacts/lists/{id}")).await
    }

    pub async fn contacts(&self, id: u64, params: Query<'_>) -> Result<Value> {
        self.0
            .list(&format!("/contacts/lists/{id}/contacts"), params)
            .await
    }

    pub async fn add_contacts(&self, id: u64, emails: &[&str]) -> Result<Value> {
        self.0
            .post(
                &format!("/contacts/lists/{id}/contacts/add"),
                json!({ "emails": emails }),
            )
            .await
    }

    pub async fn remove_contacts(&self, id: u64, emails: &[&str]) -> Result<Value> {
        self.0
            .post(
                &format!("/contacts/lists/{id}/contacts/remove"),
                json!({ "emails": emails }),
            )
            .await
    }
}

/// Email campaigns.
pub struct Campaigns<'a>(&'a Brevo);

#[allow(clippy::missing_errors_doc)]
impl Campaigns<'_> {
    pub async fn list(&self, params: Query<'_>) -> Result<Value> {
        self.0.list("/emailCampaigns", params).await
    }

    pub async fn get(&self, id: u64) -> Result<Value> {
        self.0.get(&format!("/emailCampaigns/{id}"), &[]).await
    }

    /// `sender` is `{"name": .., "email": ..}` or `{"id": ..}`.
    pub async fn create(
        &self,
        name: &str,
        sender: Value,
        subject: &str,
        html_content: &str,
        list_ids: &[u64],
    ) -> Result<Value> {
        required(!name.is_empty(), "The \"name\" attribute is required.")?;
        self.0
            .post(
                "/emailCampaigns",
                json!({
                    "name": name,
                    "sender": sender,
                    "subject": subject,
                    "htmlContent": html_content,
                    "recipients": { "listIds": list_ids },
                }),
            )
            .await
    }

    pub async fn update(&self, id: u64, attributes: Value) -> Result<Value> {
        self.0
            .put(&format!("/emailCampaigns/{id}"), attributes)
            .await
    }

    pub async fn delete(&self, id: u64) -> Result<Value> {
        self.0.delete(&format!("/emailCampaigns/{id}")).await
    }

    pub async fn send_now(&self, id: u64) -> Result<Value> {
        self.0
            .post(&format!("/emailCampaigns/{id}/sendNow"), json!({}))
            .await
    }

    pub async fn send_test(&self, id: u64, email_to: &[&str]) -> Result<Value> {
        self.0
            .post(
                &format!("/emailCampaigns/{id}/sendTest"),
                json!({ "emailTo": email_to }),
            )
            .await
    }
}

/// Reads `BREVO_*` and registers a shared [`Brevo`] (`Inject<Brevo>`).
pub struct BrevoServiceProvider;

impl ServiceProvider for BrevoServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = BrevoConfig::default();
        config.set(BrevoConfig {
            api_url: env
                .get::<String>("BREVO_API_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.api_url),
            api_key: env.get("BREVO_API_KEY").unwrap_or_default(),
            default_limit: env
                .get("BREVO_DEFAULT_LIMIT")
                .unwrap_or(defaults.default_limit),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<BrevoConfig>().clone();
        app.instance(Brevo::new(config));
    }
}
