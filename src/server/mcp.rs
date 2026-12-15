//! MCP server served by the Hyper server processor
use std::sync::Arc;

use prosa::{
    core::{adaptor::Adaptor, error::ProcError},
    io::SocketAddr,
    tracing::{info, warn},
};
use rmcp::{
    ErrorData, ServerHandler,
    handler::server::skill_catalog::SkillCatalog,
    model::{
        ConstString, GetSkillRequestMethod, GetSkillResult, ListResourcesRequestMethod,
        ListResourcesResult, ListSkillsRequestMethod, ListSkillsResult,
        ReadResourceDirectoryRequestMethod, ReadResourceDirectoryResult, ReadResourceRequestMethod,
        ReadResourceResponse, ServerCapabilities,
    },
    transport::{
        StreamableHttpService, streamable_http_server::session::local::LocalSessionManager,
    },
};

use crate::{
    HyperProcError,
    server::{
        HyperResp,
        adaptor::HyperServerAdaptor,
        proc::{HyperServerProc, HyperServerSettings},
    },
};

/// Trait to define an MCP server handler served by [`McpServerAdaptor`]
///
/// The handler is cloned for every MCP session.
/// To call an internal service, a tool sends a [`RequestMsg`](prosa::core::msg::RequestMsg) to the queue of its processor,
/// [`get_service_queue`](prosa::core::proc::ProcParam::get_service_queue).
/// The processor relays it to the named service and sends the response or the error back on the request's response queue.
///
/// The handler serves the skills of the processor settings with [`McpSkills`].
pub trait McpServerHandler<M>: ServerHandler + Adaptor + Clone
where
    M: 'static
        + std::marker::Send
        + std::marker::Sync
        + std::marker::Sized
        + std::clone::Clone
        + std::fmt::Debug
        + prosa::core::msg::Tvf
        + std::default::Default,
{
    /// Create a new MCP server handler
    fn new(proc: &HyperServerProc<M>) -> Result<Self, Box<dyn ProcError + Send + Sync>>
    where
        Self: Sized;
}

#[doc(hidden)]
pub use rmcp;

/// Skills of the folder [`HyperServerSettings::skills`], served by an MCP server handler
///
/// The handler keeps it, declares it in [`ServerHandler::get_info`] with [`add_capabilities`](Self::add_capabilities),
/// calls [`reload`](Self::reload) from [`Adaptor::reload_config`], and answers the skills and resources methods of [`ServerHandler`] with [`mcp_skills!`](crate::mcp_skills).
/// Without a skills folder, nothing is declared and every method is not found.
///
/// Cloning it shares the loaded skills.
#[derive(Debug, Clone, Default)]
pub struct McpSkills(Option<Arc<SkillCatalog>>);

impl McpSkills {
    /// Load the skills of the settings folder, if one is set
    pub fn new(settings: &HyperServerSettings) -> Result<Self, HyperProcError> {
        Ok(McpSkills(
            settings
                .skills
                .as_ref()
                .map(SkillCatalog::from_dir)
                .transpose()?
                .map(Arc::new),
        ))
    }

    /// Declare the skills extension, with the resources capability it needs, when skills are served
    pub fn add_capabilities(&self, capabilities: &mut ServerCapabilities) {
        if self.0.is_some() {
            let skills = ServerCapabilities::builder()
                .enable_resources()
                .enable_skills_with_directory_read()
                .build();
            if capabilities.resources.is_none() {
                capabilities.resources = skills.resources;
            }
            capabilities
                .extensions
                .get_or_insert_default()
                .extend(skills.extensions.unwrap_or_default());
        }
    }

    /// Read the skills folder again.
    /// A folder that can't be read keeps the previous skills served
    pub fn reload(&self) {
        if let Some(catalog) = &self.0 {
            match catalog.reload() {
                Ok(true) => info!("MCP skills reloaded"),
                Ok(false) => {}
                Err(e) => warn!("Can't reload the MCP skills, keep the previous ones: {e}"),
            }
        }
    }

    /// Skills catalog, or the `R` method is not found when no skill is served
    fn catalog<R: ConstString>(&self) -> Result<&SkillCatalog, ErrorData> {
        self.0
            .as_deref()
            .ok_or_else(ErrorData::method_not_found::<R>)
    }

    /// Answer to `skills/list`
    pub fn list_skills(&self) -> Result<ListSkillsResult, ErrorData> {
        Ok(self.catalog::<ListSkillsRequestMethod>()?.list_skills())
    }

    /// Answer to `skills/get`
    pub fn get_skill(&self, uri: &str) -> Result<GetSkillResult, ErrorData> {
        self.catalog::<GetSkillRequestMethod>()?.get_skill(uri)
    }

    /// Answer to `resources/directory/read`
    pub fn read_resource_directory(
        &self,
        uri: &str,
    ) -> Result<ReadResourceDirectoryResult, ErrorData> {
        self.catalog::<ReadResourceDirectoryRequestMethod>()?
            .read_resource_directory(uri)
    }

    /// Answer to `resources/list`, with the `SKILL.md` of every skill
    pub fn list_resources(&self) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(
            self.catalog::<ListResourcesRequestMethod>()?.resources(),
        ))
    }

    /// Answer to `resources/read` for a skill file
    pub fn read_resource(&self, uri: &str) -> Result<ReadResourceResponse, ErrorData> {
        self.catalog::<ReadResourceRequestMethod>()?
            .read_resource(uri)
            .map(Into::into)
            .ok_or_else(|| ErrorData::resource_not_found(uri.to_string(), None))
    }
}

/// Implement the skills and resources methods of [`ServerHandler`](rmcp::ServerHandler) with the [`McpSkills`] field of the handler
///
/// Used inside the `impl ServerHandler` block, with the name of the field:
///
/// ```
/// use prosa_hyper::server::mcp::McpSkills;
/// use rmcp::{
///     ServerHandler,
///     model::{ServerCapabilities, ServerConfig},
/// };
///
/// #[derive(Clone)]
/// struct Server {
///     skills: McpSkills,
/// }
///
/// impl ServerHandler for Server {
///     fn get_info(&self) -> ServerConfig {
///         let mut capabilities = ServerCapabilities::builder().enable_tools().build();
///         self.skills.add_capabilities(&mut capabilities);
///         ServerConfig::new(capabilities)
///     }
///
///     prosa_hyper::mcp_skills!(skills);
/// }
/// ```
#[macro_export]
macro_rules! mcp_skills {
    ($field:ident) => {
        async fn list_skills(
            &self,
            _request: ::std::option::Option<
                $crate::server::mcp::rmcp::model::PaginatedRequestParams,
            >,
            _context: $crate::server::mcp::rmcp::service::RequestContext<
                $crate::server::mcp::rmcp::RoleServer,
            >,
        ) -> ::std::result::Result<
            $crate::server::mcp::rmcp::model::ListSkillsResult,
            $crate::server::mcp::rmcp::ErrorData,
        > {
            self.$field.list_skills()
        }

        async fn get_skill(
            &self,
            request: $crate::server::mcp::rmcp::model::GetSkillRequestParams,
            _context: $crate::server::mcp::rmcp::service::RequestContext<
                $crate::server::mcp::rmcp::RoleServer,
            >,
        ) -> ::std::result::Result<
            $crate::server::mcp::rmcp::model::GetSkillResult,
            $crate::server::mcp::rmcp::ErrorData,
        > {
            self.$field.get_skill(&request.uri)
        }

        async fn read_resource_directory(
            &self,
            request: $crate::server::mcp::rmcp::model::ReadResourceDirectoryRequestParams,
            _context: $crate::server::mcp::rmcp::service::RequestContext<
                $crate::server::mcp::rmcp::RoleServer,
            >,
        ) -> ::std::result::Result<
            $crate::server::mcp::rmcp::model::ReadResourceDirectoryResult,
            $crate::server::mcp::rmcp::ErrorData,
        > {
            self.$field.read_resource_directory(&request.uri)
        }

        async fn list_resources(
            &self,
            _request: ::std::option::Option<
                $crate::server::mcp::rmcp::model::PaginatedRequestParams,
            >,
            _context: $crate::server::mcp::rmcp::service::RequestContext<
                $crate::server::mcp::rmcp::RoleServer,
            >,
        ) -> ::std::result::Result<
            $crate::server::mcp::rmcp::model::ListResourcesResult,
            $crate::server::mcp::rmcp::ErrorData,
        > {
            self.$field.list_resources()
        }

        async fn read_resource(
            &self,
            request: $crate::server::mcp::rmcp::model::ReadResourceRequestParams,
            _context: $crate::server::mcp::rmcp::service::RequestContext<
                $crate::server::mcp::rmcp::RoleServer,
            >,
        ) -> ::std::result::Result<
            $crate::server::mcp::rmcp::model::ReadResourceResponse,
            $crate::server::mcp::rmcp::ErrorData,
        > {
            self.$field.read_resource(&request.uri)
        }
    };
}

/// Hyper server adaptor serving the MCP handler `S` over the MCP Streamable HTTP transport
pub struct McpServerAdaptor<S> {
    handler: S,
    service: StreamableHttpService<S, LocalSessionManager>,
}

impl<S> Adaptor for McpServerAdaptor<S>
where
    S: Adaptor,
{
    fn reload_config(&self, config: Option<&config::Config>) -> Result<(), config::ConfigError> {
        self.handler.reload_config(config)
    }

    fn terminate(&self) {
        self.handler.terminate();
    }
}

impl<M, S> HyperServerAdaptor<M> for McpServerAdaptor<S>
where
    M: 'static
        + std::marker::Send
        + std::marker::Sync
        + std::marker::Sized
        + std::clone::Clone
        + std::fmt::Debug
        + prosa::core::msg::Tvf
        + std::default::Default,
    S: 'static + McpServerHandler<M> + std::marker::Send + std::marker::Sync,
{
    fn new(
        proc: &HyperServerProc<M>,
        _addr: SocketAddr,
    ) -> Result<Self, Box<dyn ProcError + Send + Sync>> {
        let handler = S::new(proc)?;
        let session_handler = handler.clone();
        Ok(McpServerAdaptor {
            handler,
            service: StreamableHttpService::new(
                move || Ok(session_handler.clone()),
                Default::default(),
                Default::default(),
            ),
        })
    }

    async fn process_http_request(
        &self,
        req: hyper::Request<hyper::body::Incoming>,
    ) -> HyperResp<Self, M> {
        HyperResp::HttpResp(self.service.handle(req).await)
    }
}
