use crate::adapters::{AdapterEvent, ContextAdapter};
use crate::model::{AdapterCapabilities, CapabilityState};
use anyhow::Result;
use tokio::sync::mpsc;

#[derive(Default)]
pub struct WlrootsAdapter {
    running: bool,
}
impl WlrootsAdapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}
impl ContextAdapter for WlrootsAdapter {
    fn name(&self) -> &'static str {
        "wlroots"
    }
    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            clipboard: CapabilityState::Unknown,
            focus: CapabilityState::Unknown,
            scratchpad: CapabilityState::Active,
            backend: "wlroots".to_string(),
            notes: vec!["wlroots adapter is best-effort in this build".to_string()],
        }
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
