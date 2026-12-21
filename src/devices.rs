//! Đọc pin và trạng thái kết nối của thiết bị Bluetooth qua CfgMgr32.

use std::ptr::null_mut;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::Properties::*;
use windows_sys::Win32::Foundation::DEVPROPKEY;
use windows_sys::core::GUID;

const BATTERY: DEVPROPKEY = key(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5, 2);
const CONNECTED: DEVPROPKEY = key(0x83DA6326_97A6_4088_9453_A1923F573B29, 15);
const CONTAINER_ID: DEVPROPKEY = key(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C, 2);
const FRIENDLY_NAME: DEVPROPKEY = key(0xA45C254E_DF1C_4EFD_8020_67D146A850E0, 14);
const CATEGORY: DEVPROPKEY = key(0x78C34FC8_104A_4ACA_9EA4_524D52996E57, 90);

/// Container dùng chung của chính máy tính, không phải thiết bị Bluetooth.
const SYSTEM_CONTAINER: u128 = 0x00000000_0000_0000_FFFF_FFFFFFFFFFFF;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Mouse,
    Keyboard,
    Headphones,
    Speaker,
    Phone,
    Gamepad,
    Other,
}

impl Kind {
    /// Đổi từ phân loại của Windows, ví dụ `Input.Mouse` hay `Communication.Headset.Bluetooth`.
    fn from_category(category: &str) -> Self {
        let category = category.to_lowercase();
        // "headphone" và "speakerphone" cũng chứa "phone", nên Phone phải xét sau.
        [
            ("mouse", Kind::Mouse),
            ("keyboard", Kind::Keyboard),
            ("head", Kind::Headphones),
            ("speaker", Kind::Speaker),
            ("phone", Kind::Phone),
            ("gaming", Kind::Gamepad),
        ]
        .into_iter()
        .find(|(word, _)| category.contains(word))
        .map_or(Kind::Other, |(_, kind)| kind)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: u128,
    pub kind: Kind,
    pub name: String,
    pub connected: bool,
    pub battery: Option<u8>,
}

/// Một node PnP. Một thiết bị thật thường có nhiều node chung container.
#[derive(Debug)]
struct Node {
    container: u128,
    /// Node `DEV_` đại diện cho thiết bị; các node khác là service con.
    is_device: bool,
    kind: Kind,
    name: String,
    connected: bool,
    battery: Option<u8>,
}

const fn key(guid: u128, pid: u32) -> DEVPROPKEY {
    DEVPROPKEY {
        fmtid: GUID::from_u128(guid),
        pid,
    }
}

/// Trả về `None` khi Windows không cho liệt kê, để nơi gọi giữ kết quả cũ.
pub fn read() -> Option<Vec<Device>> {
    let mut nodes = Vec::new();
    for enumerator in ["BTHENUM", "BTHLE"] {
        for id in list_ids(enumerator)? {
            nodes.extend(read_node(&id));
        }
    }
    Some(merge(nodes))
}

fn merge(nodes: Vec<Node>) -> Vec<Device> {
    let mut devices: Vec<Device> = Vec::new();
    for node in nodes.iter().filter(|n| n.is_device) {
        match devices.iter_mut().find(|d| d.id == node.container) {
            Some(device) => {
                device.connected |= node.connected;
                // Node BLE của điện thoại thường là "Unknown", node classic mới rõ loại.
                if device.kind == Kind::Other {
                    device.kind = node.kind;
                }
            }
            None => devices.push(Device {
                id: node.container,
                kind: node.kind,
                name: node.name.clone(),
                connected: node.connected,
                battery: None,
            }),
        }
    }
    for device in &mut devices {
        // Thiết bị có cả node classic và BLE: ưu tiên số pin của node đang kết nối.
        device.battery = nodes
            .iter()
            .filter(|n| n.container == device.id && n.battery.is_some())
            .max_by_key(|n| n.connected)
            .and_then(|n| n.battery);
    }
    devices.sort_by(|a, b| a.name.cmp(&b.name));
    devices
}

fn list_ids(enumerator: &str) -> Option<Vec<Vec<u16>>> {
    let filter: Vec<u16> = enumerator.encode_utf16().chain([0]).collect();
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let mut len = 0u32;
    match unsafe { CM_Get_Device_ID_List_SizeW(&mut len, filter.as_ptr(), flags) } {
        CR_SUCCESS => {}
        // Máy chưa từng có loại thiết bị này.
        CR_NO_SUCH_VALUE | CR_NO_SUCH_DEVNODE => return Some(Vec::new()),
        _ => return None,
    }
    let mut buffer = vec![0u16; len as usize + 1];
    let status =
        unsafe { CM_Get_Device_ID_ListW(filter.as_ptr(), buffer.as_mut_ptr(), len, flags) };
    if status != CR_SUCCESS {
        return None;
    }
    Some(
        buffer
            .split(|&c| c == 0)
            .filter(|s| !s.is_empty())
            .map(|s| s.iter().copied().chain([0]).collect())
            .collect(),
    )
}

fn read_node(id: &[u16]) -> Option<Node> {
    let mut devinst = 0u32;
    let status =
        unsafe { CM_Locate_DevNodeW(&mut devinst, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
    if status != CR_SUCCESS {
        return None;
    }
    let guid = property(devinst, &CONTAINER_ID, DEVPROP_TYPE_GUID)?;
    let container = guid_to_u128(&guid)?;
    if container == 0 || container == SYSTEM_CONTAINER {
        return None;
    }
    let name = property(devinst, &FRIENDLY_NAME, DEVPROP_TYPE_STRING)
        .map(|b| utf16_text(&b).trim().to_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Thiết bị không tên".into());
    Some(Node {
        container,
        is_device: String::from_utf16_lossy(id)
            .to_uppercase()
            .contains("\\DEV_"),
        kind: property(devinst, &CATEGORY, DEVPROP_TYPE_STRING_LIST)
            .map_or(Kind::Other, |b| Kind::from_category(&utf16_text(&b))),
        name,
        connected: property(devinst, &CONNECTED, DEVPROP_TYPE_BOOLEAN)
            .is_some_and(|b| b.first().is_some_and(|&v| v != 0)),
        battery: property(devinst, &BATTERY, DEVPROP_TYPE_BYTE)
            .and_then(|b| b.first().copied())
            .filter(|&v| v <= 100),
    })
}

fn property(devinst: u32, key: &DEVPROPKEY, expected: DEVPROPTYPE) -> Option<Vec<u8>> {
    let mut kind = 0;
    let mut size = 0u32;
    let status =
        unsafe { CM_Get_DevNode_PropertyW(devinst, key, &mut kind, null_mut(), &mut size, 0) };
    if status != CR_BUFFER_SMALL || kind != expected {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    let status = unsafe {
        CM_Get_DevNode_PropertyW(devinst, key, &mut kind, buffer.as_mut_ptr(), &mut size, 0)
    };
    (status == CR_SUCCESS && kind == expected).then_some(buffer)
}

fn guid_to_u128(bytes: &[u8]) -> Option<u128> {
    let b: &[u8; 16] = bytes.try_into().ok()?;
    // GUID trong bộ nhớ: ba trường đầu little-endian, phần còn lại giữ nguyên thứ tự.
    Some(u128::from_be_bytes([
        b[3], b[2], b[1], b[0], b[5], b[4], b[7], b[6], b[8], b[9], b[10], b[11], b[12], b[13],
        b[14], b[15],
    ]))
}

fn utf16_text(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&c| c != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

/// Danh sách giả cho bản debug: `DEVICE_PET_FAKE="WH-CH720N:15:headset,M720:?:mouse"`.
#[cfg(debug_assertions)]
pub fn fake() -> Option<Vec<Device>> {
    let spec = std::env::var("DEVICE_PET_FAKE").ok()?;
    Some(
        spec.split(',')
            .enumerate()
            .map(|(i, item)| {
                let mut fields = item.split(':');
                Device {
                    id: i as u128 + 1,
                    name: fields.next().unwrap_or_default().into(),
                    connected: true,
                    battery: fields.next().and_then(|b| b.parse().ok()),
                    kind: Kind::from_category(fields.next().unwrap_or_default()),
                }
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(container: u128, is_device: bool, connected: bool, battery: Option<u8>) -> Node {
        Node {
            container,
            is_device,
            kind: Kind::Other,
            name: format!("d{container}"),
            connected,
            battery,
        }
    }

    #[test]
    fn battery_comes_from_service_node_of_same_container() {
        let got = merge(vec![
            node(1, true, true, None),
            node(1, false, false, Some(80)),
            node(2, true, true, None),
        ]);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].battery, Some(80));
        assert_eq!(got[1].battery, None);
    }

    #[test]
    fn dual_mode_device_is_one_entry_and_connected_if_any_node_is() {
        let got = merge(vec![
            node(1, true, true, Some(70)),
            node(1, true, false, Some(30)),
        ]);
        assert_eq!(got.len(), 1);
        assert!(got[0].connected);
        assert_eq!(got[0].battery, Some(70));
    }

    #[test]
    fn dual_mode_device_takes_the_known_kind() {
        let phone = Node {
            kind: Kind::Phone,
            ..node(1, true, false, None)
        };
        let got = merge(vec![node(1, true, false, None), phone]);
        assert_eq!(got[0].kind, Kind::Phone);
    }

    #[test]
    fn maps_windows_categories() {
        for (category, kind) in [
            ("Input.Mouse", Kind::Mouse),
            ("Input.Keyboard", Kind::Keyboard),
            ("Communication.Headset.Bluetooth", Kind::Headphones),
            ("Audio.Headphone", Kind::Headphones),
            ("Audio.Speakerphone", Kind::Speaker),
            ("Communication.Phone", Kind::Phone),
            ("Input.Gaming", Kind::Gamepad),
            ("Unknown", Kind::Other),
        ] {
            assert_eq!(Kind::from_category(category), kind, "{category}");
        }
    }

    #[test]
    fn service_node_without_device_is_ignored() {
        assert!(merge(vec![node(1, false, true, Some(50))]).is_empty());
    }

    #[test]
    fn guid_bytes_match_text_form() {
        let bytes = [
            0x67, 0x45, 0x23, 0x01, 0xAB, 0x89, 0xEF, 0xCD, 1, 2, 3, 4, 5, 6, 7, 8,
        ];
        assert_eq!(
            guid_to_u128(&bytes),
            Some(0x01234567_89AB_CDEF_0102_030405060708)
        );
    }

    /// Đọc máy thật: `cargo test -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn print_real_devices() {
        for device in read().expect("CfgMgr32 lỗi") {
            println!("{device:?}");
        }
    }
}
