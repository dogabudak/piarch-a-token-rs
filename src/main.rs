#[macro_use]
extern crate rocket;

use chrono::Utc;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use rocket::{http::Status, serde::json::Json, State};
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::{env, net::UdpSocket, time::Duration};
use uuid::Uuid;

struct App {
    pool: PgPool,
    http: reqwest::Client,
    auth_url: String,
    anon: String,
    signing: EncodingKey,
    stats: Option<UdpSocket>,
}

#[derive(Deserialize)]
struct Credentials {
    #[serde(alias = "email")]
    username: String,
    password: String,
    company: Option<String>,
}

#[derive(Serialize)]
struct PasswordRequest<'a> {
    email: &'a str,
    password: &'a str,
}

#[derive(Deserialize)]
struct Identity {
    id: String,
}

#[derive(Deserialize)]
struct Granted {
    user: Identity,
}

#[derive(Serialize)]
struct Claims<'a> {
    sub: &'a str,
    iss: &'a str,
    company: &'a str,
    aud: &'a str,
    jti: &'a str,
    iat: i64,
    exp: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    token: String,
    user_id: String,
}

fn metric(app: &App, name: &str) {
    if let Some(socket) = &app.stats {
        let _ = socket.send_to(
            format!("piarch_token_service.requests.{name}:1|c").as_bytes(),
            "127.0.0.1:8125",
        );
    }
}

// Password verification and hashing belong to the same Auth provider used by signup.
async fn authenticate(app: &App, creds: &Credentials) -> Result<Session, Status> {
    if creds.company.as_deref().unwrap_or("piarch_a") != "piarch_a"
        || creds.username.trim().is_empty()
        || creds.password.is_empty()
    {
        return Err(Status::BadRequest);
    }
    let response = app
        .http
        .post(&app.auth_url)
        .header("apikey", &app.anon)
        .json(&PasswordRequest {
            email: creds.username.trim(),
            password: &creds.password,
        })
        .send()
        .await
        .map_err(|_| Status::ServiceUnavailable)?;
    match response.status().as_u16() {
        200 => (),
        400 | 401 | 403 | 422 => return Err(Status::Unauthorized),
        429 => return Err(Status::TooManyRequests),
        _ => return Err(Status::ServiceUnavailable),
    }
    let identity = response
        .json::<Granted>()
        .await
        .map_err(|_| Status::BadGateway)?
        .user;
    let sub = Uuid::parse_str(&identity.id)
        .map_err(|_| Status::BadGateway)?
        .to_string();
    let now = Utc::now().timestamp();
    let id = Uuid::new_v4().to_string();
    let claims = Claims {
        sub: &sub,
        iss: "piarch_a",
        company: "piarch_a",
        aud: "piarcha-api",
        jti: &id,
        iat: now,
        exp: now + 3600,
    };
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some("piarch_a".into());
    let token = encode(&header, &claims, &app.signing).map_err(|_| Status::InternalServerError)?;
    sqlx::query("insert into piarcha_private.sessions(digest,user_id,expires) values ($1,$2::text::uuid,to_timestamp($3))")
        .bind(&id).bind(&sub).bind(claims.exp as f64)
        .execute(&app.pool).await.map_err(|_|Status::ServiceUnavailable)?;
    Ok(Session {
        token,
        user_id: sub,
    })
}

#[post("/login", data = "<credentials>")]
async fn login(app: &State<App>, credentials: Json<Credentials>) -> Result<Json<Session>, Status> {
    metric(app, "total");
    let result = authenticate(app, &credentials).await;
    metric(app, if result.is_ok() { "success" } else { "failed" });
    result.map(Json)
}

#[get("/health")]
async fn health(app: &State<App>) -> Result<&'static str, Status> {
    sqlx::query("select 1")
        .execute(&app.pool)
        .await
        .map_err(|_| Status::ServiceUnavailable)?;
    Ok("ok")
}

#[rocket::main]
async fn main() -> Result<(), rocket::Error> {
    let signing = env::var("PIARCH_A_PEM")
        .expect("PIARCH_A_PEM required")
        .replace("\\n", "\n");
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&env::var("DATABASE_URL").expect("DATABASE_URL required"))
        .await
        .expect("PostgreSQL connection failed");
    let app = App {
        pool,
        signing: EncodingKey::from_rsa_pem(signing.as_bytes()).expect("Invalid signing key"),
        auth_url: format!(
            "{}/auth/v1/token?grant_type=password",
            env::var("SUPABASE_URL").expect("SUPABASE_URL required")
        ),
        anon: env::var("SUPABASE_ANON_KEY").expect("SUPABASE_ANON_KEY required"),
        http: reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap(),
        stats: UdpSocket::bind("127.0.0.1:0").ok(),
    };
    let figment = rocket::Config::figment().merge((
        "port",
        env::var("PORT")
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(8000),
    ));
    rocket::custom(figment)
        .manage(app)
        .mount("/", routes![login, health])
        .launch()
        .await?;
    Ok(())
}
