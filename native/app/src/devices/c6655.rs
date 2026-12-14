//! Address and clock limits for the generated C66 RTSC configuration.
use super::{C6655Config, Issue, Selection, error};

const MIB: u64 = 1 << 20;
pub(crate) const MAR_WINDOW: u64 = 16 * MIB;

pub(super) fn validate(config: C6655Config, selection: Selection, issues: &mut Vec<Issue>) {
    if config.cpu_mhz == 0 || config.cpu_mhz.checked_mul(1_000_000).is_none() {
        error(
            issues,
            selection,
            "cpu_mhz",
            "CPU 主频须为正数，换算为 Hz 后不能超过 32 位。",
        );
    }
    let base = u64::from(config.ddr3_base);
    let size = u64::from(config.ddr3_size_mib) * MIB;
    if base < 0x8000_0000 || base % MAR_WINDOW != 0 {
        error(
            issues,
            selection,
            "ddr3_base",
            "DDR3 起始地址须从 0x80000000 起，按 16 MiB 对齐。",
        );
    }
    if size <= MAR_WINDOW {
        error(
            issues,
            selection,
            "ddr3_size_mib",
            "DDR3 容量须大于网络缓冲区占用的 16 MiB。",
        );
    } else if base + size > 0x1_0000_0000 {
        error(
            issues,
            selection,
            "ddr3_size_mib",
            "DDR3 末地址超出 0xFFFFFFFF。",
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::{devices::resolve_content, model::*};

    #[test]
    fn c6655_rejects_invalid_ddr_window_and_conflicting_manual_mac() {
        let mut p = crate::demo::project();
        let target = &mut p.targets[1];
        let cfg = target.c6655.as_mut().unwrap();
        cfg.ddr3_base = 0xff00_0001;
        cfg.ddr3_size_mib = 32;
        let PeripheralSettings::Ndk(n) = &mut target.peripherals[0].settings else {
            panic!()
        };
        n.phy_addr = 32;
        n.mac_source = MacSource::Project;
        n.mac = "00-08-dc-01-02-03".into(); // Same as the W5300, written differently.
        let invalid = resolve_content(&p);
        assert!(invalid.resolved.is_none());
        for field in ["ddr3_base", "ddr3_size_mib", "phy_addr", "mac"] {
            assert!(invalid.issues.iter().any(|i| i.field == field), "{field}");
        }

        let target = &mut p.targets[1];
        let cfg = target.c6655.as_mut().unwrap();
        cfg.ddr3_base = 0xfe00_0000; // Last byte at 0xffffffff is still in range.
        let PeripheralSettings::Ndk(n) = &mut target.peripherals[0].settings else {
            panic!()
        };
        n.phy_addr = 31;
        n.mac_source = MacSource::Board;
        assert!(resolve_content(&p).resolved.is_some());
    }
}
