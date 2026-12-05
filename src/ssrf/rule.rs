use laravel::validation::{Field, RuleError, ValidationRule};

use super::validate_target;

/// Validation rule for user-supplied URLs that the server will request.
///
/// `#[validate(required, max_length(2048), SafeUrl)]`
///
/// It resolves the host name, so put cheap rules first and add `bail`. Passing the rule
/// is only a first line of defence: the checker validates the URL again on every request,
/// because DNS answers can change after the form is saved.
pub struct SafeUrl;

impl ValidationRule for SafeUrl {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(url) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        validate_target(url)
            .await
            .map(|_| ())
            .map_err(|error| field.reject(format!("The :attribute {error}.")))
    }
}
