//! 🧹 Thrift: find what breaks your prompt cache, offline, and put a price on it.
//!
//! Layers: `domain` (pure logic), `application` (use cases and ports), `adapters`
//! (file readers, price tables, renderers), `cli` (transport).

pub mod adapters;
pub mod application;
pub mod cli;
pub mod domain;
