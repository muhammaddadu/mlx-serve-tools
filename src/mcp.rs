use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Voice,
    Video,
    Sound,
    Music,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Voice {
    Emma,
    George,
    Cove,
    Ryan,
    Serena,
    Vivian,
    Aiden,
    Design,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Quality {
    Preview,
    Standard,
    Hd,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SubmitRequest {
    /// Type of media to generate.
    kind: Kind,
    /// Spoken text for voice jobs (up to 1500 characters), or a descriptive prompt for
    /// video, sound and music jobs (up to 4000 characters).
    #[schemars(length(min = 1, max = 4000))]
    input: String,
    /// Voice jobs only. Defaults to emma.
    #[serde(skip_serializing_if = "Option::is_none")]
    voice: Option<Voice>,
    /// Name returned by mlx_voices. Voice jobs only, omit voice and instructions.
    #[schemars(regex(pattern = "^[a-z0-9][a-z0-9-]{0,47}$"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    reference: Option<String>,
    /// Voice jobs using design or the built-in Qwen speakers (ryan, serena, vivian, aiden).
    /// Describe vocal characteristics or delivery; design requires instructions.
    #[schemars(length(min = 1, max = 1000))]
    #[serde(skip_serializing_if = "Option::is_none")]
    instructions: Option<String>,
    /// Video jobs only. Select the rendering quality.
    #[serde(skip_serializing_if = "Option::is_none")]
    quality: Option<Quality>,
    /// Music only. Optional sung words for ACE-Music V1 Flash. Omit for an instrumental.
    #[schemars(length(min = 1, max = 10000))]
    #[serde(skip_serializing_if = "Option::is_none")]
    lyrics: Option<String>,
    /// Target seconds for sound (1–30, default 5) or music (5–600, default 30).
    #[schemars(range(min = 1, max = 600))]
    #[serde(skip_serializing_if = "Option::is_none")]
    seconds: Option<u32>,
    /// Optional unsigned 32-bit generation seed.
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<u32>,
}

const UUID_PATTERN: &str = "^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$";

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct JobsRequest {
    /// UUID returned by mlx_submit. Leave absent to list jobs.
    #[schemars(regex(pattern = UUID_PATTERN))]
    id: Option<String>,
    /// Batch UUID returned by mlx_generate. Use instead of id for all named results.
    #[schemars(regex(pattern = UUID_PATTERN))]
    batch_id: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CancelRequest {
    /// UUID of the job to cancel.
    #[schemars(regex(pattern = UUID_PATTERN))]
    id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct UnloadRequest {
    /// Exact local model ID returned by mlx_status.
    model: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SaveVoiceRequest {
    /// ID of a completed synthetic voice job, 1 to 30 seconds long.
    #[schemars(regex(pattern = UUID_PATTERN))]
    id: String,
    /// Unique local reference name. Use lowercase letters, digits and hyphens.
    #[schemars(regex(pattern = "^[a-z0-9][a-z0-9-]{0,47}$"))]
    name: String,
}

struct MediaServer;

#[tool_router]
impl MediaServer {
    #[tool(
        description = "Inspect the local MLX services and their current availability before submitting media jobs.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn mlx_status(&self) -> CallToolResult {
        run(crate::status).await
    }

    #[tool(
        description = "List locally saved synthetic voice reference names for use in mlx_submit.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn mlx_voices(&self) -> CallToolResult {
        run(crate::queue::voices).await
    }

    #[tool(
        description = "On request, save a finished synthetic voice job as a named local WAV reference. Never overwrites a name. The reference survives job deletion. Use mlx_voices to list names and mlx_submit with reference to speak a new script.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn mlx_save_voice(
        &self,
        Parameters(request): Parameters<SaveVoiceRequest>,
    ) -> CallToolResult {
        run(move || crate::queue::save_voice(&request.name, &request.id)).await
    }

    #[tool(
        description = "Release an explicitly selected idle model from RAM. Never forces a busy model to stop or removes files.",
        annotations(destructive_hint = false, open_world_hint = false)
    )]
    async fn mlx_unload(&self, Parameters(request): Parameters<UnloadRequest>) -> CallToolResult {
        run(move || crate::unload(&request.model)).await
    }

    #[tool(
        description = "Queue a local voice, video, sound effect or music job. Returns a job ID immediately; call mlx_jobs with that ID to check progress and retrieve the output when ready.",
        annotations(destructive_hint = false, open_world_hint = false)
    )]
    async fn mlx_submit(&self, Parameters(request): Parameters<SubmitRequest>) -> CallToolResult {
        run(move || crate::submit(serde_json::to_value(request)?)).await
    }

    #[tool(
        description = "Queue 1–32 named shots, continuous voice takes, sound effects and music tracks in one request. Returns a batch_id for mlx_jobs and individual IDs for cancellation. No editing or mixing.",
        annotations(destructive_hint = false, open_world_hint = false)
    )]
    async fn mlx_generate(
        &self,
        Parameters(request): Parameters<crate::batch::Batch>,
    ) -> CallToolResult {
        run(move || request.generate()).await
    }

    #[tool(
        description = "List local media jobs or inspect one id or batch_id for progress and output paths.",
        annotations(open_world_hint = false)
    )]
    async fn mlx_jobs(&self, Parameters(request): Parameters<JobsRequest>) -> CallToolResult {
        run(move || crate::queue::lookup(request.id, request.batch_id)).await
    }

    #[tool(
        description = "Cancel a queued or active media generation job by its UUID.",
        annotations(destructive_hint = true, open_world_hint = false)
    )]
    async fn mlx_cancel(&self, Parameters(request): Parameters<CancelRequest>) -> CallToolResult {
        run(move || crate::queue::cancel(&request.id)).await
    }

    #[tool(
        description = "Resume processing the local media generation queue after it has stopped or been interrupted.",
        annotations(open_world_hint = false)
    )]
    async fn mlx_resume(&self) -> CallToolResult {
        run(crate::queue::resume).await
    }
}

#[tool_handler(
    name = "mlx-serve-tools",
    instructions = "Generate media using the local MLX services. Check mlx_status for availability, use mlx_submit for one job or mlx_generate for a batch, and poll mlx_jobs for results."
)]
impl ServerHandler for MediaServer {}

async fn run(operation: impl FnOnce() -> anyhow::Result<Value> + Send + 'static) -> CallToolResult {
    match tokio::task::spawn_blocking(operation).await {
        Ok(Ok(value)) if value.is_object() => CallToolResult::structured(value),
        // Older MCP protocol versions require structured content to be an object.
        Ok(Ok(value)) => CallToolResult::success(vec![ContentBlock::text(value.to_string())]),
        Ok(Err(error)) => CallToolResult::error(vec![ContentBlock::text(format!("{error:#}"))]),
        Err(error) => CallToolResult::error(vec![ContentBlock::text(format!(
            "Local tool execution failed: {error}"
        ))]),
    }
}

pub async fn serve() -> anyhow::Result<()> {
    let server = MediaServer.serve(rmcp::transport::stdio()).await?;
    server.waiting().await?;
    Ok(())
}
