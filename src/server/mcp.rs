//! MCP server served by the Hyper server processor
use prosa::{
    core::{adaptor::Adaptor, error::ProcError},
    io::SocketAddr,
};
use rmcp::{
    ServerHandler,
    transport::{
        StreamableHttpService, streamable_http_server::session::local::LocalSessionManager,
    },
};

use crate::server::{HyperResp, adaptor::HyperServerAdaptor, proc::HyperServerProc};

/// Trait to define an MCP server handler served by [`McpServerAdaptor`]
///
/// The handler is cloned for every MCP session.
/// To call an internal service, a tool sends a [`RequestMsg`](prosa::core::msg::RequestMsg) to the queue of its processor,
/// [`get_service_queue`](prosa::core::proc::ProcParam::get_service_queue).
/// The processor relays it to the named service and sends the response or the error back on the request's response queue.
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
