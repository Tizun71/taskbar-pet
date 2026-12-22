//! Luật về mức pin: tâm trạng của chó và thời điểm cảnh báo.

use crate::devices::Device;

pub const LOW: u8 = 20;
const CRITICAL: u8 = 5;
/// Pin phải lên tới mức này thì lần tụt sau mới được báo lại.
const REARM: u8 = 25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Normal,
    Low,
    Critical,
}

pub fn mood(devices: &[Device]) -> Mood {
    let lowest = devices
        .iter()
        .filter(|d| d.connected)
        .filter_map(|d| d.battery)
        .min();
    match lowest {
        Some(b) if b <= CRITICAL => Mood::Critical,
        Some(b) if b <= LOW => Mood::Low,
        _ => Mood::Normal,
    }
}

/// Có thiết bị nào đang kết nối mà lần đọc trước chưa kết nối không.
pub fn newly_connected(before: &[Device], now: &[Device]) -> bool {
    now.iter()
        .filter(|d| d.connected)
        .any(|d| !before.iter().any(|b| b.id == d.id && b.connected))
}

#[derive(Default)]
pub struct Alerts {
    notified: Vec<u128>,
}

impl Alerts {
    /// Trả về các thiết bị cần báo ngay bây giờ. Mỗi lần tụt pin chỉ báo một lần.
    /// Khi `quiet`, chỉ báo pin sắp cạn; phần còn lại chờ lần gọi không `quiet` sau đó.
    pub fn check<'a>(&mut self, devices: &'a [Device], quiet: bool) -> Vec<&'a Device> {
        let limit = if quiet { CRITICAL } else { LOW };
        let mut due = Vec::new();
        for device in devices.iter().filter(|d| d.connected) {
            let Some(battery) = device.battery else {
                continue;
            };
            if battery >= REARM {
                self.notified.retain(|&id| id != device.id);
            } else if battery <= limit && !self.notified.contains(&device.id) {
                self.notified.push(device.id);
                due.push(device);
            }
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::Kind;

    fn device(id: u128, connected: bool, battery: Option<u8>) -> Device {
        Device {
            id,
            kind: Kind::Other,
            name: String::new(),
            connected,
            battery,
        }
    }

    #[test]
    fn mood_uses_lowest_connected_battery() {
        assert_eq!(mood(&[]), Mood::Normal);
        assert_eq!(mood(&[device(1, true, None)]), Mood::Normal);
        assert_eq!(mood(&[device(1, false, Some(3))]), Mood::Normal);
        assert_eq!(mood(&[device(1, true, Some(21))]), Mood::Normal);
        assert_eq!(
            mood(&[device(1, true, Some(90)), device(2, true, Some(20))]),
            Mood::Low
        );
        assert_eq!(
            mood(&[device(1, true, Some(5)), device(2, true, Some(20))]),
            Mood::Critical
        );
    }

    #[test]
    fn alert_fires_once_until_recharged() {
        let mut alerts = Alerts::default();
        let mut fires = |b| alerts.check(&[device(1, true, Some(b))], false).len();
        assert_eq!(fires(21), 0);
        assert_eq!(fires(20), 1);
        assert_eq!(fires(15), 0);
        assert_eq!(fires(24), 0);
        assert_eq!(fires(19), 0);
        assert_eq!(fires(25), 0);
        assert_eq!(fires(20), 1);
    }

    #[test]
    fn alert_ignores_stale_battery_of_disconnected_device() {
        assert!(
            Alerts::default()
                .check(&[device(1, false, Some(5))], false)
                .is_empty()
        );
    }

    #[test]
    fn quiet_alerts_wait_unless_battery_is_critical() {
        let mut alerts = Alerts::default();
        let mut fires = |b, quiet| alerts.check(&[device(1, true, Some(b))], quiet).len();
        assert_eq!(fires(15, true), 0);
        assert_eq!(fires(15, false), 1);
        assert_eq!(fires(14, false), 0);
        assert_eq!(fires(30, true), 0);
        assert_eq!(fires(5, true), 1);
        assert_eq!(fires(5, false), 0);
    }

    #[test]
    fn detects_new_connection() {
        let off = [device(1, false, None)];
        let on = [device(1, true, None)];
        assert!(newly_connected(&off, &on));
        assert!(newly_connected(&[], &on));
        assert!(!newly_connected(&on, &on));
        assert!(!newly_connected(&on, &off));
    }
}
