use reqwest::{redirect, StatusCode};
use url::Url;

use super::{ApiError, CovalClient, DEFAULT_BASE_URL};

pub fn auth_url(api_url: Option<&str>) -> Result<Url, ApiError> {
    Url::parse(api_url.unwrap_or(DEFAULT_BASE_URL))
        .ok()
        .filter(|url| {
            matches!(url.scheme(), "https" | "http")
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none()
        })
        .ok_or_else(|| ApiError::InvalidArgument {
            message: "Use an HTTP or HTTPS API URL without credentials, query or fragment.".into(),
            field: Some("api_url".into()),
        })
}

impl CovalClient {
    pub async fn check_access(
        api_key: &str,
        base_url: Url,
        workspace: Option<&str>,
    ) -> Result<(), ApiError> {
        let client = Self {
            http: Self::http_builder()
                .redirect(redirect::Policy::none())
                .build()?,
            base_url,
            api_key: api_key.to_owned(),
            workspace_id: workspace.map(str::to_owned),
        };
        let request = client.http.get(client.url("/v1/agents?page_size=1"));
        let response = client
            .authorize(request)
            .send()
            .await
            .map_err(reqwest::Error::without_url)?;
        match response.status() {
            StatusCode::OK => {
                let body = response.json::<super::models::ListAgentsResponse>().await;
                if body.is_ok() {
                    Ok(())
                } else {
                    Err(ApiError::Internal {
                        message: "Unexpected agents response. Check the API URL.".into(),
                    })
                }
            }
            StatusCode::UNAUTHORIZED => Err(ApiError::Unauthenticated {
                message: "The API rejected this key. Check the key and API URL.".into(),
            }),
            StatusCode::FORBIDDEN => Err(ApiError::PermissionDenied {
                message: "Cannot list agents. Check the workspace and agents:read permission. \
                          For a scoped key, set COVAL_API_KEY and try your intended command."
                    .into(),
            }),
            status => Err(ApiError::Internal {
                message: format!(
                    "Could not verify API access (HTTP {status}). Check the API URL and try again."
                ),
            }),
        }
    }
}
