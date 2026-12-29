pub mod auth;
pub mod error;
pub mod models;

use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use reqwest::{Client, RequestBuilder};
use url::Url;

use self::error::ApiError;

pub const DEFAULT_BASE_URL: &str = "https://api.coval.dev";
const USER_AGENT: &str = concat!("coval-cli/", env!("CARGO_PKG_VERSION"));
pub const WORKSPACE_HEADER: &str = "X-Coval-Workspace-Id";

fn encode_path_segment(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

pub struct CovalClient {
    http: Client,
    base_url: Url,
    api_key: String,
    workspace_id: Option<String>,
}

impl CovalClient {
    pub fn new(api_key: String, base_url: Option<&str>) -> Self {
        let base_url = base_url
            .and_then(|u| Url::parse(u).ok())
            .unwrap_or_else(|| Url::parse(DEFAULT_BASE_URL).unwrap());

        Self {
            http: Self::http_builder()
                .build()
                .expect("Failed to create HTTP client"),
            base_url,
            api_key,
            workspace_id: None,
        }
    }

    fn http_builder() -> reqwest::ClientBuilder {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

        Client::builder()
            .user_agent(USER_AGENT)
            .default_headers(headers)
            .timeout(std::time::Duration::from_secs(30))
    }

    /// Scope every request to `workspace_id`. Without one, the API uses the
    /// organization's default workspace.
    pub fn with_workspace(mut self, workspace_id: Option<String>) -> Self {
        self.workspace_id = workspace_id;
        self
    }

    fn authorize(&self, request: RequestBuilder) -> RequestBuilder {
        let request = request.header("X-API-Key", &self.api_key);
        match &self.workspace_id {
            Some(workspace_id) => request.header(WORKSPACE_HEADER, workspace_id),
            None => request,
        }
    }

    pub fn url(&self, path: &str) -> Url {
        self.base_url.join(path).expect("Invalid URL path")
    }

    pub async fn get<T: serde::de::DeserializeOwned>(&self, url: Url) -> Result<T, ApiError> {
        let resp = self.authorize(self.http.get(url)).send().await?;
        self.handle_response(resp).await
    }

    pub async fn post<T: serde::de::DeserializeOwned, B: serde::Serialize>(
        &self,
        url: Url,
        body: &B,
    ) -> Result<T, ApiError> {
        let resp = self
            .authorize(self.http.post(url))
            .json(body)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn post_empty<T: serde::de::DeserializeOwned>(
        &self,
        url: Url,
    ) -> Result<T, ApiError> {
        let resp = self.authorize(self.http.post(url)).send().await?;
        self.handle_response(resp).await
    }

    pub async fn patch<T: serde::de::DeserializeOwned, B: serde::Serialize>(
        &self,
        url: Url,
        body: &B,
    ) -> Result<T, ApiError> {
        let resp = self
            .authorize(self.http.patch(url))
            .json(body)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn delete(&self, url: Url) -> Result<(), ApiError> {
        let resp = self.authorize(self.http.delete(url)).send().await?;

        if resp.status().is_success() {
            Ok(())
        } else {
            Err(self.parse_error(resp).await)
        }
    }

    async fn handle_response<T: serde::de::DeserializeOwned>(
        &self,
        resp: reqwest::Response,
    ) -> Result<T, ApiError> {
        if resp.status().is_success() {
            let body = resp.json().await?;
            Ok(body)
        } else {
            Err(self.parse_error(resp).await)
        }
    }

    async fn parse_error(&self, resp: reqwest::Response) -> ApiError {
        let status = resp.status();

        match resp.json::<models::ErrorResponse>().await {
            Ok(err) => ApiError::from_response(status, err),
            Err(_) => ApiError::Internal {
                message: format!("HTTP {status}"),
            },
        }
    }

    pub fn agents(&self) -> AgentsClient<'_> {
        AgentsClient(self)
    }

    pub fn runs(&self) -> RunsClient<'_> {
        RunsClient(self)
    }

    pub fn simulations(&self) -> SimulationsClient<'_> {
        SimulationsClient(self)
    }

    pub fn simulated_conversations(&self) -> SimulatedConversationsClient<'_> {
        SimulatedConversationsClient(self)
    }

    pub fn conversations(&self) -> ConversationsClient<'_> {
        ConversationsClient(self)
    }

    pub fn uploaded_conversations(&self) -> UploadedConversationsClient<'_> {
        UploadedConversationsClient(self)
    }

    pub fn test_sets(&self) -> TestSetsClient<'_> {
        TestSetsClient(self)
    }

    pub fn test_cases(&self) -> TestCasesClient<'_> {
        TestCasesClient(self)
    }

    pub fn personas(&self) -> PersonasClient<'_> {
        PersonasClient(self)
    }

    pub fn metrics(&self) -> MetricsClient<'_> {
        MetricsClient(self)
    }

    pub fn python_metric_drafts(&self) -> PythonMetricDraftsClient<'_> {
        PythonMetricDraftsClient(self)
    }

    pub fn mutations(&self, agent_id: &str) -> MutationsClient<'_> {
        MutationsClient {
            client: self,
            agent_id: agent_id.to_string(),
        }
    }

    pub fn api_keys(&self) -> ApiKeysClient<'_> {
        ApiKeysClient(self)
    }

    pub fn run_templates(&self) -> RunTemplatesClient<'_> {
        RunTemplatesClient(self)
    }

    pub fn scheduled_runs(&self) -> ScheduledRunsClient<'_> {
        ScheduledRunsClient(self)
    }

    pub fn dashboards(&self) -> DashboardsClient<'_> {
        DashboardsClient(self)
    }

    pub fn models(&self) -> ModelsClient<'_> {
        ModelsClient(self)
    }

    pub fn review_annotations(&self) -> ReviewAnnotationsClient<'_> {
        ReviewAnnotationsClient(self)
    }

    pub fn review_projects(&self) -> ReviewProjectsClient<'_> {
        ReviewProjectsClient(self)
    }

    pub fn reports(&self) -> ReportsClient<'_> {
        ReportsClient(self)
    }

    pub fn widgets(&self, dashboard_id: &str) -> WidgetsClient<'_> {
        WidgetsClient {
            client: self,
            dashboard_id: dashboard_id.to_string(),
        }
    }

    pub fn monitors(&self) -> MonitorsClient<'_> {
        MonitorsClient(self)
    }

    pub fn tags(&self) -> TagsClient<'_> {
        TagsClient(self)
    }

    pub fn traces(&self) -> TracesClient<'_> {
        TracesClient(self)
    }

    pub fn workspaces(&self) -> WorkspacesClient<'_> {
        WorkspacesClient(self)
    }
}

pub struct AgentsClient<'a>(&'a CovalClient);
pub struct ConversationsClient<'a>(&'a CovalClient);
pub struct UploadedConversationsClient<'a>(&'a CovalClient);
pub struct RunsClient<'a>(&'a CovalClient);
pub struct SimulationsClient<'a>(&'a CovalClient);
pub struct SimulatedConversationsClient<'a>(&'a CovalClient);
pub struct TestSetsClient<'a>(&'a CovalClient);
pub struct TestCasesClient<'a>(&'a CovalClient);
pub struct PersonasClient<'a>(&'a CovalClient);
pub struct MetricsClient<'a>(&'a CovalClient);
pub struct PythonMetricDraftsClient<'a>(&'a CovalClient);
pub struct MutationsClient<'a> {
    client: &'a CovalClient,
    agent_id: String,
}
pub struct ApiKeysClient<'a>(&'a CovalClient);
pub struct RunTemplatesClient<'a>(&'a CovalClient);
pub struct ScheduledRunsClient<'a>(&'a CovalClient);
pub struct DashboardsClient<'a>(&'a CovalClient);
pub struct ModelsClient<'a>(&'a CovalClient);
pub struct ReviewAnnotationsClient<'a>(&'a CovalClient);
pub struct ReviewProjectsClient<'a>(&'a CovalClient);
pub struct ReportsClient<'a>(&'a CovalClient);
pub struct WidgetsClient<'a> {
    client: &'a CovalClient,
    dashboard_id: String,
}
pub struct TagsClient<'a>(&'a CovalClient);
pub struct TracesClient<'a>(&'a CovalClient);
pub struct WorkspacesClient<'a>(&'a CovalClient);

pub struct MonitorsClient<'a>(&'a CovalClient);

impl AgentsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListAgentsResponse, ApiError> {
        let mut url = self.0.url("/v1/agents");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Agent, ApiError> {
        let url = self.0.url(&format!("/v1/agents/{id}"));
        let resp: models::GetAgentResponse = self.0.get(url).await?;
        Ok(resp.agent)
    }

    pub async fn create(&self, req: models::CreateAgentRequest) -> Result<models::Agent, ApiError> {
        let url = self.0.url("/v1/agents");
        let resp: models::CreateAgentResponse = self.0.post(url, &req).await?;
        Ok(resp.agent)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateAgentRequest,
    ) -> Result<models::Agent, ApiError> {
        let url = self.0.url(&format!("/v1/agents/{id}"));
        let resp: models::UpdateAgentResponse = self.0.patch(url, &req).await?;
        Ok(resp.agent)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/agents/{id}"));
        self.0.delete(url).await
    }
}

impl RunsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListRunsResponse, ApiError> {
        let mut url = self.0.url("/v1/runs");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Run, ApiError> {
        let url = self.0.url(&format!("/v1/runs/{id}"));
        let resp: models::GetRunResponse = self.0.get(url).await?;
        Ok(resp.run)
    }

    pub async fn launch(&self, req: models::LaunchRunRequest) -> Result<models::Run, ApiError> {
        let url = self.0.url("/v1/runs");
        let resp: models::LaunchRunResponse = self.0.post(url, &req).await?;
        Ok(resp.run)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateRunRequest,
    ) -> Result<models::Run, ApiError> {
        let url = self.0.url(&format!("/v1/runs/{id}"));
        let resp: models::UpdateRunResponse = self.0.patch(url, &req).await?;
        Ok(resp.run)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/runs/{id}"));
        self.0.delete(url).await
    }
}

impl ConversationsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListConversationsResponse, ApiError> {
        let mut url = self.0.url("/v1/conversations");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn list_with_metric_outputs(
        &self,
        params: models::ListParams,
        metric_id: &str,
    ) -> Result<models::ListConversationsResponse, ApiError> {
        let mut url = self.0.url("/v1/conversations");
        params.apply_to(&mut url);
        url.query_pairs_mut()
            .append_pair("include", "metric_outputs")
            .append_pair("metric_id", metric_id);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Conversation, ApiError> {
        let url = self.0.url(&format!("/v1/conversations/{id}"));
        let resp: models::GetConversationResponse = self.0.get(url).await?;
        Ok(resp.conversation)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/conversations/{id}"));
        self.0.delete(url).await
    }

    pub async fn audio(&self, id: &str) -> Result<models::ConversationAudioUrlResponse, ApiError> {
        let url = self.0.url(&format!("/v1/conversations/{id}/audio"));
        self.0.get(url).await
    }

    pub async fn submit(
        &self,
        req: models::SubmitConversationRequest,
    ) -> Result<models::Conversation, ApiError> {
        let url = self.0.url("/v1/conversations:submit");
        let resp: models::SubmitConversationResponse = self.0.post(url, &req).await?;
        Ok(resp.conversation)
    }

    pub async fn list_metrics(
        &self,
        id: &str,
    ) -> Result<models::ListConversationMetricsResponse, ApiError> {
        let url = self.0.url(&format!("/v1/conversations/{id}/metrics"));
        self.0.get(url).await
    }

    pub async fn get_metric(
        &self,
        id: &str,
        metric_path_id: &str,
    ) -> Result<models::MetricDetailResponse, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/conversations/{id}/metrics/{metric_path_id}"));
        self.0.get(url).await
    }

    pub async fn patch(
        &self,
        id: &str,
        req: models::PatchConversationRequest,
    ) -> Result<models::Conversation, ApiError> {
        let url = self.0.url(&format!("/v1/conversations/{id}"));
        let resp: models::GetConversationResponse = self.0.patch(url, &req).await?;
        Ok(resp.conversation)
    }
}

impl UploadedConversationsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListConversationsResponse, ApiError> {
        let mut url = self.0.url("/v1/conversations/uploaded");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn list_with_metric_outputs(
        &self,
        params: models::ListParams,
        metric_id: &str,
    ) -> Result<models::ListConversationsResponse, ApiError> {
        let mut url = self.0.url("/v1/conversations/uploaded");
        params.apply_to(&mut url);
        url.query_pairs_mut()
            .append_pair("include", "metric_outputs")
            .append_pair("metric_id", metric_id);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Conversation, ApiError> {
        let url = self.0.url(&format!("/v1/conversations/uploaded/{id}"));
        let resp: models::GetConversationResponse = self.0.get(url).await?;
        Ok(resp.conversation)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/conversations/uploaded/{id}"));
        self.0.delete(url).await
    }

    pub async fn audio(&self, id: &str) -> Result<models::ConversationAudioUrlResponse, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/conversations/uploaded/{id}/audio"));
        self.0.get(url).await
    }

    pub async fn submit(
        &self,
        req: models::SubmitConversationRequest,
    ) -> Result<models::Conversation, ApiError> {
        let url = self.0.url("/v1/conversations/uploaded:submit");
        let resp: models::SubmitConversationResponse = self.0.post(url, &req).await?;
        Ok(resp.conversation)
    }

    pub async fn list_metrics(
        &self,
        id: &str,
    ) -> Result<models::ListConversationMetricsResponse, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/conversations/uploaded/{id}/metrics"));
        self.0.get(url).await
    }

    pub async fn get_metric(
        &self,
        id: &str,
        metric_path_id: &str,
    ) -> Result<models::MetricDetailResponse, ApiError> {
        let url = self.0.url(&format!(
            "/v1/conversations/uploaded/{id}/metrics/{metric_path_id}"
        ));
        self.0.get(url).await
    }

    pub async fn patch(
        &self,
        id: &str,
        req: models::PatchConversationRequest,
    ) -> Result<models::Conversation, ApiError> {
        let url = self.0.url(&format!("/v1/conversations/uploaded/{id}"));
        let resp: models::GetConversationResponse = self.0.patch(url, &req).await?;
        Ok(resp.conversation)
    }
}

impl SimulationsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListSimulationsResponse, ApiError> {
        let mut url = self.0.url("/v1/simulations");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Simulation, ApiError> {
        let url = self.0.url(&format!("/v1/simulations/{id}"));
        let resp: models::GetSimulationResponse = self.0.get(url).await?;
        Ok(resp.simulation)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/simulations/{id}"));
        self.0.delete(url).await
    }

    pub async fn audio(&self, id: &str) -> Result<models::AudioUrlResponse, ApiError> {
        let url = self.0.url(&format!("/v1/simulations/{id}/audio"));
        self.0.get(url).await
    }

    pub async fn list_metrics(
        &self,
        id: &str,
    ) -> Result<models::ListSimulationMetricsResponse, ApiError> {
        let url = self.0.url(&format!("/v1/simulations/{id}/metrics"));
        self.0.get(url).await
    }

    pub async fn get_metric(
        &self,
        id: &str,
        metric_path_id: &str,
    ) -> Result<models::MetricDetailResponse, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/simulations/{id}/metrics/{metric_path_id}"));
        self.0.get(url).await
    }

    pub async fn resimulate(
        &self,
        id: &str,
        dev_id: Option<&str>,
    ) -> Result<models::Simulation, ApiError> {
        let url = self.0.url(&format!("/v1/simulations/{id}/resimulate"));
        let req = models::ResimulateRequest {
            dev_id: dev_id.map(String::from),
        };
        let resp: models::GetSimulationResponse = self.0.post(url, &req).await?;
        Ok(resp.simulation)
    }

    pub async fn update(
        &self,
        id: &str,
        notes: Option<String>,
        is_public: Option<bool>,
    ) -> Result<models::Simulation, ApiError> {
        let url = self.0.url(&format!("/v1/simulations/{id}"));
        let req = models::UpdateSimulationRequest { notes, is_public };
        let resp: models::GetSimulationResponse = self.0.patch(url, &req).await?;
        Ok(resp.simulation)
    }
}

impl SimulatedConversationsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListSimulationsResponse, ApiError> {
        let mut url = self.0.url("/v1/conversations/simulated");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Simulation, ApiError> {
        let url = self.0.url(&format!("/v1/conversations/simulated/{id}"));
        let resp: models::GetSimulationResponse = self.0.get(url).await?;
        Ok(resp.simulation)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/conversations/simulated/{id}"));
        self.0.delete(url).await
    }

    pub async fn audio(&self, id: &str) -> Result<models::AudioUrlResponse, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/conversations/simulated/{id}/audio"));
        self.0.get(url).await
    }

    pub async fn list_metrics(
        &self,
        id: &str,
    ) -> Result<models::ListSimulationMetricsResponse, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/conversations/simulated/{id}/metrics"));
        self.0.get(url).await
    }

    pub async fn get_metric(
        &self,
        id: &str,
        metric_path_id: &str,
    ) -> Result<models::MetricDetailResponse, ApiError> {
        let url = self.0.url(&format!(
            "/v1/conversations/simulated/{id}/metrics/{metric_path_id}"
        ));
        self.0.get(url).await
    }

    pub async fn resimulate(
        &self,
        id: &str,
        dev_id: Option<&str>,
    ) -> Result<models::Simulation, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/conversations/simulated/{id}/resimulate"));
        let req = models::ResimulateRequest {
            dev_id: dev_id.map(String::from),
        };
        let resp: models::GetSimulationResponse = self.0.post(url, &req).await?;
        Ok(resp.simulation)
    }

    pub async fn update(
        &self,
        id: &str,
        notes: Option<String>,
        is_public: Option<bool>,
    ) -> Result<models::Simulation, ApiError> {
        let url = self.0.url(&format!("/v1/conversations/simulated/{id}"));
        let req = models::UpdateSimulationRequest { notes, is_public };
        let resp: models::GetSimulationResponse = self.0.patch(url, &req).await?;
        Ok(resp.simulation)
    }
}

impl TestSetsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListTestSetsResponse, ApiError> {
        let mut url = self.0.url("/v1/test-sets");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::TestSet, ApiError> {
        let url = self.0.url(&format!("/v1/test-sets/{id}"));
        let resp: models::GetTestSetResponse = self.0.get(url).await?;
        Ok(resp.test_set)
    }

    pub async fn create(
        &self,
        req: models::CreateTestSetRequest,
    ) -> Result<models::TestSet, ApiError> {
        let url = self.0.url("/v1/test-sets");
        let resp: models::CreateTestSetResponse = self.0.post(url, &req).await?;
        Ok(resp.test_set)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateTestSetRequest,
    ) -> Result<models::TestSet, ApiError> {
        let url = self.0.url(&format!("/v1/test-sets/{id}"));
        let resp: models::UpdateTestSetResponse = self.0.patch(url, &req).await?;
        Ok(resp.test_set)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/test-sets/{id}"));
        self.0.delete(url).await
    }
}

impl TestCasesClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListTestCasesResponse, ApiError> {
        let mut url = self.0.url("/v1/test-cases");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::TestCase, ApiError> {
        let url = self.0.url(&format!("/v1/test-cases/{id}"));
        let resp: models::GetTestCaseResponse = self.0.get(url).await?;
        Ok(resp.test_case)
    }

    pub async fn create(
        &self,
        req: models::CreateTestCaseRequest,
    ) -> Result<models::TestCase, ApiError> {
        let url = self.0.url("/v1/test-cases");
        let resp: models::CreateTestCaseResponse = self.0.post(url, &req).await?;
        Ok(resp.test_case)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateTestCaseRequest,
    ) -> Result<models::TestCase, ApiError> {
        let url = self.0.url(&format!("/v1/test-cases/{id}"));
        let resp: models::UpdateTestCaseResponse = self.0.patch(url, &req).await?;
        Ok(resp.test_case)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/test-cases/{id}"));
        self.0.delete(url).await
    }

    pub async fn media_upload_url(
        &self,
        test_case_id: &str,
        filename: &str,
        mime_type: &str,
    ) -> Result<models::MediaUploadUrlResponse, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/test-cases/{test_case_id}/media:upload-url"));
        let req = models::MediaUploadUrlRequest {
            filename: filename.to_string(),
            mime_type: mime_type.to_string(),
        };
        self.0.post(url, &req).await
    }
}

impl PersonasClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListPersonasResponse, ApiError> {
        let mut url = self.0.url("/v1/personas");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Persona, ApiError> {
        let url = self.0.url(&format!("/v1/personas/{id}"));
        let resp: models::GetPersonaResponse = self.0.get(url).await?;
        Ok(resp.persona)
    }

    pub async fn create(
        &self,
        req: models::CreatePersonaRequest,
    ) -> Result<models::Persona, ApiError> {
        let url = self.0.url("/v1/personas");
        let resp: models::CreatePersonaResponse = self.0.post(url, &req).await?;
        Ok(resp.persona)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdatePersonaRequest,
    ) -> Result<models::Persona, ApiError> {
        let url = self.0.url(&format!("/v1/personas/{id}"));
        let resp: models::UpdatePersonaResponse = self.0.patch(url, &req).await?;
        Ok(resp.persona)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/personas/{id}"));
        self.0.delete(url).await
    }

    pub async fn list_phone_numbers(&self) -> Result<models::ListPhoneNumbersResponse, ApiError> {
        let url = self.0.url("/v1/personas/phone-numbers");
        self.0.get(url).await
    }

    pub async fn list_background_sounds(
        &self,
        include_archived: bool,
    ) -> Result<models::ListBackgroundSoundsResponse, ApiError> {
        let mut url = self.0.url("/v1/personas/background-sounds");
        if include_archived {
            url.query_pairs_mut()
                .append_pair("include_archived", "true");
        }
        self.0.get(url).await
    }

    pub async fn create_background_sound(
        &self,
        req: models::CreateBackgroundSoundRequest,
    ) -> Result<models::CreateBackgroundSoundResponse, ApiError> {
        let url = self.0.url("/v1/personas/background-sounds");
        self.0.post(url, &req).await
    }

    pub async fn complete_background_sound_upload(
        &self,
        id: &str,
    ) -> Result<models::BackgroundSoundResource, ApiError> {
        let id = encode_path_segment(id);
        let url = self
            .0
            .url(&format!("/v1/personas/background-sounds/{id}/complete"));
        let resp: models::CompleteBackgroundSoundResponse = self.0.post_empty(url).await?;
        Ok(resp.background_sound)
    }

    pub async fn update_background_sound(
        &self,
        id: &str,
        req: models::UpdateBackgroundSoundRequest,
    ) -> Result<models::BackgroundSoundResource, ApiError> {
        let id = encode_path_segment(id);
        let url = self.0.url(&format!("/v1/personas/background-sounds/{id}"));
        let resp: models::UpdateBackgroundSoundResponse = self.0.patch(url, &req).await?;
        Ok(resp.background_sound)
    }

    pub async fn list_voices(&self) -> Result<models::ListVoicesResponse, ApiError> {
        let url = self.0.url("/v1/personas/voices");
        self.0.get(url).await
    }
}

impl MetricsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
        include_builtin: bool,
    ) -> Result<models::ListMetricsResponse, ApiError> {
        let mut url = self.0.url("/v1/metrics");
        params.apply_to(&mut url);
        if include_builtin {
            url.query_pairs_mut().append_pair("include_builtin", "true");
        }
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Metric, ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{id}"));
        let resp: models::GetMetricResponse = self.0.get(url).await?;
        Ok(resp.metric)
    }

    pub async fn create(
        &self,
        req: models::CreateMetricRequest,
    ) -> Result<models::Metric, ApiError> {
        let url = self.0.url("/v1/metrics");
        let resp: models::CreateMetricResponse = self.0.post(url, &req).await?;
        Ok(resp.metric)
    }

    pub async fn duplicate(&self, id: &str) -> Result<models::Metric, ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{id}/duplicate"));
        let resp: models::GetMetricResponse = self.0.post_empty(url).await?;
        Ok(resp.metric)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateMetricRequest,
    ) -> Result<models::Metric, ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{id}"));
        let resp: models::UpdateMetricResponse = self.0.patch(url, &req).await?;
        Ok(resp.metric)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{id}"));
        self.0.delete(url).await
    }

    pub async fn test(
        &self,
        id: &str,
        req: models::TestMetricRequest,
    ) -> Result<models::TestMetricResponse, ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{id}/test"));
        self.0.post(url, &req).await
    }

    pub async fn list_versions(
        &self,
        metric_id: &str,
    ) -> Result<models::ListMetricVersionsResponse, ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{metric_id}/versions"));
        self.0.get(url).await
    }

    pub async fn list_baselines(
        &self,
        metric_id: &str,
        params: models::ListParams,
    ) -> Result<models::ListBaselinesResponse, ApiError> {
        let mut url = self.0.url(&format!("/v1/metrics/{metric_id}/baselines"));
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get_baseline(
        &self,
        metric_id: &str,
        baseline_id: &str,
    ) -> Result<models::Baseline, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/metrics/{metric_id}/baselines/{baseline_id}"));
        self.0.get(url).await
    }

    pub async fn create_baseline(
        &self,
        metric_id: &str,
        req: serde_json::Value,
    ) -> Result<models::Baseline, ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{metric_id}/baselines"));
        self.0.post(url, &req).await
    }

    pub async fn update_baseline(
        &self,
        metric_id: &str,
        baseline_id: &str,
        req: serde_json::Value,
    ) -> Result<models::Baseline, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/metrics/{metric_id}/baselines/{baseline_id}"));
        self.0.patch(url, &req).await
    }

    pub async fn delete_baseline(
        &self,
        metric_id: &str,
        baseline_id: &str,
    ) -> Result<(), ApiError> {
        let url = self
            .0
            .url(&format!("/v1/metrics/{metric_id}/baselines/{baseline_id}"));
        self.0.delete(url).await
    }

    pub async fn list_thresholds(
        &self,
        metric_id: &str,
    ) -> Result<models::ListThresholdsResponse, ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{metric_id}/thresholds"));
        self.0.get(url).await
    }

    pub async fn get_threshold(&self, metric_id: &str) -> Result<models::Threshold, ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{metric_id}/threshold"));
        self.0.get(url).await
    }

    pub async fn create_threshold(
        &self,
        metric_id: &str,
        req: serde_json::Value,
    ) -> Result<models::Threshold, ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{metric_id}/thresholds"));
        self.0.post(url, &req).await
    }

    pub async fn update_threshold(
        &self,
        metric_id: &str,
        req: serde_json::Value,
    ) -> Result<models::Threshold, ApiError> {
        let url = self.0.url(&format!("/v1/metrics/{metric_id}/threshold"));
        self.0.patch(url, &req).await
    }

    pub async fn delete_threshold(
        &self,
        metric_id: &str,
        threshold_id: &str,
    ) -> Result<(), ApiError> {
        let url = self.0.url(&format!(
            "/v1/metrics/{metric_id}/thresholds/{threshold_id}"
        ));
        self.0.delete(url).await
    }
}

impl PythonMetricDraftsClient<'_> {
    pub async fn create(
        &self,
        request: models::CreatePythonMetricDraftRequest,
    ) -> Result<models::PythonMetricDraftResponse, ApiError> {
        let url = self.0.url("/v1/python-metric-drafts");
        self.0.post(url, &request).await
    }

    pub async fn get(&self, draft_id: &str) -> Result<models::PythonMetricDraftResponse, ApiError> {
        let draft_id = encode_path_segment(draft_id);
        self.0
            .get(self.0.url(&format!("/v1/python-metric-drafts/{draft_id}")))
            .await
    }

    pub async fn create_preview(
        &self,
        draft_id: &str,
        request: models::PreviewPythonMetricRequest,
    ) -> Result<models::PythonMetricPreviewsResponse, ApiError> {
        let draft_id = encode_path_segment(draft_id);
        let url = self
            .0
            .url(&format!("/v1/python-metric-drafts/{draft_id}/previews"));
        self.0.post(url, &request).await
    }

    pub async fn get_preview(
        &self,
        draft_id: &str,
        preview_id: &str,
    ) -> Result<models::PythonMetricPreviewsResponse, ApiError> {
        let draft_id = encode_path_segment(draft_id);
        let preview_id = encode_path_segment(preview_id);
        self.0
            .get(self.0.url(&format!(
                "/v1/python-metric-drafts/{draft_id}/previews/{preview_id}"
            )))
            .await
    }

    pub async fn cancel_preview(
        &self,
        draft_id: &str,
        preview_id: &str,
    ) -> Result<models::PythonMetricPreviewsResponse, ApiError> {
        let draft_id = encode_path_segment(draft_id);
        let preview_id = encode_path_segment(preview_id);
        self.0
            .post_empty(self.0.url(&format!(
                "/v1/python-metric-drafts/{draft_id}/previews/{preview_id}/cancel"
            )))
            .await
    }

    pub async fn publish(
        &self,
        draft_id: &str,
        request: models::PublishPythonMetricRequest,
    ) -> Result<models::PublishPythonMetricResponse, ApiError> {
        let draft_id = encode_path_segment(draft_id);
        let url = self
            .0
            .url(&format!("/v1/python-metric-drafts/{draft_id}/publish"));
        self.0.post(url, &request).await
    }
}

impl MutationsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListMutationsResponse, ApiError> {
        let mut url = self
            .client
            .url(&format!("/v1/agents/{}/mutations", self.agent_id));
        params.apply_to(&mut url);
        self.client.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Mutation, ApiError> {
        let url = self
            .client
            .url(&format!("/v1/agents/{}/mutations/{id}", self.agent_id));
        let resp: models::GetMutationResponse = self.client.get(url).await?;
        Ok(resp.mutation)
    }

    pub async fn create(
        &self,
        req: models::CreateMutationRequest,
    ) -> Result<models::Mutation, ApiError> {
        let url = self
            .client
            .url(&format!("/v1/agents/{}/mutations", self.agent_id));
        let resp: models::CreateMutationResponse = self.client.post(url, &req).await?;
        Ok(resp.mutation)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateMutationRequest,
    ) -> Result<models::Mutation, ApiError> {
        let url = self
            .client
            .url(&format!("/v1/agents/{}/mutations/{id}", self.agent_id));
        let resp: models::UpdateMutationResponse = self.client.patch(url, &req).await?;
        Ok(resp.mutation)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self
            .client
            .url(&format!("/v1/agents/{}/mutations/{id}", self.agent_id));
        self.client.delete(url).await
    }
}

impl ApiKeysClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
        status: Option<models::ApiKeyStatus>,
        environment: Option<models::ApiKeyEnvironment>,
    ) -> Result<models::ListApiKeysResponse, ApiError> {
        let mut url = self.0.url("/v1/api-keys");
        params.apply_to(&mut url);
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(s) = status {
                pairs.append_pair("status", &s.to_string());
            }
            if let Some(e) = environment {
                pairs.append_pair("environment", &e.to_string());
            }
        }
        self.0.get(url).await
    }

    pub async fn create(
        &self,
        req: models::CreateApiKeyRequest,
    ) -> Result<models::ApiKey, ApiError> {
        let url = self.0.url("/v1/api-keys");
        let resp: models::CreateApiKeyResponse = self.0.post(url, &req).await?;
        Ok(resp.api_key)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateApiKeyRequest,
    ) -> Result<models::ApiKey, ApiError> {
        let url = self.0.url(&format!("/v1/api-keys/{id}"));
        let resp: models::UpdateApiKeyResponse = self.0.patch(url, &req).await?;
        Ok(resp.api_key)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/api-keys/{id}"));
        self.0.delete(url).await
    }
}

impl RunTemplatesClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListRunTemplatesResponse, ApiError> {
        let mut url = self.0.url("/v1/run-templates");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::RunTemplate, ApiError> {
        let url = self.0.url(&format!("/v1/run-templates/{id}"));
        let resp: models::GetRunTemplateResponse = self.0.get(url).await?;
        Ok(resp.run_template)
    }

    pub async fn create(
        &self,
        req: models::CreateRunTemplateRequest,
    ) -> Result<models::RunTemplate, ApiError> {
        let url = self.0.url("/v1/run-templates");
        let resp: models::CreateRunTemplateResponse = self.0.post(url, &req).await?;
        Ok(resp.run_template)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateRunTemplateRequest,
    ) -> Result<models::RunTemplate, ApiError> {
        let url = self.0.url(&format!("/v1/run-templates/{id}"));
        let resp: models::UpdateRunTemplateResponse = self.0.patch(url, &req).await?;
        Ok(resp.run_template)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/run-templates/{id}"));
        self.0.delete(url).await
    }
}

impl ScheduledRunsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
        enabled: Option<bool>,
        template_id: Option<&str>,
    ) -> Result<models::ListScheduledRunsResponse, ApiError> {
        let mut url = self.0.url("/v1/scheduled-runs");
        params.apply_to(&mut url);
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(e) = enabled {
                pairs.append_pair("enabled", &e.to_string());
            }
            if let Some(tid) = template_id {
                pairs.append_pair("template_id", tid);
            }
        }
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::ScheduledRun, ApiError> {
        let url = self.0.url(&format!("/v1/scheduled-runs/{id}"));
        let resp: models::GetScheduledRunResponse = self.0.get(url).await?;
        Ok(resp.scheduled_run)
    }

    pub async fn create(
        &self,
        req: models::CreateScheduledRunRequest,
    ) -> Result<models::ScheduledRun, ApiError> {
        let url = self.0.url("/v1/scheduled-runs");
        let resp: models::CreateScheduledRunResponse = self.0.post(url, &req).await?;
        Ok(resp.scheduled_run)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateScheduledRunRequest,
    ) -> Result<models::ScheduledRun, ApiError> {
        let url = self.0.url(&format!("/v1/scheduled-runs/{id}"));
        let resp: models::UpdateScheduledRunResponse = self.0.patch(url, &req).await?;
        Ok(resp.scheduled_run)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/scheduled-runs/{id}"));
        self.0.delete(url).await
    }
}

impl ModelsClient<'_> {
    pub async fn list_metric_models(&self) -> Result<models::ListMetricModelsResponse, ApiError> {
        let url = self.0.url("/v1/models/metric");
        self.0.get(url).await
    }
}

impl DashboardsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListDashboardsResponse, ApiError> {
        let mut url = self.0.url("/v1/dashboards");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Dashboard, ApiError> {
        let url = self.0.url(&format!("/v1/dashboards/{id}"));
        let resp: models::GetDashboardResponse = self.0.get(url).await?;
        Ok(resp.dashboard)
    }

    pub async fn create(
        &self,
        req: models::CreateDashboardRequest,
    ) -> Result<models::Dashboard, ApiError> {
        let url = self.0.url("/v1/dashboards");
        let resp: models::CreateDashboardResponse = self.0.post(url, &req).await?;
        Ok(resp.dashboard)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateDashboardRequest,
    ) -> Result<models::Dashboard, ApiError> {
        let url = self.0.url(&format!("/v1/dashboards/{id}"));
        let resp: models::UpdateDashboardResponse = self.0.patch(url, &req).await?;
        Ok(resp.dashboard)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/dashboards/{id}"));
        self.0.delete(url).await
    }
}

impl ReviewAnnotationsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListReviewAnnotationsResponse, ApiError> {
        let mut url = self.0.url("/v1/review-annotations");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::ReviewAnnotation, ApiError> {
        let url = self.0.url(&format!("/v1/review-annotations/{id}"));
        let resp: models::GetReviewAnnotationResponse = self.0.get(url).await?;
        Ok(resp.review_annotation)
    }

    pub async fn create(
        &self,
        req: models::CreateReviewAnnotationRequest,
    ) -> Result<models::ReviewAnnotation, ApiError> {
        let url = self.0.url("/v1/review-annotations");
        let resp: models::CreateReviewAnnotationResponse = self.0.post(url, &req).await?;
        Ok(resp.review_annotation)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateReviewAnnotationRequest,
    ) -> Result<models::ReviewAnnotation, ApiError> {
        let url = self.0.url(&format!("/v1/review-annotations/{id}"));
        let resp: models::UpdateReviewAnnotationResponse = self.0.patch(url, &req).await?;
        Ok(resp.review_annotation)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/review-annotations/{id}"));
        self.0.delete(url).await
    }
}

impl ReviewProjectsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListReviewProjectsResponse, ApiError> {
        let mut url = self.0.url("/v1/review-projects");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::ReviewProject, ApiError> {
        let url = self.0.url(&format!("/v1/review-projects/{id}"));
        let resp: models::GetReviewProjectResponse = self.0.get(url).await?;
        Ok(resp.review_project)
    }

    pub async fn create(
        &self,
        req: models::CreateReviewProjectRequest,
    ) -> Result<models::ReviewProject, ApiError> {
        let url = self.0.url("/v1/review-projects");
        let resp: models::CreateReviewProjectResponse = self.0.post(url, &req).await?;
        Ok(resp.review_project)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateReviewProjectRequest,
    ) -> Result<models::ReviewProject, ApiError> {
        let url = self.0.url(&format!("/v1/review-projects/{id}"));
        let resp: models::UpdateReviewProjectResponse = self.0.patch(url, &req).await?;
        Ok(resp.review_project)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/review-projects/{id}"));
        self.0.delete(url).await
    }
}

impl ReportsClient<'_> {
    pub async fn list(
        &self,
        cursor: Option<&str>,
        limit: Option<u32>,
    ) -> Result<models::ListReportsResponse, ApiError> {
        let mut url = self.0.url("/v1/reports");
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(cursor) = cursor {
                pairs.append_pair("cursor", cursor);
            }
            if let Some(limit) = limit {
                pairs.append_pair("limit", &limit.to_string());
            }
        }
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Report, ApiError> {
        let url = self.0.url(&format!("/v1/reports/{id}"));
        let resp: models::GetReportResponse = self.0.get(url).await?;
        Ok(resp.report)
    }

    pub async fn create(
        &self,
        req: models::CreateReportRequest,
    ) -> Result<models::Report, ApiError> {
        let url = self.0.url("/v1/reports");
        let resp: models::CreateReportResponse = self.0.post(url, &req).await?;
        Ok(resp.report)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateReportRequest,
    ) -> Result<models::Report, ApiError> {
        let url = self.0.url(&format!("/v1/reports/{id}"));
        let resp: models::UpdateReportResponse = self.0.patch(url, &req).await?;
        Ok(resp.report)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/reports/{id}"));
        self.0.delete(url).await
    }

    pub async fn rows(
        &self,
        id: &str,
        cursor: Option<&str>,
        limit: Option<u32>,
        metric_ids: Option<&str>,
        simulation_output_ids: Option<&str>,
    ) -> Result<models::ListReportRowsResponse, ApiError> {
        let mut url = self.0.url(&format!("/v1/reports/{id}/rows"));
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(cursor) = cursor {
                pairs.append_pair("cursor", cursor);
            }
            if let Some(limit) = limit {
                pairs.append_pair("limit", &limit.to_string());
            }
            if let Some(metric_ids) = metric_ids {
                pairs.append_pair("metric_ids", metric_ids);
            }
            if let Some(simulation_output_ids) = simulation_output_ids {
                pairs.append_pair("simulation_output_ids", simulation_output_ids);
            }
        }
        self.0.get(url).await
    }
}

impl WidgetsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListWidgetsResponse, ApiError> {
        let mut url = self
            .client
            .url(&format!("/v1/dashboards/{}/widgets", self.dashboard_id));
        params.apply_to(&mut url);
        self.client.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Widget, ApiError> {
        let url = self.client.url(&format!(
            "/v1/dashboards/{}/widgets/{id}",
            self.dashboard_id
        ));
        let resp: models::GetWidgetResponse = self.client.get(url).await?;
        Ok(resp.widget)
    }

    pub async fn create(
        &self,
        req: models::CreateWidgetRequest,
    ) -> Result<models::Widget, ApiError> {
        let url = self
            .client
            .url(&format!("/v1/dashboards/{}/widgets", self.dashboard_id));
        let resp: models::CreateWidgetResponse = self.client.post(url, &req).await?;
        Ok(resp.widget)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateWidgetRequest,
    ) -> Result<models::Widget, ApiError> {
        let url = self.client.url(&format!(
            "/v1/dashboards/{}/widgets/{id}",
            self.dashboard_id
        ));
        let resp: models::UpdateWidgetResponse = self.client.patch(url, &req).await?;
        Ok(resp.widget)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.client.url(&format!(
            "/v1/dashboards/{}/widgets/{id}",
            self.dashboard_id
        ));
        self.client.delete(url).await
    }
}

impl MonitorsClient<'_> {
    pub async fn list(
        &self,
        params: models::ListParams,
    ) -> Result<models::ListMonitorsResponse, ApiError> {
        let mut url = self.0.url("/v1/monitors");
        params.apply_to(&mut url);
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Monitor, ApiError> {
        let url = self.0.url(&format!("/v1/monitors/{id}"));
        let resp: models::GetMonitorResponse = self.0.get(url).await?;
        Ok(resp.monitor)
    }

    pub async fn create(
        &self,
        req: models::CreateMonitorRequest,
    ) -> Result<models::Monitor, ApiError> {
        let url = self.0.url("/v1/monitors");
        self.0.post(url, &req).await
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateMonitorRequest,
    ) -> Result<models::Monitor, ApiError> {
        let url = self.0.url(&format!("/v1/monitors/{id}"));
        self.0.patch(url, &req).await
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/monitors/{id}"));
        self.0.delete(url).await
    }

    pub async fn test_evaluate(
        &self,
        monitor_id: &str,
        run_id: &str,
    ) -> Result<models::TestEvaluateResponse, ApiError> {
        let url = self
            .0
            .url(&format!("/v1/monitors/{monitor_id}/test-evaluate"));
        let req = models::TestEvaluateRequest {
            run_id: run_id.to_string(),
        };
        self.0.post(url, &req).await
    }

    pub async fn list_events(
        &self,
        monitor_id: &str,
        params: models::ListParams,
    ) -> Result<models::ListMonitorEventsResponse, ApiError> {
        let mut url = self.0.url(&format!("/v1/monitors/{monitor_id}/events"));
        params.apply_to(&mut url);
        self.0.get(url).await
    }
}

impl TagsClient<'_> {
    pub async fn list(&self) -> Result<models::ListTagsResponse, ApiError> {
        let url = self.0.url("/v1/tags");
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Tag, ApiError> {
        let url = self.0.url(&format!("/v1/tags/{id}"));
        let resp: models::GetTagResponse = self.0.get(url).await?;
        Ok(resp.tag)
    }

    pub async fn create(&self, req: models::CreateTagRequest) -> Result<models::Tag, ApiError> {
        let url = self.0.url("/v1/tags");
        let resp: models::GetTagResponse = self.0.post(url, &req).await?;
        Ok(resp.tag)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateTagRequest,
    ) -> Result<models::Tag, ApiError> {
        let url = self.0.url(&format!("/v1/tags/{id}"));
        let resp: models::GetTagResponse = self.0.patch(url, &req).await?;
        Ok(resp.tag)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let url = self.0.url(&format!("/v1/tags/{id}"));
        self.0.delete(url).await
    }
}

impl TracesClient<'_> {
    pub async fn search(
        &self,
        request: models::TraceSearchRequest,
    ) -> Result<models::TraceSearchResponse, ApiError> {
        let url = self.0.url("/v1/traces/search");
        self.0.post(url, &request).await
    }

    pub async fn summary(
        &self,
        simulation_id: Option<&str>,
        conversation_id: Option<&str>,
    ) -> Result<models::TraceSummaryResponse, ApiError> {
        let mut url = self.0.url("/v1/traces/summary");
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(simulation_id) = simulation_id {
                pairs.append_pair("simulation_id", simulation_id);
            }
            if let Some(conversation_id) = conversation_id {
                pairs.append_pair("conversation_id", conversation_id);
            }
        }
        self.0.get(url).await
    }

    pub async fn spans(
        &self,
        simulation_output_id: &str,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<models::TraceSpansResponse, ApiError> {
        let mut url = self.0.url("/v1/traces/spans");
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("simulation_output_id", simulation_output_id);
            if let Some(limit) = limit {
                pairs.append_pair("limit", &limit.to_string());
            }
            if let Some(offset) = offset {
                pairs.append_pair("offset", &offset.to_string());
            }
        }
        self.0.get(url).await
    }
}

impl WorkspacesClient<'_> {
    pub async fn list(&self) -> Result<models::ListWorkspacesResponse, ApiError> {
        let url = self.0.url("/v1/workspaces");
        self.0.get(url).await
    }

    pub async fn get(&self, id: &str) -> Result<models::Workspace, ApiError> {
        let id = encode_path_segment(id);
        let url = self.0.url(&format!("/v1/workspaces/{id}"));
        let resp: models::WorkspaceResponse = self.0.get(url).await?;
        Ok(resp.workspace)
    }

    pub async fn create(
        &self,
        req: models::CreateWorkspaceRequest,
    ) -> Result<models::Workspace, ApiError> {
        let url = self.0.url("/v1/workspaces");
        let resp: models::WorkspaceResponse = self.0.post(url, &req).await?;
        Ok(resp.workspace)
    }

    pub async fn update(
        &self,
        id: &str,
        req: models::UpdateWorkspaceRequest,
    ) -> Result<models::Workspace, ApiError> {
        let id = encode_path_segment(id);
        let url = self.0.url(&format!("/v1/workspaces/{id}"));
        let resp: models::WorkspaceResponse = self.0.patch(url, &req).await?;
        Ok(resp.workspace)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let id = encode_path_segment(id);
        let url = self.0.url(&format!("/v1/workspaces/{id}"));
        self.0.delete(url).await
    }

    pub async fn archive(&self, id: &str) -> Result<models::Workspace, ApiError> {
        let id = encode_path_segment(id);
        let url = self.0.url(&format!("/v1/workspaces/{id}/archive"));
        let resp: models::WorkspaceResponse = self.0.post_empty(url).await?;
        Ok(resp.workspace)
    }
}
