#![cfg_attr(test, allow(clippy::indexing_slicing, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::assert_is_empty, clippy::map_unwrap_or))]
//! sero engine-rs: Rust port of the Python `FastAPI` engine in `engine/`, module for module (see the
//! architecture diagram): config, error shape, auth, state, routes, ml (calibration + Vanguard ONNX),
//! algo (segment, stats, vocab, winnowing, humanizer guard) and the LLM client.

pub mod algo;
pub mod auth;
pub mod config;
pub mod error;
pub mod llm;
pub mod ml;
pub mod routes;
pub mod state;
