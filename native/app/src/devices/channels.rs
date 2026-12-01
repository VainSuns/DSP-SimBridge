//! Channel defaults, rebinding, and explicit resource allocation for copies.
use crate::model::{Channel, IoDevice, PeripheralSettings, Project};

pub fn default_channel(peripheral: &PeripheralSettings) -> Channel {
    match peripheral {
        PeripheralSettings::W5300(_) => Channel::W5300Tcp {
            socket: 0,
            port: 5000,
        },
        PeripheralSettings::Sci(_) => Channel::Serial,
        PeripheralSettings::Ndk(_) => Channel::NdkUdp { port: 5000 },
    }
}

pub fn adapt_channel(previous: Channel, peripheral: Option<&PeripheralSettings>) -> Channel {
    let Some(peripheral) = peripheral else {
        return Channel::Unassigned;
    };
    match (peripheral, previous) {
        (PeripheralSettings::W5300(_), Channel::W5300Tcp { .. } | Channel::W5300Udp { .. })
        | (PeripheralSettings::Ndk(_), Channel::NdkUdp { .. })
        | (PeripheralSettings::Sci(_), Channel::Serial) => previous,
        _ => super::default_channel(peripheral),
    }
}

/// Allocate explicitly selected copy resources without changing the source device.
pub fn copy_channel(
    project: &Project,
    source: &IoDevice,
    resources: Option<(u16, u16)>,
) -> Result<Channel, String> {
    match source.channel {
        Channel::W5300Tcp { .. } | Channel::W5300Udp { .. } => {
            let (socket, port) = resources.ok_or("请输入新 Socket 和端口。")?;
            if socket >= super::W5300_SOCKET_COUNT || port == 0 {
                return Err("Socket 范围为 0～7，端口范围为 1～65535。".into());
            }
            if project.io_devices.iter().any(|device| {
                device.target_id == source.target_id
                    && device.peripheral_id == source.peripheral_id
                    && match device.channel {
                        Channel::W5300Tcp {
                            socket: used_socket,
                            port: used_port,
                        }
                        | Channel::W5300Udp {
                            socket: used_socket,
                            port: used_port,
                        } => {
                            used_socket == socket
                                || (std::mem::discriminant(&device.channel)
                                    == std::mem::discriminant(&source.channel)
                                    && used_port == port)
                        }
                        _ => false,
                    }
            }) {
                return Err("Socket 或端口已被占用。".into());
            }
            Ok(if matches!(source.channel, Channel::W5300Tcp { .. }) {
                Channel::W5300Tcp { socket, port }
            } else {
                Channel::W5300Udp { socket, port }
            })
        }
        Channel::NdkUdp { .. } => {
            let (_, port) = resources.ok_or("请输入新 UDP 端口。")?;
            if port == 0
                || project.io_devices.iter().any(|device| {
                    device.target_id == source.target_id
                        && matches!(device.channel, Channel::NdkUdp { port: used } if used == port)
                })
            {
                return Err("UDP 端口无效或已占用。".into());
            }
            Ok(Channel::NdkUdp { port })
        }
        Channel::Serial | Channel::Unassigned => Ok(Channel::Unassigned),
    }
}
