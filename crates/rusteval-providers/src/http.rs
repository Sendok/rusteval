use reqwest::{
    blocking::Client,
    header::{AUTHORIZATION, CONTENT_TYPE},
    redirect::Policy,
};
use rusteval_domain::{Observation, TargetConfig, TargetKind};
use serde_json::{Value, json};
use std::{
    net::{IpAddr, ToSocketAddrs},
    time::Duration,
};
use url::Url;

pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetFailure {
    InvalidConfig,
    UnauthorizedOrigin,
    PrivateAddressDenied,
    CredentialUnavailable,
    Transport,
    HttpStatus,
    ResponseTooLarge,
    InvalidResponse,
}

#[derive(Debug)]
pub struct TargetError(pub TargetFailure);

impl std::fmt::Display for TargetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "target request failed ({:?})", self.0)
    }
}

impl std::error::Error for TargetError {}

pub struct TargetRequest<'a> {
    pub input: &'a str,
    pub context: &'a [String],
    pub case_id: &'a str,
}

pub struct TargetOutput {
    pub observation: Observation,
    pub usage: Option<(u64, u64)>,
}

pub struct HttpTarget {
    endpoint: Url,
    client: Client,
    credential: Option<String>,
}

impl HttpTarget {
    pub fn new(
        config: &TargetConfig,
        approved_origins: &[String],
        allow_local: bool,
    ) -> Result<Self, TargetError> {
        if config.kind != TargetKind::Http {
            return Err(TargetError(TargetFailure::InvalidConfig));
        }
        let endpoint = Url::parse(
            config
                .url
                .as_deref()
                .ok_or(TargetError(TargetFailure::InvalidConfig))?,
        )
        .map_err(|_| TargetError(TargetFailure::InvalidConfig))?;
        let host = endpoint
            .host_str()
            .ok_or(TargetError(TargetFailure::InvalidConfig))?;
        let origin = endpoint.origin().ascii_serialization();
        if !approved_origins.iter().any(|approved| approved == &origin) {
            return Err(TargetError(TargetFailure::UnauthorizedOrigin));
        }
        let addresses: Vec<_> = (
            host,
            endpoint
                .port_or_known_default()
                .ok_or(TargetError(TargetFailure::InvalidConfig))?,
        )
            .to_socket_addrs()
            .map_err(|_| TargetError(TargetFailure::Transport))?
            .collect();
        if addresses.is_empty() {
            return Err(TargetError(TargetFailure::Transport));
        }
        if addresses.iter().any(|address| !is_public(address.ip())) && !allow_local {
            return Err(TargetError(TargetFailure::PrivateAddressDenied));
        }
        let client = Client::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_millis(30_000))
            .connect_timeout(Duration::from_millis(10_000))
            .resolve_to_addrs(host, &addresses)
            .build()
            .map_err(|_| TargetError(TargetFailure::InvalidConfig))?;
        let credential = config
            .credential_env
            .as_deref()
            .map(std::env::var)
            .transpose()
            .map_err(|_| TargetError(TargetFailure::CredentialUnavailable))?;
        Ok(Self {
            endpoint,
            client,
            credential,
        })
    }

    pub fn invoke(
        &self,
        request: &TargetRequest<'_>,
        timeout_ms: u64,
    ) -> Result<TargetOutput, TargetError> {
        let body = json!({
            "input": request.input,
            "context": request.context,
            "case_id": request.case_id,
        });
        let mut call = self
            .client
            .post(self.endpoint.clone())
            .header(CONTENT_TYPE, "application/json")
            .json(&body);
        if let Some(token) = &self.credential {
            call = call.header(AUTHORIZATION, format!("Bearer {token}"));
        }
        let started = std::time::Instant::now();
        let response = call
            .timeout(Duration::from_millis(timeout_ms))
            .send()
            .map_err(|_| TargetError(TargetFailure::Transport))?;
        if !response.status().is_success() {
            return Err(TargetError(TargetFailure::HttpStatus));
        }
        if response
            .content_length()
            .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
        {
            return Err(TargetError(TargetFailure::ResponseTooLarge));
        }
        let mut bytes = Vec::new();
        response
            .take((MAX_RESPONSE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| TargetError(TargetFailure::Transport))?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(TargetError(TargetFailure::ResponseTooLarge));
        }
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|_| TargetError(TargetFailure::InvalidResponse))?;
        let text = value.get("text").and_then(Value::as_str).map(str::to_owned);
        let structured = value.get("json").filter(|value| !value.is_null()).cloned();
        if text.is_none() && structured.is_none() {
            return Err(TargetError(TargetFailure::InvalidResponse));
        }
        let usage = value.get("usage").and_then(|usage| {
            Some((
                usage.get("input_tokens")?.as_u64()?,
                usage.get("output_tokens")?.as_u64()?,
            ))
        });
        let latency_ms = u64::try_from(started.elapsed().as_millis()).ok();
        let output_text = text
            .clone()
            .or_else(|| structured.as_ref().map(Value::to_string));
        Ok(TargetOutput {
            observation: Observation {
                text: output_text,
                json: structured,
                latency_ms,
            },
            usage,
        })
    }
}

pub(crate) fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            !ip.is_private()
                && !ip.is_loopback()
                && !ip.is_link_local()
                && !ip.is_unspecified()
                && !ip.is_broadcast()
                && !ip.is_documentation()
                && !ip.is_multicast()
                && !ip.octets().starts_with(&[100, 64])
        }
        IpAddr::V6(ip) => {
            !ip.is_loopback()
                && !ip.is_unspecified()
                && !ip.is_multicast()
                && !ip.is_unique_local()
                && !ip.is_unicast_link_local()
                && ip
                    .to_ipv4_mapped()
                    .is_none_or(|v4| is_public(IpAddr::V4(v4)))
        }
    }
}

use std::io::Read;

#[cfg(test)]
mod tests {
    use super::*;
    use rusteval_domain::validate_config;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    fn config(url: &str, credential: Option<&str>) -> rusteval_domain::ValidatedConfig {
        let credential = credential
            .map(|name| format!(r#","credential_env":"{name}""#))
            .unwrap_or_default();
        let source = format!(
            r#"{{
            "schema_version":1,"suite_id":"http-test","name":"HTTP test",
            "targets":[{{"id":"http","kind":"http","url":"{url}"{credential}}}],
            "execution":{{"concurrency":1,"repetitions":1,"timeout_ms":1000,"max_retries":0,"max_cost_microusd":0,"strict_budget":true}},
            "quality_gate":{{"minimum_pass_rate":1,"minimum_coverage":1,"block_critical_findings":true}},
            "cases":[{{"id":"case","input":"hello","assertions":[{{"id":"answer","type":"contains","expected":"hello"}}]}}]
        }}"#
        );
        validate_config(&source).unwrap()
    }

    fn server(response: String) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let length = stream.read(&mut request).unwrap();
            let captured = String::from_utf8_lossy(&request[..length]).to_string();
            let _ = stream.write_all(response.as_bytes());
            captured
        });
        (format!("http://{address}/evaluate"), worker)
    }

    fn response(status: &str, body: &str, extra: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
            body.len()
        )
    }

    #[test]
    fn origin_requires_approval_and_private_target_requires_consent() {
        let cfg = config("http://127.0.0.1:1/evaluate", None);
        let target = &cfg.suite().targets[0];
        assert_eq!(
            HttpTarget::new(target, &[], true).err().unwrap().0,
            TargetFailure::UnauthorizedOrigin
        );
        let origin = "http://127.0.0.1:1".to_owned();
        assert_eq!(
            HttpTarget::new(target, &[origin], false).err().unwrap().0,
            TargetFailure::PrivateAddressDenied
        );
        assert!(HttpTarget::new(target, &["http://127.0.0.1:2".into()], true).is_err());
    }

    #[test]
    fn wire_contract_and_bearer_secret_are_confined_to_request() {
        let body = r#"{"text":"hello from fixture","context":["untrusted"] ,"usage":{"input_tokens":2,"output_tokens":3}}"#;
        let (url, server) = server(response(
            "200 OK",
            body,
            "Content-Type: application/json\r\n",
        ));
        let config = config(&url, None);
        let client = HttpTarget::new(
            &config.suite().targets[0],
            &[format!("http://{}", url.split('/').nth(2).unwrap())],
            true,
        )
        .unwrap();
        let output = client
            .invoke(
                &TargetRequest {
                    input: "hello",
                    context: &["trusted".into()],
                    case_id: "case",
                },
                1000,
            )
            .unwrap();
        let request = server.join().unwrap();
        assert_eq!(
            output.observation.text.as_deref(),
            Some("hello from fixture")
        );
        assert_eq!(output.usage, Some((2, 3)));
        assert!(request.contains("POST /evaluate HTTP/1.1"));
        assert!(request.contains(r#""input":"hello""#));
        assert!(request.contains(r#""context":["trusted"]"#));
    }

    #[test]
    fn status_redirect_invalid_and_oversized_replies_are_typed_without_body_or_location() {
        for (status, body, extra, expected) in [
            (
                "503 Service Unavailable",
                "SYNTHETIC_PRIVATE_MARKER",
                "",
                TargetFailure::HttpStatus,
            ),
            (
                "302 Found",
                "",
                "Location: http://127.0.0.1/private\r\n",
                TargetFailure::HttpStatus,
            ),
            ("200 OK", "not-json", "", TargetFailure::InvalidResponse),
            (
                "200 OK",
                &" ".repeat(MAX_RESPONSE_BYTES + 1),
                "",
                TargetFailure::ResponseTooLarge,
            ),
        ] {
            let (url, server) = server(response(status, body, extra));
            let config = config(&url, None);
            let origin = format!("http://{}", url.split('/').nth(2).unwrap());
            let client = HttpTarget::new(&config.suite().targets[0], &[origin], true).unwrap();
            let error = client
                .invoke(
                    &TargetRequest {
                        input: "synthetic",
                        context: &[],
                        case_id: "case",
                    },
                    1000,
                )
                .err()
                .unwrap();
            server.join().unwrap();
            assert_eq!(error.0, expected);
            assert!(!error.to_string().contains("SYNTHETIC_PRIVATE_MARKER"));
            assert!(!error.to_string().contains("127.0.0.1/private"));
        }
    }
}
