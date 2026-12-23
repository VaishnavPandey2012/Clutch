use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Corner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Hide Mode preferences are persistent. Visibility is deliberately transient.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hud {
    pub cpu: bool,
    pub ram: bool,
    pub used: bool,
    pub clock: bool,
    pub corner: Corner,
    pub stacked: bool,
    pub size: u8,
    pub opacity: f32,
}

impl Default for Hud {
    fn default() -> Self {
        Self {
            cpu: true,
            ram: true,
            used: false,
            clock: false,
            corner: Corner::TopLeft,
            stacked: false,
            size: 15,
            opacity: 0.72,
        }
    }
}
impl Hud {
    pub fn has_metrics(&self) -> bool {
        self.cpu || self.ram || self.used || self.clock
    }
}
