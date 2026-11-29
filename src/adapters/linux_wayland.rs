use crate::adapters::{AdapterEvent, ContextAdapter};
use crate::model::AdapterCapabilities;
use anyhow::Result;
use tokio::sync::mpsc;

#[derive(Debug, Default)]
pub struct WaylandAdapter {
    running: bool,
}

impl WaylandAdapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}

pub fn probe_capabilities() -> Result<AdapterCapabilities> {
    Ok(crate::adapters::default_linux_capabilities(
        "wayland-generic",
    ))
}

impl ContextAdapter for WaylandAdapter {
    fn name(&self) -> &'static str {
        "wayland-generic"
    }

    fn capabilities(&self) -> AdapterCapabilities {
        probe_capabilities().unwrap_or_default()
    }

    fn start(&mut self, _tx: mpsc::UnboundedSender<AdapterEvent>) -> Result<()> {
        self.running = true;
        Ok(())
    }

    fn stop(&mut self) -> Result<()> {
        self.running = false;
        Ok(())
    }
}
