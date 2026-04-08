use anyhow::{Context, Result, anyhow};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::time::sleep;

use crate::sync::retry::backoff_delay;

const DEFAULT_API_BASE_URL: &str = "https://api.familysearch.org";
const RETRY_ATTEMPTS: usize = 3;

#[derive(Debug, Clone)]
pub struct FamilySearchClient {
    pub token: String,
    pub api_base_url: String,
    pub client: reqwest::Client,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonData {
    pub person_id: String,
    pub raw: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationshipData {
    pub relationship_id: Option<String>,
    pub raw: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteData {
    pub note_key: Option<String>,
    pub raw: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceData {
    pub source_key: Option<String>,
    pub raw: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryData {
    pub memory_key: Option<String>,
    pub raw: Value,
}

impl FamilySearchClient {
    #[must_use]
    pub fn new(token: String) -> Self {
        Self::new_with_base_url(token, DEFAULT_API_BASE_URL.to_string())
    }

    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn new_with_base_url(token: String, api_base_url: String) -> Self {
        let normalized_base = api_base_url.trim().trim_end_matches('/').to_string();
        let resolved_base = if normalized_base.is_empty() {
            DEFAULT_API_BASE_URL.to_string()
        } else {
            normalized_base
        };
        Self {
            token,
            api_base_url: resolved_base,
            client: reqwest::Client::new(),
        }
    }

    pub async fn get_person(&self, id: &str) -> Result<PersonData> {
        let path = format!("/platform/tree/persons/{id}");
        let raw = self.get_json_with_retry(&path).await?;

        let person_raw = raw
            .get("persons")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .cloned()
            .unwrap_or(raw);

        Ok(PersonData {
            person_id: id.to_string(),
            raw: person_raw,
        })
    }

    pub async fn get_person_relationships(&self, id: &str) -> Result<Vec<RelationshipData>> {
        let raw = self.get_person_relationships_payload(id).await?;
        let items = extract_array(
            &raw,
            &[
                "relationships",
                "childAndParentsRelationships",
                "coupleRelationships",
            ],
        );

        Ok(items
            .into_iter()
            .map(|raw| RelationshipData {
                relationship_id: raw
                    .get("id")
                    .and_then(Value::as_str)
                    .map(ToString::to_string),
                raw,
            })
            .collect())
    }

    pub async fn get_person_relationships_payload(&self, id: &str) -> Result<Value> {
        let primary_path = format!("/platform/tree/persons/{id}/relationships");
        match self.get_json_with_retry(&primary_path).await {
            Ok(value) => Ok(value),
            Err(primary_err) => {
                let fallback_path = format!("/platform/tree/persons/{id}/families");
                match self.get_json_with_retry(&fallback_path).await {
                    Ok(value) => Ok(value),
                    Err(fallback_err) => Err(anyhow!(
                        "familysearch relationships failed for {id}: primary={primary_err}; fallback={fallback_err}"
                    )),
                }
            }
        }
    }

    pub async fn get_person_notes(&self, id: &str) -> Result<Vec<NoteData>> {
        let path = format!("/platform/tree/persons/{id}/notes");
        let raw = self.get_json_with_retry(&path).await?;
        let items = extract_array(&raw, &["notes"]);

        Ok(items
            .into_iter()
            .map(|raw| NoteData {
                note_key: raw
                    .get("id")
                    .and_then(Value::as_str)
                    .map(ToString::to_string),
                raw,
            })
            .collect())
    }

    pub async fn get_person_sources(&self, id: &str) -> Result<Vec<SourceData>> {
        let path = format!("/platform/tree/persons/{id}/sources");
        let raw = self.get_json_with_retry(&path).await?;
        let items = extract_array(&raw, &["sourceDescriptions", "sources"]);

        Ok(items
            .into_iter()
            .map(|raw| SourceData {
                source_key: raw
                    .get("id")
                    .and_then(Value::as_str)
                    .map(ToString::to_string),
                raw,
            })
            .collect())
    }

    pub async fn get_person_memories(&self, id: &str) -> Result<Vec<MemoryData>> {
        let path = format!("/platform/tree/persons/{id}/memories");
        let raw = self.get_json_with_retry(&path).await?;
        let items = extract_array(&raw, &["memories", "sourceDescriptions"]);

        Ok(items
            .into_iter()
            .map(|raw| MemoryData {
                memory_key: raw
                    .get("id")
                    .and_then(Value::as_str)
                    .map(ToString::to_string),
                raw,
            })
            .collect())
    }

    /// Fetch DNA matches for a person from FamilySearch.
    /// Endpoint: `GET /platform/dna/persons/{pid}/matches`
    /// Requires the DNA scope in the OAuth token. Returns a list of `DnaMatchInput`
    /// records ready to be stored with `replace_dna_matches`.
    pub async fn get_dna_matches(
        &self,
        pid: &str,
    ) -> Result<Vec<crate::db::dna_segments::DnaMatchInput>> {
        let path = format!("/platform/dna/persons/{pid}/matches");
        let raw = self
            .get_json_with_retry(&path)
            .await
            .with_context(|| format!("fetch FS DNA matches for {pid}"))?;

        // FS DNA matches response: { "dnaMatches": [ { ... }, ... ] }
        let items = extract_array(&raw, &["dnaMatches", "entries"]);
        let mut out = Vec::with_capacity(items.len());

        for item in &items {
            // Name: nested under matchedPerson or person
            let name: String = item
                .pointer("/matchedPerson/names/0/nameForms/0/fullText")
                .or_else(|| item.pointer("/person/names/0/nameForms/0/fullText"))
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Unknown")
                .to_string();

            // Shared cM
            let total_cm: Option<f64> = item
                .pointer("/sharedDna/centiMorgans")
                .or_else(|| item.pointer("/metrics/sharedDNA"))
                .or_else(|| item.pointer("/totalCentimorgans"))
                .and_then(Value::as_f64);

            // Shared segments
            let segments_count: Option<i64> = item
                .pointer("/sharedDna/segments")
                .or_else(|| item.pointer("/metrics/sharedSegments"))
                .or_else(|| item.pointer("/segmentCount"))
                .and_then(Value::as_i64);

            // Predicted relationship
            let predicted_relationship: Option<String> = item
                .pointer("/relationship/label")
                .or_else(|| item.pointer("/predictedRelationship"))
                .or_else(|| item.pointer("/relationship"))
                .and_then(Value::as_str)
                .map(str::to_string);

            // Side (paternal/maternal)
            let side: Option<String> = item
                .pointer("/side")
                .and_then(Value::as_str)
                .map(str::to_string);

            out.push(crate::db::dna_segments::DnaMatchInput {
                match_name: name,
                total_cm,
                segments_count,
                predicted_relationship,
                side,
                notes: serde_json::json!({"source": "familysearch"}),
                segments: Vec::new(),
            });
        }

        Ok(out)
    }

    pub async fn get_current_user_name(&self) -> Result<Option<String>> {
        let raw = self.get_json_with_retry("/platform/users/current").await?;

        let name = raw
            .get("users")
            .and_then(Value::as_array)
            .and_then(|users| users.first())
            .and_then(|user| user.get("displayName"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToString::to_string);

        Ok(name)
    }

    pub async fn validate_tree_access(&self) -> Result<()> {
        self.get_json_with_retry("/platform/tree/current-person")
            .await
            .map(|_| ())
    }

    /// Download raw bytes from an arbitrary URL using the bearer token (for media/portraits).
    /// Returns (bytes, content_type) so callers can determine the file extension.
    pub async fn fetch_bytes(&self, url: &str) -> Result<(Vec<u8>, Option<String>)> {
        let mut last_error: Option<anyhow::Error> = None;
        for attempt in 1..=RETRY_ATTEMPTS {
            let response = self
                .client
                .get(url)
                .bearer_auth(&self.token)
                .header(
                    "Accept",
                    "image/jpeg, image/png, image/webp, image/gif, image/*, */*",
                )
                .send()
                .await;
            match response {
                Ok(resp) if resp.status().is_success() => {
                    let content_type = resp
                        .headers()
                        .get("content-type")
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s.split(';').next().unwrap_or(s).trim().to_string());
                    let bytes = resp
                        .bytes()
                        .await
                        .with_context(|| format!("read bytes from {url}"))?;
                    return Ok((bytes.to_vec(), content_type));
                }
                Ok(resp) => {
                    let status = resp.status();
                    let body = resp
                        .text()
                        .await
                        .unwrap_or_else(|_| String::from("<body unavailable>"));
                    last_error = Some(anyhow!(
                        "media fetch failed (attempt {attempt}/{RETRY_ATTEMPTS}, status {status}): {body}"
                    ));
                    if !is_retryable_status(status) || attempt == RETRY_ATTEMPTS {
                        break;
                    }
                    sleep(backoff_delay(attempt as u32)).await;
                }
                Err(err) => {
                    last_error = Some(anyhow!(
                        "media fetch failed (attempt {attempt}/{RETRY_ATTEMPTS}): {err}"
                    ));
                    if attempt == RETRY_ATTEMPTS {
                        break;
                    }
                    sleep(backoff_delay(attempt as u32)).await;
                }
            }
        }
        Err(last_error.unwrap_or_else(|| anyhow!("media fetch failed without error")))
    }

    async fn get_json_with_retry(&self, path: &str) -> Result<Value> {
        let url = format!("{}{}", self.api_base_url, path);
        let mut last_error: Option<anyhow::Error> = None;

        for attempt in 1..=RETRY_ATTEMPTS {
            let response = self
                .client
                .get(&url)
                .bearer_auth(&self.token)
                .header("Accept", "application/json")
                .send()
                .await;

            match response {
                Ok(resp) if resp.status().is_success() => {
                    let payload = resp
                        .json::<Value>()
                        .await
                        .with_context(|| format!("decode familysearch json {url}"))?;
                    return Ok(payload);
                }
                Ok(resp) => {
                    let status = resp.status();
                    let body = resp
                        .text()
                        .await
                        .unwrap_or_else(|_| String::from("<body unavailable>"));

                    last_error = Some(anyhow!(
                        "familysearch request failed (attempt {attempt}/{RETRY_ATTEMPTS}, status {status}): {body}"
                    ));

                    if !is_retryable_status(status) || attempt == RETRY_ATTEMPTS {
                        break;
                    }
                    sleep(backoff_delay(attempt as u32)).await;
                }
                Err(err) => {
                    last_error = Some(anyhow!(
                        "familysearch request failed (attempt {attempt}/{RETRY_ATTEMPTS}): {err}"
                    ));

                    if attempt == RETRY_ATTEMPTS {
                        break;
                    }
                    sleep(backoff_delay(attempt as u32)).await;
                }
            }
        }

        Err(last_error
            .unwrap_or_else(|| anyhow!("familysearch request failed without error details")))
    }
}

// ── PersonDataProvider impl ──────────────────────────────────────────────────

#[async_trait::async_trait]
impl crate::sync::provider::PersonDataProvider for FamilySearchClient {
    async fn get_person(&self, id: &str) -> anyhow::Result<PersonData> {
        self.get_person(id).await
    }

    async fn get_person_relationships_payload(
        &self,
        id: &str,
    ) -> anyhow::Result<serde_json::Value> {
        self.get_person_relationships_payload(id).await
    }

    async fn get_person_notes(&self, id: &str) -> anyhow::Result<Vec<NoteData>> {
        self.get_person_notes(id).await
    }

    async fn get_person_sources(&self, id: &str) -> anyhow::Result<Vec<SourceData>> {
        self.get_person_sources(id).await
    }

    async fn get_person_memories(&self, id: &str) -> anyhow::Result<Vec<MemoryData>> {
        self.get_person_memories(id).await
    }

    async fn fetch_bytes(&self, url: &str) -> anyhow::Result<(Vec<u8>, Option<String>)> {
        self.fetch_bytes(url).await
    }
}

fn extract_array(root: &Value, keys: &[&str]) -> Vec<Value> {
    for key in keys {
        if let Some(items) = root.get(*key).and_then(Value::as_array) {
            return items.clone();
        }
    }
    Vec::new()
}

fn is_retryable_status(status: StatusCode) -> bool {
    status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}
