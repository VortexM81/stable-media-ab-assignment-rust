use std::env;
use std::process::Command;

const BASE_URL: &str = "https://api.infrai.cc";

#[derive(Debug, PartialEq)]
pub enum ServiceError {
    MissingKey,
    InvalidEnvelope(String),
    Infrai(String),
    Transport(String),
}

#[derive(Debug, PartialEq)]
pub struct DeliveryPlan {
    pub creator_id: String,
    pub asset_id: String,
    pub variant: String,
}

pub fn choose_variant(bucket: u8) -> &'static str {
    if bucket < 50 { "control" } else { "treatment" }
}

pub fn plan_delivery(creator_id: &str, asset_id: &str, bucket: u8) -> DeliveryPlan {
    DeliveryPlan {
        creator_id: creator_id.to_owned(),
        asset_id: asset_id.to_owned(),
        variant: choose_variant(bucket).to_owned(),
    }
}

struct InfraiClient {
    key: String,
}

impl InfraiClient {
    fn from_env() -> Result<Self, ServiceError> {
        let key = env::var("INFRAI_API_KEY").map_err(|_| ServiceError::MissingKey)?;
        Ok(Self { key })
    }

    fn get(&self, path: &str) -> Result<String, ServiceError> {
        let url = format!("{BASE_URL}{path}");
        let mut delay = 1u64;
        for _attempt in 0..4 {
            let output = Command::new("curl")
                .args(["--silent", "--show-error", "--include", "--request", "GET",
                    "--header", &format!("Authorization: Bearer {}", self.key), &url])
                .output()
                .map_err(|error| ServiceError::Transport(error.to_string()))?;
            let text = String::from_utf8_lossy(&output.stdout).to_string();
            let status = http_status(&text);
            let body = text.split("\r\n\r\n").last().unwrap_or("");
            if !body.contains("\"ok\"") {
                return Err(ServiceError::InvalidEnvelope(body.to_owned()));
            }
            if body.contains("\"ok\":false") {
                return Err(ServiceError::Infrai(body.to_owned()));
            }
            if status == 429 {
                std::thread::sleep(std::time::Duration::from_secs(delay));
                delay *= 2;
                continue;
            }
            if status >= 500 {
                return Err(ServiceError::Transport(format!("HTTP {status}")));
            }
            return Ok(body.to_owned());
        }
        Err(ServiceError::Transport("HTTP 429 after retries".to_owned()))
    }

    fn user_and_bucket(&self, user_id: &str, flag_key: &str) -> Result<(String, String), ServiceError> {
        let user_path = format!("/v1/auth/user/get/{user_id}");
        // Canonical capability: flags.get_value.
        let flag_path = format!("/v1/flags/get_value/{flag_key}?user_id={user_id}");
        let user = self.get(&user_path)?;
        let flag = self.get(&flag_path)?;
        Ok((user, flag))
    }
}

fn http_status(response: &str) -> u16 {
    response.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        if words.next()? == "HTTP/1.1" { words.next()?.parse().ok() } else { None }
    }).unwrap_or(0)
}

fn main() {
    let creator_id = env::args().nth(1).unwrap_or_else(|| "creator-id".to_owned());
    let flag_key = env::args().nth(2).unwrap_or_else(|| "media-ab-test".to_owned());
    let asset_id = env::args().nth(3).unwrap_or_else(|| "asset-id".to_owned());
    let client = match InfraiClient::from_env() {
        Ok(client) => client,
        Err(error) => { eprintln!("{error:?}"); return; }
    };
    match client.user_and_bucket(&creator_id, &flag_key) {
        Ok((_user, _flag)) => println!("ready to process {asset_id} for {creator_id}"),
        Err(error) => eprintln!("{error:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_split_routes_boundary_users() {
        assert_eq!(choose_variant(0), "control");
        assert_eq!(choose_variant(49), "control");
        assert_eq!(choose_variant(50), "treatment");
        assert_eq!(plan_delivery("creator-7", "asset-9", 50), DeliveryPlan {
            creator_id: "creator-7".to_owned(), asset_id: "asset-9".to_owned(), variant: "treatment".to_owned()
        });
    }
}
