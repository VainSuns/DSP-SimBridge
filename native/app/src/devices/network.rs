use crate::model::{MacSource, Network, default_phy_address};

pub fn default_network() -> Network {
    Network {
        mac_source: MacSource::default(),
        phy_addr: default_phy_address(),
        mac: "00:08:DC:01:02:03".into(),
        ip: "192.168.1.100".into(),
        subnet: "255.255.255.0".into(),
        gateway: "192.168.1.1".into(),
    }
}

pub fn ipv4(text: &str) -> Option<[u8; 4]> {
    let values = text
        .split('.')
        .map(|part| {
            if part.is_empty() || part.len() > 3 || !part.bytes().all(|ch| ch.is_ascii_digit()) {
                return None;
            }
            part.parse::<u8>().ok()
        })
        .collect::<Option<Vec<_>>>()?;
    values.try_into().ok()
}

pub fn ipv4_u32(text: &str) -> Option<u32> {
    ipv4(text).map(u32::from_be_bytes)
}

pub fn canonical_ip(text: &str) -> Option<String> {
    ipv4(text).map(|octets| octets.map(|value| value.to_string()).join("."))
}

pub fn mac_octets(text: &str) -> Option<[u8; 6]> {
    text.trim()
        .split([':', '-'])
        .map(|part| {
            (part.len() == 2 && part.bytes().all(|ch| ch.is_ascii_hexdigit()))
                .then(|| u8::from_str_radix(part, 16).ok())
                .flatten()
        })
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()
}

pub fn validate(network: &Network, require_mac: bool) -> Vec<(&'static str, String)> {
    let mut errors = Vec::new();
    if require_mac {
        let mac = mac_octets(&network.mac);
        if !mac
            .as_ref()
            .is_some_and(|mac| mac.iter().any(|v| *v != 0) && mac[0] & 1 == 0)
        {
            errors.push((
                "mac",
                "MAC 地址须为六组十六进制数，且不能为零、广播或组播地址。".into(),
            ));
        }
    }
    if !ipv4(&network.ip).is_some_and(|value| value != [0; 4] && value != [255; 4]) {
        errors.push(("ip", "请输入有效的 IPv4 地址，不能为零或广播地址。".into()));
    }
    if ipv4(&network.gateway).is_none() {
        errors.push(("gateway", "请输入有效的 IPv4 网关。".into()));
    }
    if !ipv4(&network.subnet).is_some_and(|octets| {
        let value = u32::from_be_bytes(octets);
        value != 0 && (!value & (!value).wrapping_add(1)) == 0
    }) {
        errors.push(("subnet", "子网掩码须为非零、连续掩码。".into()));
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn network_text_preserves_mature_decimal_and_mac_input_formats() {
        assert_eq!(
            canonical_ip("192.168.001.100").as_deref(),
            Some("192.168.1.100")
        );
        assert_eq!(ipv4_u32("192.168.001.100"), Some(0xc0a80164));
        assert_eq!(
            mac_octets(" 00-08-dc-01-02-03 "),
            Some([0, 8, 220, 1, 2, 3])
        );
        let mut network = default_network();
        network.mac = "00-08-dc-01-02-03".into();
        assert!(validate(&network, true).is_empty());
        network.mac = "01-08-dc-01-02-03".into();
        assert!(
            validate(&network, true)
                .iter()
                .any(|(field, _)| *field == "mac")
        );
        network.mac = "00:08:DC:01:02:+3".into();
        assert!(
            validate(&network, true)
                .iter()
                .any(|(field, _)| *field == "mac")
        );
    }
}
