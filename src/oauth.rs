use std::{env, fmt};

use hmac::{Hmac, Mac};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Sha256;

const GOOGLE_TOKENINFO_URL: &str = "https://oauth2.googleapis.com/tokeninfo";
const JWT_TTL_SECONDS: i64 = 60 * 60 * 24 * 7;

#[derive(Clone, Debug)]
pub struct OAuthConfig {
    pub google_client_id: String,
    pub jwt_secret: String,
}

#[derive(Debug)]
pub enum OAuthError {
    MissingEnv(&'static str),
    Request(reqwest::Error),
    GoogleStatus { status: StatusCode, body: String },
    InvalidGoogleToken(&'static str),
    InvalidJwt,
    Json(serde_json::Error),
}

impl fmt::Display for OAuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingEnv(name) => write!(f, "{name} is not configured"),
            Self::Request(error) => write!(f, "Google OAuth request failed: {error}"),
            Self::GoogleStatus { status, body } => {
                write!(f, "Google OAuth returned {status}: {body}")
            }
            Self::InvalidGoogleToken(reason) => write!(f, "invalid_google_token: {reason}"),
            Self::InvalidJwt => write!(f, "invalid_jwt"),
            Self::Json(error) => write!(f, "JWT JSON error: {error}"),
        }
    }
}

impl std::error::Error for OAuthError {}

impl From<reqwest::Error> for OAuthError {
    fn from(error: reqwest::Error) -> Self {
        Self::Request(error)
    }
}

impl From<serde_json::Error> for OAuthError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

impl OAuthConfig {
    pub fn from_env() -> Result<Self, OAuthError> {
        Ok(Self {
            google_client_id: required_env("GOOGLE_CLIENT_ID")?,
            jwt_secret: required_env("AUTH_JWT_SECRET")?,
        })
    }
}

#[derive(Debug)]
pub struct GoogleProfile {
    pub google_id: String,
    pub email: String,
    pub name: String,
    pub picture: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoogleTokenInfo {
    sub: String,
    aud: String,
    email: String,
    name: Option<String>,
    picture: Option<String>,
    email_verified: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct JwtClaims {
    sub: i64,
    exp: i64,
}

pub async fn verify_google_credential(
    config: &OAuthConfig,
    credential: &str,
) -> Result<GoogleProfile, OAuthError> {
    let response = reqwest::Client::new()
        .get(GOOGLE_TOKENINFO_URL)
        .query(&[("id_token", credential)])
        .send()
        .await?;
    let status = response.status();
    let body = response.text().await?;

    if !status.is_success() {
        return Err(OAuthError::GoogleStatus { status, body });
    }

    let token: GoogleTokenInfo = serde_json::from_str(&body)?;

    if token.aud != config.google_client_id {
        return Err(OAuthError::InvalidGoogleToken("audience_mismatch"));
    }

    if token.email_verified.as_deref() == Some("false") {
        return Err(OAuthError::InvalidGoogleToken("email_not_verified"));
    }

    Ok(GoogleProfile {
        google_id: token.sub,
        email: token.email.clone(),
        name: token.name.unwrap_or(token.email),
        picture: token.picture,
    })
}

pub fn create_jwt(user_id: i64, secret: &str) -> Result<String, OAuthError> {
    let now = chrono::Utc::now().timestamp();
    let header = json!({ "alg": "HS256", "typ": "JWT" });
    let claims = JwtClaims {
        sub: user_id,
        exp: now + JWT_TTL_SECONDS,
    };
    let header = base64_url_encode(serde_json::to_string(&header)?.as_bytes());
    let claims = base64_url_encode(serde_json::to_string(&claims)?.as_bytes());
    let signing_input = format!("{header}.{claims}");
    let signature = hmac_sha256(secret.as_bytes(), signing_input.as_bytes())?;

    Ok(format!("{signing_input}.{}", base64_url_encode(&signature)))
}

pub fn verify_jwt(token: &str, secret: &str) -> Result<i64, OAuthError> {
    let mut parts = token.split('.');
    let header = parts.next().ok_or(OAuthError::InvalidJwt)?;
    let claims = parts.next().ok_or(OAuthError::InvalidJwt)?;
    let signature = parts.next().ok_or(OAuthError::InvalidJwt)?;

    if parts.next().is_some() {
        return Err(OAuthError::InvalidJwt);
    }

    let signing_input = format!("{header}.{claims}");
    let expected = hmac_sha256(secret.as_bytes(), signing_input.as_bytes())?;
    let actual = base64_url_decode(signature).ok_or(OAuthError::InvalidJwt)?;

    if expected != actual {
        return Err(OAuthError::InvalidJwt);
    }

    let claims = base64_url_decode(claims).ok_or(OAuthError::InvalidJwt)?;
    let claims: JwtClaims = serde_json::from_slice(&claims)?;

    if claims.exp <= chrono::Utc::now().timestamp() {
        return Err(OAuthError::InvalidJwt);
    }

    Ok(claims.sub)
}

fn hmac_sha256(key: &[u8], value: &[u8]) -> Result<Vec<u8>, OAuthError> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(|_| OAuthError::InvalidJwt)?;
    mac.update(value);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn base64_url_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::new();

    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = *chunk.get(1).unwrap_or(&0);
        let third = *chunk.get(2).unwrap_or(&0);
        let value = ((first as u32) << 16) | ((second as u32) << 8) | third as u32;

        output.push(TABLE[((value >> 18) & 0x3f) as usize] as char);
        output.push(TABLE[((value >> 12) & 0x3f) as usize] as char);

        if chunk.len() > 1 {
            output.push(TABLE[((value >> 6) & 0x3f) as usize] as char);
        }

        if chunk.len() > 2 {
            output.push(TABLE[(value & 0x3f) as usize] as char);
        }
    }

    output
}

fn base64_url_decode(input: &str) -> Option<Vec<u8>> {
    let mut output = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0u8;

    for byte in input.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        } as u32;

        buffer = (buffer << 6) | value;
        bits += 6;

        if bits >= 8 {
            bits -= 8;
            output.push(((buffer >> bits) & 0xff) as u8);
        }
    }

    Some(output)
}

fn required_env(name: &'static str) -> Result<String, OAuthError> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or(OAuthError::MissingEnv(name))
}
