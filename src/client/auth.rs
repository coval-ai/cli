use reqwest::{redirect, StatusCode};
use url::Url;

use super::models::{ErrorResponse, ListAgentsResponse};
use super::{ApiError, CovalClient, DEFAULT_BASE_URL};

pub fn auth_url(api_url: Option<&str>) -> Result<Url, ApiError> {
    Url::parse(api_url.unwrap_or(DEFAULT_BASE_URL))
        .ok()
        .filter(|url| {
            matches!(url.scheme(), "https" | "http")
                && url.has_host()
                && matches!(url.path(), "/" | "/v1" | "/v1/")
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none()
        })
        .ok_or_else(|| ApiError::InvalidArgument {
            message: "Use an HTTP or HTTPS API origin with an optional /v1 suffix. \
                      Omit credentials, query and fragment."
                .into(),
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
                let body = response.json::<ListAgentsResponse>().await;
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
            StatusCode::FORBIDDEN => {
                let denied_scope = response.json::<ErrorResponse>().await.is_ok_and(|body| {
                    body.error.code == "PERMISSION_DENIED"
                        && body
                            .error
                            .details
                            .iter()
                            .any(|detail| detail.field.as_deref() == Some("permissions"))
                });
                if denied_scope {
                    Err(ApiError::PermissionDenied {
                        message: "Listing agents requires agents:read. For a scoped key, \
                                  set COVAL_API_KEY and try your intended command."
                            .into(),
                    })
                } else {
                    Err(ApiError::RequestBlocked {
                        message:
                            "Access check blocked (HTTP 403). Verify the API URL and workspace. \
                                  Contact support if the problem persists."
                                .into(),
                    })
                }
            }
            status => Err(ApiError::Internal {
                message: format!(
                    "Could not verify API access (HTTP {status}). Check the API URL and try again."
                ),
            }),
        }
    }
}
