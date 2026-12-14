//! Supported physical peripherals and channel compatibility for the first release.
use crate::model::{PeripheralSettings, TargetKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeripheralKind {
    W5300,
    SciA,
    SciB,
    SciC,
    SciD,
    Ndk,
}

pub fn available_peripherals(target: TargetKind) -> &'static [PeripheralKind] {
    use PeripheralKind::*;
    match target {
        TargetKind::F28377D => &[W5300, SciA, SciB, SciC, SciD],
        TargetKind::C6655 => &[Ndk],
    }
}

impl PeripheralKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::W5300 => "W5300",
            Self::SciA => "SCI-A",
            Self::SciB => "SCI-B",
            Self::SciC => "SCI-C",
            Self::SciD => "SCI-D",
            Self::Ndk => "网络接口",
        }
    }

    pub fn supports(self, target: TargetKind) -> bool {
        available_peripherals(target).contains(&self)
    }

    pub fn default_settings(self) -> PeripheralSettings {
        match self {
            Self::W5300 => PeripheralSettings::W5300(super::default_network()),
            Self::Ndk => PeripheralSettings::Ndk(crate::model::Network {
                mac: String::new(),
                ..super::default_network()
            }),
            _ => PeripheralSettings::Sci(super::default_serial(self.label())),
        }
    }

    pub fn matches(self, settings: &PeripheralSettings) -> bool {
        match settings {
            PeripheralSettings::W5300(_) => self == Self::W5300,
            PeripheralSettings::Ndk(_) => self == Self::Ndk,
            PeripheralSettings::Sci(serial) => {
                matches!(self, Self::SciA | Self::SciB | Self::SciC | Self::SciD)
                    && serial.module == self.label()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::adapt_channel;
    use crate::model::Channel;
    #[test]
    fn rebinding_preserves_compatible_resources_and_resets_only_backend_changes() {
        let tcp = Channel::W5300Tcp {
            socket: 7,
            port: 5678,
        };
        let udp = Channel::W5300Udp {
            socket: 3,
            port: 5679,
        };
        let w5300 = PeripheralKind::W5300.default_settings();
        assert_eq!(adapt_channel(tcp, Some(&w5300)), tcp);
        assert_eq!(adapt_channel(udp, Some(&w5300)), udp);
        assert_eq!(adapt_channel(tcp, None), Channel::Unassigned);
        assert_eq!(
            adapt_channel(tcp, Some(&PeripheralKind::Ndk.default_settings())),
            Channel::NdkUdp { port: 5000 }
        );
        assert_eq!(
            adapt_channel(udp, Some(&PeripheralKind::SciA.default_settings())),
            Channel::Serial
        );
        assert!(!PeripheralKind::W5300.supports(TargetKind::C6655));
        assert!(!PeripheralKind::SciA.matches(&PeripheralKind::SciB.default_settings()));
    }
}
