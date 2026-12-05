use app::ssrf::SafeUrl;
use laravel::validation::{Validate, ValidationError};

#[derive(Validate)]
struct MonitorForm {
    #[validate(bail, required, max_length(2048), SafeUrl)]
    url: String,
}

async fn errors_for(url: &str) -> Vec<String> {
    match (MonitorForm { url: url.to_string() }).validate().await {
        Ok(()) => vec![],
        Err(ValidationError::Invalid(errors)) => errors
            .errors()
            .into_iter()
            .flat_map(|(_, messages)| messages.into_iter().map(|message| message.to_string()))
            .collect(),
        Err(ValidationError::Failed(error)) => panic!("validation failed to run: {error}"),
    }
}

#[tokio::test]
async fn a_public_url_passes() {
    assert!(errors_for("https://93.184.216.34/health").await.is_empty());
}

#[tokio::test]
async fn private_targets_are_rejected_with_a_friendly_message() {
    for url in [
        "http://127.0.0.1/",
        "http://localhost/",
        "http://169.254.169.254/latest/meta-data/",
        "http://10.0.0.1:5432/",
        "http://[::1]/",
        "http://2130706433/",
    ] {
        assert_eq!(
            errors_for(url).await,
            vec!["The url must point to a public address."],
            "{url}"
        );
    }
}

#[tokio::test]
async fn bad_schemes_and_credentials_are_rejected() {
    assert_eq!(
        errors_for("file:///etc/passwd").await,
        vec!["The url must start with http:// or https://."]
    );
    assert_eq!(
        errors_for("http://user:pw@93.184.216.34/").await,
        vec!["The url must not contain a username or password."]
    );
    assert_eq!(errors_for("not a url").await, vec!["The url must be a valid URL."]);
}

#[tokio::test]
async fn the_message_never_names_the_internal_address() {
    let errors = errors_for("http://169.254.169.254/").await;

    assert!(errors.iter().all(|message| !message.contains("169.254")), "{errors:?}");
}

#[tokio::test]
async fn an_empty_url_is_left_to_the_required_rule() {
    let errors = errors_for("").await;

    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("required"), "{errors:?}");
}
