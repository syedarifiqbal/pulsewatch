use laravel::auth::Auth;
use laravel::db;
use laravel::hash::Password;
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::actions::create_workspace;
use crate::models::User;

const FAILED_ATTEMPTS_PER_MINUTE: u32 = 5;
const IP_ATTEMPTS_PER_MINUTE: u32 = 20;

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

        create_workspace(&user, &format!("{}'s workspace", form.name)).await?;

        Ok(user)
    })
    .await?;

    auth.login(&user).await?;

    Ok(Redirect::to("/"))
}

pub async fn login(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let ip = login.request().ip();

    // Every attempt from one IP counts, so one client can't spray many emails.
    rate_limit::attempt(&format!("login-ip:{ip}"), Limit::per_minute(IP_ATTEMPTS_PER_MINUTE)).await??;

    // Only failed credentials count against one email + IP.
    let limit = Limit::per_minute(FAILED_ATTEMPTS_PER_MINUTE);
    let key = format!("login:{}|{ip}", login.email);

    rate_limit::check(&key, limit).await??;

    let Some(user) = auth.validate(&login.email, &login.password).await? else {
        rate_limit::hit(&key, limit).await?;

        invalid!(email => "These credentials do not match our records.");
    };

    auth.login(&user).remember(login.remember).await?;

    rate_limit::clear(&key).await?;

    Ok(Redirect::to("/"))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to("/"))
}
