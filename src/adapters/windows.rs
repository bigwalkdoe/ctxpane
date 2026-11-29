use crate::adapters::{AdapterEvent, ContextAdapter, FocusEvent};
use crate::model::{AdapterCapabilities, CapabilityState, ClipboardEvent};
use anyhow::Result;
use tokio::sync::mpsc;

pub struct WindowsAdapter {
    running: bool,
}

impl WindowsAdapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}

impl ContextAdapter for WindowsAdapter {
    fn name(&self) -> &'static str {
        "windows"
    }
    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            clipboard: CapabilityState::Unsupported,
            focus: CapabilityState::Unsupported,
            scratchpad: CapabilityState::Active,
            backend: "windows".to_string(),
            notes: vec!["Windows adapter is a best-effort stub in this build".to_string()],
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
