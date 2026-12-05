use laravel::auth::Auth;
use laravel::db;
use laravel::hash::Password;
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::actions::create_workspace;
use crate::models::User;

const MAX_NAME_IN_WORKSPACE: usize = 200;
const FAILED_ATTEMPTS_PER_MINUTE: u32 = 5;
const IP_FAILED_ATTEMPTS_PER_MINUTE: u32 = 20;

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

pub async fn register(auth: Auth<User>, Valid(form): Valid<Register>) -> laravel::Result<Redirect> {
    // The user and their first workspace are created together or not at all.
    let user = db::transaction(async |_tx| {
        let user = create!(User {
            name: &form.name,
            email: &form.email,
            password: &form.password,
        })
        .await?;

        // Cut the name first, so a very long one can't push the suffix out of the workspace name.
        let first_name: String = form.name.chars().take(MAX_NAME_IN_WORKSPACE).collect();
        create_workspace(&user, &format!("{first_name}'s workspace")).await?;

        Ok(user)
    })
    .await?;

    auth.login(&user).await?;

    Ok(Redirect::to("/"))
}

pub async fn login(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let ip = login.request().ip();

    // Failed logins are counted twice: per email + IP, and per IP alone so one client
    // can't spray many emails. Successful logins never count against the IP.
    let email_key = format!("login:{}|{ip}", login.email);
    let ip_key = format!("login-ip:{ip}");
    let email_limit = Limit::per_minute(FAILED_ATTEMPTS_PER_MINUTE);
    let ip_limit = Limit::per_minute(IP_FAILED_ATTEMPTS_PER_MINUTE);

    rate_limit::check(&ip_key, ip_limit).await??;
    rate_limit::check(&email_key, email_limit).await??;

    let Some(user) = auth.validate(&login.email, &login.password).await? else {
        rate_limit::hit(&email_key, email_limit).await?;
        rate_limit::hit(&ip_key, ip_limit).await?;

        invalid!(email => "These credentials do not match our records.");
    };

    auth.login(&user).remember(login.remember).await?;

    rate_limit::clear(&email_key).await?;

    Ok(Redirect::to("/"))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to("/"))
}
