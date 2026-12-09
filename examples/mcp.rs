//! MCP server example

pub mod common;

use clap::{ArgAction, Command, arg};
use common::calculator::{Calculator, CalculatorStub};
use config::Config;
use prosa::{
    core::{
        main::{MainProc, MainRunnable as _},
        proc::{Proc, ProcConfig as _},
        settings::settings,
    },
    stub::proc::{StubProc, StubSettings},
    tracing::debug,
};
use prosa_hyper::server::{
    mcp::McpServerAdaptor,
    proc::{HyperServerProc, HyperServerSettings},
};
use prosa_utils::{config::tracing::TelemetryFilter, msg::simple_string_tvf::SimpleStringTvf};
use serde::{Deserialize, Serialize};

#[settings]
#[derive(Debug, Default, Deserialize, Serialize, Clone)]
pub(crate) struct MainMcpSettings {
    pub(crate) mcp_server: HyperServerSettings,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let matches = Command::new("mcp")
        .version(env!("CARGO_PKG_VERSION"))
        .author(env!("CARGO_PKG_AUTHORS"))
        .about(env!("CARGO_PKG_DESCRIPTION"))
        .arg(arg!(-v - -verbose).action(ArgAction::SetTrue))
        .arg(
            arg!(-c --config <CONFIG_PATH> "Path of the MCP ProSA server configuration file")
                .default_value("examples/config.yml"),
        )
        .get_matches();

    // load the configuration
    let mut config_builder = Config::builder();
    if let Some(config_file) = matches
        .get_one::<String>("config")
        .map(|c| config::File::with_name(c.as_str()))
    {
        config_builder = config_builder.add_source(config_file);
    }
    let config = config_builder
        .add_source(
            config::Environment::with_prefix("PROSA")
                .try_parsing(true)
                .separator("_")
                .list_separator(" "),
        )
        .build()?;

    let prosa_mcp_settings = config.try_deserialize::<MainMcpSettings>()?;

    println!("ProSA MCP settings: {prosa_mcp_settings:?}");

    let filter = TelemetryFilter::default();
    prosa_mcp_settings.observability.tracing_init(&filter)?;

    // Create bus and main processor
    let (bus, main) = MainProc::<SimpleStringTvf>::create(&prosa_mcp_settings, Some(2));

    // Launch the main task
    debug!("Launch the main task");
    let main_task = main.run();

    debug!("Start the Stub processor");
    let stub_settings = StubSettings::new(vec![String::from("sum"), String::from("sub")]);
    let stub_proc = StubProc::<SimpleStringTvf>::create(
        1,
        String::from("calculator_stub"),
        bus.clone(),
        stub_settings,
    );
    Proc::<CalculatorStub>::run(stub_proc)?;

    debug!("Start the MCP processor");
    let mcp_proc = HyperServerProc::<SimpleStringTvf>::create(
        2,
        String::from("mcp"),
        bus.clone(),
        prosa_mcp_settings.mcp_server,
    );
    Proc::<McpServerAdaptor<Calculator<SimpleStringTvf>>>::run(mcp_proc)?;

    // Wait on main task
    main_task.await;
    Ok(())
}
