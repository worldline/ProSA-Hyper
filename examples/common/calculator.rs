use prosa::{
    core::{
        adaptor::{Adaptor, MaybeAsync},
        error::ProcError,
        msg::{InternalMsg, Msg as _, RequestMsg},
        proc::ProcConfig as _,
        service::ServiceError,
    },
    stub::{adaptor::StubAdaptor, proc::StubProc},
    tracing::debug,
};
use prosa_hyper::server::{
    mcp::{McpServerHandler, McpSkills},
    proc::HyperServerProc,
};
use rmcp::{
    ErrorData, ServerHandler,
    handler::server::{
        router::tool::ToolRouter,
        wrapper::{Json, Parameters},
    },
    model::{ServerCapabilities, ServerConfig},
    schemars, tool, tool_handler, tool_router,
};
use tokio::sync::{mpsc, oneshot};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SumRequest {
    #[schemars(description = "the left hand side number")]
    pub a: i32,
    pub b: i32,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SubRequest {
    #[schemars(description = "the left hand side number")]
    pub a: i32,
    #[schemars(description = "the right hand side number")]
    pub b: i32,
}

/// MCP calculator, computing through the `sum` and `sub` ProSA services
#[derive(Debug, Clone)]
pub struct Calculator<M>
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
    proc_queue: mpsc::Sender<InternalMsg<M>>,
    tool_router: ToolRouter<Self>,
    skills: McpSkills,
}

impl<M> Adaptor for Calculator<M>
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
    fn reload_config(&self, _config: Option<&config::Config>) -> Result<(), config::ConfigError> {
        self.skills.reload();
        Ok(())
    }

    fn terminate(&self) {}
}

#[tool_router]
impl<M> Calculator<M>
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
    /// Call a ProSA service with `a` and `b`, and return its result
    async fn call_service(&self, service_name: &str, a: i32, b: i32) -> Result<i64, ErrorData> {
        let mut request = M::default();
        request.put_signed(1, a as i64);
        request.put_signed(2, b as i64);

        let (resp_tx, resp_rx) = oneshot::channel();
        self.proc_queue
            .send(InternalMsg::Request(RequestMsg::new(
                service_name.to_string(),
                request,
                resp_tx,
            )))
            .await
            .map_err(|e| {
                ErrorData::internal_error(format!("Can't reach the processor: {e}"), None)
            })?;

        match resp_rx.await {
            Ok(InternalMsg::Response(mut msg)) => msg
                .take_data()
                .ok_or_else(|| ErrorData::internal_error("Empty service response", None))?
                .get_signed(3)
                .map_err(|e| ErrorData::internal_error(e.to_string(), None)),
            Ok(InternalMsg::Error(err)) => Err(ErrorData::internal_error(
                format!("Service {service_name} error: {}", err.get_err()),
                None,
            )),
            Ok(_) => Err(ErrorData::internal_error("Wrong message returned", None)),
            Err(e) => Err(ErrorData::internal_error(
                format!("No response from service {service_name}: {e}"),
                None,
            )),
        }
    }

    #[tool(description = "Calculate the sum of two numbers")]
    async fn sum(
        &self,
        Parameters(SumRequest { a, b }): Parameters<SumRequest>,
    ) -> Result<String, ErrorData> {
        Ok(self.call_service("sum", a, b).await?.to_string())
    }

    #[tool(description = "Calculate the difference of two numbers")]
    async fn sub(
        &self,
        Parameters(SubRequest { a, b }): Parameters<SubRequest>,
    ) -> Result<Json<i64>, ErrorData> {
        Ok(Json(self.call_service("sub", a, b).await?))
    }
}

#[tool_handler(router = self.tool_router)]
impl<M> ServerHandler for Calculator<M>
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
    fn get_info(&self) -> ServerConfig {
        let mut capabilities = ServerCapabilities::builder().enable_tools().build();
        self.skills.add_capabilities(&mut capabilities);
        ServerConfig::new(capabilities).with_instructions("A simple calculator")
    }

    prosa_hyper::mcp_skills!(skills);
}

impl<M> McpServerHandler<M> for Calculator<M>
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
    fn new(proc: &HyperServerProc<M>) -> Result<Self, Box<dyn ProcError + Send + Sync>> {
        Ok(Self {
            proc_queue: proc.get_proc_param().get_service_queue(),
            tool_router: Self::tool_router(),
            skills: McpSkills::new(&proc.settings)?,
        })
    }
}

/// Stub adaptor computing the `sum` and `sub` services
#[derive(Debug, Adaptor)]
pub struct CalculatorStub {}

impl<M> StubAdaptor<M> for CalculatorStub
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
    fn new(_proc: &StubProc<M>) -> Result<Self, Box<dyn ProcError + Send + Sync>> {
        Ok(Self {})
    }

    fn process_request(
        &self,
        service_name: &str,
        request: M,
    ) -> MaybeAsync<Result<M, ServiceError>> {
        debug!("Receive request[{service_name}]: {request:?}");
        let mut response = request.clone();
        if let (Ok(a), Ok(b)) = (request.get_signed(1), request.get_signed(2)) {
            match service_name {
                "sum" => response.put_signed(3, a + b),
                "sub" => response.put_signed(3, a - b),
                _ => {}
            }
        }

        Ok(response).into()
    }
}
