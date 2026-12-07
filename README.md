![Laravel Rust Brevo](banners/laravel-rust-brevo.png)

# Laravel Rust Brevo

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-brevo?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-brevo/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-brevo/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-brevo/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-brevo?style=flat-square)](LICENSE.md)

[Brevo](https://www.brevo.com/) (formerly Sendinblue) API v3 client for [Laravel for Rust](https://laravel.com/rust): account, contacts, lists, email and SMS campaigns, senders, transactional email and SMS.

Rust port of [jeffersongoncalves/laravel-brevo](https://github.com/jeffersongoncalves/laravel-brevo). `send_email` takes an `Email` struct, and its `to` holds plain addresses.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-brevo = { git = "https://github.com/jeffersongoncalves/laravel-rust-brevo" }
```

```rust
providers.add(laravel_rust_brevo::BrevoServiceProvider);
```

| Env | Default | |
|---|---|---|
| `BREVO_API_KEY` | empty | Sent as the `api-key` header |
| `BREVO_DEFAULT_LIMIT` | `50` | Page size of list calls |
| `BREVO_API_URL` | `https://api.brevo.com/v3` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_brevo::{Brevo, Email};
use serde_json::json;

async fn welcome(brevo: Inject<Brevo>) -> laravel::Result<()> {
    brevo.contacts().create(json!({ "email": "ann@acme.com", "listIds": [7] })).await?;
    brevo
        .send_email(&Email {
            sender_email: "no-reply@acme.com".into(),
            sender_name: "Acme".into(),
            to: vec!["ann@acme.com".into()],
            subject: "Welcome".into(),
            html_content: Some("<p>Hi Ann</p>".into()),
            ..Email::default()
        })
        .await?;
    brevo.send_sms("Acme", "5511999999999", "Your code: 1234", "transactional").await?;
    Ok(())
}
```

| Call | |
|---|---|
| `account()`, `senders()`, `create_sender(name, email)`, `sms_campaigns(params)` | |
| `contacts()` | `list(params)`, `get(id or email)`, `create`, `update`, `delete`, `import(contacts, list_ids)` |
| `lists()` | `list`, `get`, `create(name, folder_id)`, `update`, `delete`, `contacts(id, params)`, `add_contacts`, `remove_contacts` |
| `campaigns()` | `list`, `get`, `create(name, sender, subject, html, list_ids)`, `update`, `delete`, `send_now`, `send_test` |
| `send_email(&Email)`, `send_sms(sender, recipient, content, kind)` | |

List calls send `limit` (the configured default) and `offset=0` unless `params` set them. Every call returns the API's JSON as `serde_json::Value`; `get/post/put/delete` reach any other endpoint.

## Errors

`Result<Value, BrevoError>`: `InvalidArgument` (missing email, name or content; nothing was sent), `Api { status, message, body }` with Brevo's `message`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
