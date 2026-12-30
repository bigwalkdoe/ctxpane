use anyhow::Result;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::service::RequestContext;
use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    handler::server::{
        router::prompt::PromptRouter, router::tool::ToolRouter, wrapper::Parameters,
    },
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, GetPromptResult,
        ListResourceTemplatesResult, ListResourcesResult, ListToolsResult, PaginatedRequestParams,
        PromptMessage, ReadResourceRequestParams, ReadResourceResult, Resource, ResourceContents,
        ResourceTemplate, Role, ServerCapabilities, ServerConfig,
    },
    prompt, prompt_handler, prompt_router, schemars, tool, tool_router,
};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct CtxpaneMcp {
    socket: PathBuf,
    tool_router: ToolRouter<Self>,
    prompt_router: PromptRouter<Self>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchContextArgs {
    /// Full-text query to search for.
    pub query: String,
    /// Source type: all, clipboard, window, windows, or scratchpad, or scratchpads.
    pub source_type: Option<String>,
    /// Only include items from the last N minutes.
    pub since_minutes: Option<u64>,
    /// Optional content type filter (stack_trace, git_diff, url, shell_command, json_payload, prose).
    pub content_type: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetClipboardItemArgs {
    /// Clipboard item ID.
    pub id: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct WriteScratchpadArgs {
    /// Scratchpad name (alphanumeric and hyphens).
    pub name: String,
    /// Scratchpad content.
    pub content: String,
    /// Write mode: replace (default) or append.
    pub mode: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ClearContextArgs {
    /// Scope: all, clipboard, windows, or scratchpads.
    pub scope: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ContextBundleArgs {
    /// Optional maximum characters for the bundle output.
    pub max_chars: Option<usize>,
}

impl CtxpaneMcp {
    pub fn new(socket: PathBuf) -> Self {
        Self {
            socket,
            tool_router: Self::tool_router(),
            prompt_router: Self::prompt_router(),
        }
    }

    fn socket(&self) -> &std::path::Path {
        &self.socket
    }
}

fn parse_source_type(s: Option<&str>) -> std::result::Result<crate::model::SourceType, String> {
    match s.map(|s| s.to_lowercase()).as_deref() {
        None | Some("all") => Ok(crate::model::SourceType::All),
        Some("clipboard") => Ok(crate::model::SourceType::Clipboard),
        Some("window") | Some("windows") => Ok(crate::model::SourceType::Window),
        Some("scratchpad") | Some("scratchpads") => Ok(crate::model::SourceType::Scratchpad),
        Some(other) => Err(format!("unknown source type: {other}")),
    }
}

fn parse_clear_scope(s: Option<&str>) -> std::result::Result<crate::model::ClearScope, String> {
    match s.unwrap_or("all").to_lowercase().as_str() {
        "all" => Ok(crate::model::ClearScope::All),
        "clipboard" => Ok(crate::model::ClearScope::Clipboard),
        "windows" | "window" => Ok(crate::model::ClearScope::Windows),
        "scratchpads" | "scratchpad" => Ok(crate::model::ClearScope::Scratchpads),
        other => Err(format!("unknown clear scope: {other}")),
    }
}

fn resource_text(uri: &str, text: String) -> ReadResourceResult {
    ReadResourceResult::new(vec![ResourceContents::text(text, uri)])
}

#[tool_router]
impl CtxpaneMcp {
    #[tool(
        description = "Search recent CtxPane context across clipboard, windows, and scratchpads. Use to recall earlier copied text or window titles; returns ranked hits. Boundary: queries the local CtxPane daemon only, never external sources.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn search_context(
        &self,
        Parameters(args): Parameters<SearchContextArgs>,
    ) -> std::result::Result<CallToolResult, ErrorData> {
        let source_type = parse_source_type(args.source_type.as_deref())
            .map_err(|e| ErrorData::invalid_params(e, None))?;
        let since_minutes = args.since_minutes.unwrap_or(24 * 60);
        let hits = crate::ipc::client::search_context(
            self.socket(),
            &args.query,
            source_type,
            since_minutes,
            args.content_type,
        )
        .await
        .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        let text = serde_json::to_string_pretty(&hits)
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
    }

    #[tool(
        description = "Get a bundled context snapshot: current window, recent clipboard, and scratchpads. Use to prime a session with fresh local context; optional max_chars trims output. Boundary: read-only snapshot from the local CtxPane daemon.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn get_context_bundle(
        &self,
        Parameters(args): Parameters<ContextBundleArgs>,
    ) -> std::result::Result<CallToolResult, ErrorData> {
        let status = crate::ipc::client::status(self.socket())
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        let clipboard = crate::ipc::client::recent_clipboard(self.socket(), 5)
            .await
            .unwrap_or_default();
        let pads = crate::ipc::client::list_scratchpads(self.socket())
            .await
            .unwrap_or_default();
        let bundle = serde_json::json!({
            "current_window": status.current_window,
            "recent_clipboard": clipboard,
            "scratchpads": pads.into_iter().map(|p| p.name).collect::<Vec<_>>(),
        });
        let mut text = serde_json::to_string_pretty(&bundle)
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        if let Some(max) = args.max_chars
            && text.len() > max
        {
            text.truncate(max);
            text.push_str("...[truncated]");
        }
        Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
    }

    #[tool(
        description = "Get a clipboard item by ID, including full content when available. Use to retrieve the full text behind a search hit. Boundary: read-only lookup in the local clipboard history.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn get_clipboard_item(
        &self,
        Parameters(args): Parameters<GetClipboardItemArgs>,
    ) -> std::result::Result<CallToolResult, ErrorData> {
        let item = crate::ipc::client::get_clipboard_item(self.socket(), &args.id)
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        let value = match item {
            Some(item) => {
                let mut obj = serde_json::to_value(&item)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                if item.mime_type.starts_with("image/")
                    && let serde_json::Value::Object(ref mut m) = obj
                {
                    let cached =
                        crate::ipc::client::get_clipboard_image_bytes(self.socket(), &args.id)
                            .await
                            .ok()
                            .flatten();
                    let available = cached.is_some();
                    m.insert(
                        "bytes_available".to_string(),
                        serde_json::Value::Bool(available),
                    );
                    m.insert(
                        "image_base64".to_string(),
                        cached
                            .map(serde_json::Value::String)
                            .unwrap_or(serde_json::Value::Null),
                    );
                }
                obj
            }
            None => serde_json::Value::Null,
        };
        let text = serde_json::to_string_pretty(&value)
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
    }

    #[tool(
        description = "Create or replace a named scratchpad. Use to persist a working note for later context bundles; replace overwrites. Boundary: writes only to CtxPane scratchpad storage.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn write_scratchpad(
        &self,
        Parameters(args): Parameters<WriteScratchpadArgs>,
    ) -> std::result::Result<CallToolResult, ErrorData> {
        let mode = args.mode.as_deref().unwrap_or("replace");
        let res =
            crate::ipc::client::write_scratchpad(self.socket(), &args.name, &args.content, mode)
                .await
                .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        let text = serde_json::to_string_pretty(&res)
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
    }

    #[tool(
        description = "Clear CtxPane context. Use to reset local context after a task; scope selects all, clipboard, windows, or scratchpads. Boundary: irreversible for the selected scope, local data only.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn clear_context(
        &self,
        Parameters(args): Parameters<ClearContextArgs>,
    ) -> std::result::Result<CallToolResult, ErrorData> {
        let scope = parse_clear_scope(args.scope.as_deref())
            .map_err(|e| ErrorData::invalid_params(e, None))?;
        let res = crate::ipc::client::clear(self.socket(), scope)
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        let text = serde_json::to_string_pretty(&res)
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
    }
}

#[prompt_router]
impl CtxpaneMcp {}

impl CtxpaneMcp {
    #[prompt]
    async fn explain_last_error(&self) -> std::result::Result<GetPromptResult, ErrorData> {
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(
            Role::User,
            "Summarize the most recent clipboard error and suggest a fix.",
        )]))
    }

    #[prompt]
    async fn summarize_context(&self) -> std::result::Result<GetPromptResult, ErrorData> {
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(
            Role::User,
            "Summarize the current CtxPane context (clipboard, windows, scratchpads) into a concise briefing.",
        )]))
    }

    #[prompt]
    async fn draft_scratchpad(&self) -> std::result::Result<GetPromptResult, ErrorData> {
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(
            Role::User,
            "Draft a new scratchpad named 'notes' from the current context and persist it via write_scratchpad.",
        )]))
    }
}

#[prompt_handler(router = self.prompt_router)]
impl ServerHandler for CtxpaneMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_prompts()
                .build(),
        )
        .with_instructions(
            "CtxPane MCP bridge - search and manage recent local clipboard, window, and scratchpad context.",
        )
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: rmcp::service::RequestContext<RoleServer>,
    ) -> std::result::Result<ListResourcesResult, ErrorData> {
        let mut resources = vec![
            Resource::new("ctxpane://now", "now")
                .with_description("Current CtxPane context snapshot")
                .with_mime_type("application/json"),
            Resource::new("ctxpane://clipboard/recent", "clipboard_recent")
                .with_description("Recent clipboard items")
                .with_mime_type("application/json"),
            Resource::new("ctxpane://windows/trail", "windows_trail")
                .with_description("Recent window focus trail")
                .with_mime_type("application/json"),
        ];
        if let Ok(pads) = crate::ipc::client::list_scratchpads(self.socket()).await {
            for pad in pads {
                resources.push(
                    Resource::new(
                        format!("ctxpane://scratchpad/{}", pad.name),
                        pad.name.clone(),
                    )
                    .with_description("Named CtxPane scratchpad")
                    .with_mime_type("text/plain"),
                );
            }
        }
        Ok(ListResourcesResult::with_all_items(resources))
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: rmcp::service::RequestContext<RoleServer>,
    ) -> std::result::Result<ListResourceTemplatesResult, ErrorData> {
        Ok(ListResourceTemplatesResult::with_all_items(vec![
            ResourceTemplate::new("ctxpane://scratchpad/{name}", "scratchpad")
                .with_description("Read a named CtxPane scratchpad")
                .with_mime_type("text/plain"),
        ]))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: rmcp::service::RequestContext<RoleServer>,
    ) -> std::result::Result<rmcp::model::ReadResourceResponse, ErrorData> {
        let uri = request.uri.as_str();
        let result = read_resource_uri(self.socket(), uri)
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        Ok(result.into())
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> std::result::Result<ListToolsResult, ErrorData> {
        let tools = self.tool_router.list_all();
        Ok(ListToolsResult {
            tools,
            next_cursor: None,
            ..Default::default()
        })
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> std::result::Result<CallToolResponse, ErrorData> {
        let ctx = ToolCallContext::new(self, request, context);
        self.tool_router.call(ctx).await
    }
}

async fn read_resource_uri(socket: &std::path::Path, uri: &str) -> Result<ReadResourceResult> {
    match uri {
        "ctxpane://clipboard/recent" => {
            let mut items = crate::ipc::client::recent_clipboard(socket, 10).await?;
            for item in items.iter_mut() {
                if let Some(c) = &mut item.content
                    && c.len() > 2000
                {
                    c.truncate(2000);
                }
            }
            Ok(resource_text(uri, serde_json::to_string_pretty(&items)?))
        }
        "ctxpane://now" => {
            let status = crate::ipc::client::status(socket).await?;
            let windows = crate::ipc::client::recent_windows(socket, 4)
                .await
                .unwrap_or_default();
            let pads = crate::ipc::client::list_scratchpads(socket)
                .await
                .unwrap_or_default();
            let now = serde_json::json!({
                "now": chrono::Utc::now().to_rfc3339(),
                "current_window": status.current_window,
                "previous_windows": windows.into_iter().skip(1).take(3).collect::<Vec<_>>(),
                "latest_clipboard": status.latest_clipboard,
                "scratchpads": pads.into_iter().map(|p| p.name).collect::<Vec<_>>(),
            });
            Ok(resource_text(uri, serde_json::to_string_pretty(&now)?))
        }
        "ctxpane://windows/trail" => {
            let items = crate::ipc::client::recent_windows(socket, 25).await?;
            Ok(resource_text(uri, serde_json::to_string_pretty(&items)?))
        }
        _ if uri.starts_with("ctxpane://scratchpad/") => {
            let name = uri.trim_start_matches("ctxpane://scratchpad/");
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                anyhow::bail!("invalid scratchpad name in resource URI: {uri}");
            }
            let pad = crate::ipc::client::get_scratchpad(socket, name).await?;
            let text = pad.map(|p| p.content).unwrap_or_default();
            Ok(resource_text(uri, text))
        }
        _ => anyhow::bail!("unknown resource URI: {uri}"),
    }
}

pub async fn run_stdio(socket: PathBuf) -> Result<()> {
    // Verify daemon is reachable before starting MCP stdio transport.
    crate::ipc::client::status(&socket).await?;
    let service = CtxpaneMcp::new(socket)
        .serve(rmcp::transport::stdio())
        .await?;
    service.waiting().await?;
    Ok(())
}

// Test helpers
pub async fn call_search_context(
    socket: &std::path::Path,
    query: &str,
    source_type: &str,
    since_minutes: u64,
) -> Result<serde_json::Value> {
    let source_type = parse_source_type(Some(source_type)).map_err(|e| anyhow::anyhow!(e))?;
    let hits =
        crate::ipc::client::search_context(socket, query, source_type, since_minutes, None).await?;
    Ok(serde_json::to_value(hits)?)
}

pub async fn read_resource_text(socket: &std::path::Path, uri: &str) -> Result<String> {
    let result = read_resource_uri(socket, uri).await?;
    let text = result
        .contents
        .into_iter()
        .filter_map(|c| match c {
            ResourceContents::TextResourceContents { text, .. } => Some(text),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    Ok(text)
}

pub async fn call_write_scratchpad(
    socket: &std::path::Path,
    name: &str,
    content: &str,
) -> Result<serde_json::Value> {
    let res = crate::ipc::client::write_scratchpad(socket, name, content, "replace").await?;
    Ok(serde_json::to_value(res)?)
}

pub async fn call_clear_context(
    socket: &std::path::Path,
    scope: &str,
) -> Result<serde_json::Value> {
    let scope = parse_clear_scope(Some(scope)).map_err(|e| anyhow::anyhow!(e))?;
    let res = crate::ipc::client::clear(socket, scope).await?;
    Ok(serde_json::to_value(res)?)
}

pub async fn call_get_clipboard_item(
    socket: &std::path::Path,
    id: &str,
) -> Result<serde_json::Value> {
    let item = crate::ipc::client::get_clipboard_item(socket, id).await?;
    Ok(serde_json::to_value(item)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_source_type_accepts_known_values() {
        assert!(matches!(
            parse_source_type(None).unwrap(),
            crate::model::SourceType::All
        ));
        assert!(matches!(
            parse_source_type(Some("all")).unwrap(),
            crate::model::SourceType::All
        ));
        assert!(matches!(
            parse_source_type(Some("clipboard")).unwrap(),
            crate::model::SourceType::Clipboard
        ));
        assert!(matches!(
            parse_source_type(Some("window")).unwrap(),
            crate::model::SourceType::Window
        ));
        assert!(matches!(
            parse_source_type(Some("windows")).unwrap(),
            crate::model::SourceType::Window
        ));
        assert!(matches!(
            parse_source_type(Some("scratchpad")).unwrap(),
            crate::model::SourceType::Scratchpad
        ));
        assert!(matches!(
            parse_source_type(Some("scratchpads")).unwrap(),
            crate::model::SourceType::Scratchpad
        ));
    }

    #[test]
    fn parse_source_type_rejects_unknown_values() {
        assert!(parse_source_type(Some("bogus")).is_err());
    }
}
