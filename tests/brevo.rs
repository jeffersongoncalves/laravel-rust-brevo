use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_brevo::{Brevo, BrevoConfig, BrevoError, Email};
use serde_json::{Value, json};

fn brevo() -> Brevo {
    Brevo::new(BrevoConfig {
        api_key: "key".into(),
        ..BrevoConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "messageId": "m1" }));
            let brevo = brevo();
            brevo.contacts().list(&[("limit", "10".into())]).await?;
            brevo.contacts().get("ann@acme.com").await?;
            brevo.lists().add_contacts(7, &["ann@acme.com"]).await?;
            let sent_email = brevo
                .send_email(&Email {
                    sender_email: "no-reply@acme.com".into(),
                    sender_name: "Acme".into(),
                    to: vec!["ann@acme.com".into()],
                    subject: "Hi".into(),
                    html_content: Some("<p>Hi</p>".into()),
                    reply_to: Some("help@acme.com".into()),
                    ..Email::default()
                })
                .await?;
            assert_eq!(sent_email["messageId"], "m1");
            brevo.campaigns().send_now(3).await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://api.brevo.com/v3/contacts?offset=0&limit=10"
            );
            assert_eq!(sent[0].header("api-key"), Some("key"));
            assert_eq!(
                sent[1].url(),
                "https://api.brevo.com/v3/contacts/ann@acme.com"
            );
            assert_eq!(
                sent[2].json::<Value>().unwrap(),
                json!({ "emails": ["ann@acme.com"] })
            );
            assert_eq!(
                sent[3].json::<Value>().unwrap(),
                json!({
                    "sender": { "email": "no-reply@acme.com", "name": "Acme" },
                    "to": [{ "email": "ann@acme.com" }],
                    "subject": "Hi",
                    "htmlContent": "<p>Hi</p>",
                    "replyTo": { "email": "help@acme.com" },
                })
            );
            assert_eq!(
                sent[4].url(),
                "https://api.brevo.com/v3/emailCampaigns/3/sendNow"
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(400)
                    .json(json!({ "code": "invalid_parameter", "message": "email is not valid" })),
            );
            let brevo = brevo();
            assert!(matches!(
                brevo.send_email(&Email::default()).await,
                Err(BrevoError::InvalidArgument(_))
            ));
            assert!(matches!(
                brevo.contacts().create(json!({})).await,
                Err(BrevoError::InvalidArgument(_))
            ));
            match brevo.contacts().create(json!({ "email": "x" })).await {
                Err(BrevoError::Api {
                    status, message, ..
                }) => {
                    assert_eq!((status, message.as_str()), (400, "email is not valid"));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
