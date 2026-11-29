use crate::adapters::{AdapterEvent, ContextAdapter, FocusEvent};
use crate::model::{AdapterCapabilities, CapabilityState, ClipboardEvent};
use anyhow::Result;
use tokio::sync::mpsc;

pub struct MacosAdapter {
    running: bool,
}

impl MacosAdapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}

impl ContextAdapter for MacosAdapter {
    fn name(&self) -> &'static str {
        "macos"
    }
    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            clipboard: CapabilityState::Unsupported,
            focus: CapabilityState::Unsupported,
            scratchpad: CapabilityState::Active,
            backend: "macos".to_string(),
            notes: vec!["macOS adapter is a best-effort stub in this build".to_string()],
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
