#![doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/COPYRIGHT"))]
//!
//! [![github]](https://github.com/worldline/ProSA-Hyper)&ensp;[![crates-io]](https://crates.io/crates/prosa-hyper)&ensp;[![docs-rs]](crate)
//!
//! [github]: https://img.shields.io/badge/github-46beaa?style=for-the-badge&labelColor=555555&logo=github
//! [crates-io]: https://img.shields.io/badge/crates.io-ffeb78?style=for-the-badge&labelColor=555555&logo=rust
//! [docs-rs]: https://img.shields.io/badge/docs.rs-41b4d2?style=for-the-badge&labelColor=555555&logo=docs.rs
//!
//! ProSA Hyper processor to handle HTTP client and server

#![warn(missing_docs)]

use std::io;

use hyper::Version;
use prosa::core::{
    error::{BusError, ProcError},
    msg::InternalMsg,
};
use thiserror::Error;

const H2: &[u8] = b"h2";

/// Product version header value used for `Server` or `User-Agent` header in HTTP requests and responses
#[cfg(target_family = "unix")]
pub const PRODUCT_VERSION_HEADER: &str = concat!(
    env!("CARGO_PKG_NAME"),
    "/",
    env!("CARGO_PKG_VERSION"),
    " (Unix)"
);
#[cfg(target_family = "windows")]
pub const PRODUCT_VERSION_HEADER: &str = concat!(
    env!("CARGO_PKG_NAME"),
    "/",
    env!("CARGO_PKG_VERSION"),
    " (Windows)"
);
#[cfg(all(not(target_family = "unix"), not(target_family = "windows")))]
pub const PRODUCT_VERSION_HEADER: &str =
    concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

/// Global Hyper processor error
#[derive(Debug, Error)]
pub enum HyperProcError {
    /// IO Error
    #[error("Hyper IO error: {0}")]
    Io(#[from] io::Error),
    /// Hyper Error
    #[error("Hyper error[{1}]: `{0}`")]
    Hyper(hyper::Error, String),
    /// Internal bus error
    #[error("Internal bus error: {0}")]
    InternalBus(#[from] BusError),
    /// MCP skills that can't be loaded
    #[cfg(feature = "mcp")]
    #[error("MCP skills error: {0}")]
    Skills(#[from] rmcp::handler::server::skill_catalog::SkillCatalogError),
    /// Other Error
    #[error("Other error: {0}")]
    Other(String),
}

impl ProcError for HyperProcError {
    fn recoverable(&self) -> bool {
        match self {
            HyperProcError::Io(error) => error.recoverable(),
            HyperProcError::Hyper(..) => true,
            HyperProcError::InternalBus(b) => b.recoverable(),
            #[cfg(feature = "mcp")]
            HyperProcError::Skills(_) => false,
            HyperProcError::Other(_) => true,
        }
    }
}

impl<M> From<tokio::sync::mpsc::error::SendError<InternalMsg<M>>> for HyperProcError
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
    fn from(err: tokio::sync::mpsc::error::SendError<InternalMsg<M>>) -> Self {
        HyperProcError::InternalBus(BusError::InternalQueue(format!(
            "Failed to send message: {}",
            err
        )))
    }
}

/// Error related to an HTTP message or Hyper error
#[derive(Debug, Error)]
pub enum HttpError {
    /// Hyper Error
    #[error("Hyper error: `{0}`")]
    Hyper(#[from] hyper::Error),
    /// HTTP Error
    #[error("HTTP error: `{0}`")]
    Http(#[from] http::Error),
}

/// Method to get a string version of the Hyper Version object
fn hyper_version_str(version: Version) -> &'static str {
    match version {
        hyper::Version::HTTP_11 => "HTTP/1.1",
        hyper::Version::HTTP_2 => "HTTP/2",
        hyper::Version::HTTP_3 => "HTTP/3",
        _ => "Unknown",
    }
}

#[cfg(not(any(feature = "server", feature = "client")))]
compile_error!("prosa-hyper: enable at least one of the `server` or `client` features");

#[cfg(feature = "server")]
pub mod server;

#[cfg(feature = "client")]
pub mod client;

#[cfg(any(feature = "server", feature = "client"))]
#[cfg(test)]
pub mod tests;
