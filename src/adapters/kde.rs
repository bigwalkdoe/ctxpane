use crate::adapters::{AdapterEvent, ContextAdapter};
use crate::model::{AdapterCapabilities, CapabilityState};
use anyhow::Result;
use tokio::sync::mpsc;

#[derive(Default)]
pub struct KdeAdapter {
    running: bool,
}
impl KdeAdapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}
impl ContextAdapter for KdeAdapter {
    fn name(&self) -> &'static str {
        "kde"
    }
    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            clipboard: CapabilityState::Unknown,
            focus: CapabilityState::Unknown,
            scratchpad: CapabilityState::Active,
            backend: "kde".to_string(),
            notes: vec!["kde adapter is best-effort in this build".to_string()],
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
