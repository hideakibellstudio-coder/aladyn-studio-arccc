//! Native Windows pointer-device inventory for the Aladyn tablet diagnostics.
//!
//! This module reports only devices and HID capabilities that Windows actually
//! enumerates. It does not claim that a device is currently in contact with the
//! surface, and it does not synthesize per-sample input. Stroke samples are
//! delivered by the WebView2 Pointer Events path in the canvas viewport.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NativeNumericRange {
    pub min: i32,
    pub max: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NativeTabletInfo {
    /// Product string returned by Windows for this attached pointer device.
    pub device_name: String,
    /// Either "integrated_pen" or "external_pen", as classified by Windows.
    pub device_type: String,
    /// Maximum simultaneous contacts reported by Windows for this device.
    pub max_active_contacts: u16,
    /// Logical range from the device's HID Tip Pressure usage, when advertised.
    pub pressure_range: Option<NativeNumericRange>,
    pub has_tilt_x: bool,
    pub has_tilt_y: bool,
    pub has_twist: bool,
    /// False means Windows enumerated the pen, but its extended HID properties
    /// could not be queried. Missing properties are never interpreted as support.
    pub capabilities_available: bool,
    /// True means present in the GetPointerDevices snapshot, not currently drawing.
    pub is_attached: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ParsedPenCapabilities {
    pressure_range: Option<(i32, i32)>,
    has_tilt_x: bool,
    has_tilt_y: bool,
    has_twist: bool,
}

impl ParsedPenCapabilities {
    fn from_hid_properties(properties: impl IntoIterator<Item = (u16, u16, i32, i32)>) -> Self {
        const HID_USAGE_PAGE_DIGITIZERS: u16 = 0x0D;
        const HID_USAGE_TIP_PRESSURE: u16 = 0x30;
        const HID_USAGE_X_TILT: u16 = 0x3D;
        const HID_USAGE_Y_TILT: u16 = 0x3E;
        const HID_USAGE_TWIST: u16 = 0x41;

        let mut parsed = Self::default();

        for (usage_page, usage, logical_min, logical_max) in properties {
            if usage_page != HID_USAGE_PAGE_DIGITIZERS {
                continue;
            }

            match usage {
                HID_USAGE_TIP_PRESSURE if logical_max > logical_min => {
                    parsed.pressure_range = Some((logical_min, logical_max));
                }
                HID_USAGE_X_TILT => parsed.has_tilt_x = true,
                HID_USAGE_Y_TILT => parsed.has_tilt_y = true,
                HID_USAGE_TWIST => parsed.has_twist = true,
                _ => {}
            }
        }

        parsed
    }
}

pub struct TabletHardwareManager;

impl TabletHardwareManager {
    pub fn query_system_tablets() -> Result<Vec<NativeTabletInfo>, String> {
        #[cfg(target_os = "windows")]
        {
            query_windows_pen_devices()
        }

        #[cfg(not(target_os = "windows"))]
        {
            // The product target is Windows. Never fabricate a generic device
            // on other platforms; an empty inventory is the truthful result.
            Ok(Vec::new())
        }
    }
}

#[cfg(target_os = "windows")]
fn query_windows_pen_devices() -> Result<Vec<NativeTabletInfo>, String> {
    use windows::Win32::UI::Controls::{
        POINTER_DEVICE_INFO, POINTER_DEVICE_PROPERTY, POINTER_DEVICE_TYPE_EXTERNAL_PEN,
        POINTER_DEVICE_TYPE_INTEGRATED_PEN,
    };
    use windows::Win32::UI::Input::Pointer::{GetPointerDeviceProperties, GetPointerDevices};

    let mut device_count = 0u32;
    unsafe {
        GetPointerDevices(&mut device_count, None)
            .map_err(|error| format!("GetPointerDevices(count) failed: {error}"))?;
    }

    if device_count == 0 {
        return Ok(Vec::new());
    }

    // Windows documents a small system-wide pointer-device inventory. Refuse
    // impossible counts instead of allocating based on corrupted API output.
    if device_count > 4096 {
        return Err(format!(
            "GetPointerDevices returned an implausible device count: {device_count}"
        ));
    }

    let mut native_devices = vec![POINTER_DEVICE_INFO::default(); device_count as usize];
    let mut returned_count = device_count;
    unsafe {
        GetPointerDevices(&mut returned_count, Some(native_devices.as_mut_ptr()))
            .map_err(|error| format!("GetPointerDevices(data) failed: {error}"))?;
    }
    native_devices.truncate(returned_count.min(device_count) as usize);

    let mut pens = Vec::new();

    for device in native_devices {
        let device_type = if device.pointerDeviceType == POINTER_DEVICE_TYPE_INTEGRATED_PEN {
            "integrated_pen"
        } else if device.pointerDeviceType == POINTER_DEVICE_TYPE_EXTERNAL_PEN {
            "external_pen"
        } else {
            continue;
        };

        let product_end = device
            .productString
            .iter()
            .position(|character| *character == 0)
            .unwrap_or(device.productString.len());
        let product_name = String::from_utf16_lossy(&device.productString[..product_end]);
        let device_name = if product_name.trim().is_empty() {
            "Windows pen device".to_string()
        } else {
            product_name.trim().to_string()
        };

        let mut property_count = 0u32;
        let property_count_query_ok =
            unsafe { GetPointerDeviceProperties(device.device, &mut property_count, None).is_ok() };

        // Treat a successful zero-property response as a known empty capability
        // set. Any failed or implausibly large query remains explicitly unknown.
        let (capabilities_available, capabilities) = if !property_count_query_ok
            || property_count > 4096
        {
            (false, ParsedPenCapabilities::default())
        } else if property_count == 0 {
            (true, ParsedPenCapabilities::default())
        } else {
            let mut properties = vec![POINTER_DEVICE_PROPERTY::default(); property_count as usize];
            let mut returned_property_count = property_count;
            let query_ok = unsafe {
                GetPointerDeviceProperties(
                    device.device,
                    &mut returned_property_count,
                    Some(properties.as_mut_ptr()),
                )
                .is_ok()
            };

            if query_ok {
                properties.truncate(returned_property_count.min(property_count) as usize);
                (
                    true,
                    ParsedPenCapabilities::from_hid_properties(properties.iter().map(|property| {
                        (
                            property.usagePageId,
                            property.usageId,
                            property.logicalMin,
                            property.logicalMax,
                        )
                    })),
                )
            } else {
                (false, ParsedPenCapabilities::default())
            }
        };

        pens.push(NativeTabletInfo {
            device_name,
            device_type: device_type.to_string(),
            max_active_contacts: device.maxActiveContacts,
            pressure_range: capabilities
                .pressure_range
                .map(|(min, max)| NativeNumericRange { min, max }),
            has_tilt_x: capabilities.has_tilt_x,
            has_tilt_y: capabilities.has_tilt_y,
            has_twist: capabilities.has_twist,
            capabilities_available,
            is_attached: true,
        });
    }

    Ok(pens)
}

#[cfg(test)]
mod tests {
    use super::ParsedPenCapabilities;

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_inventory_queries_attached_pen_devices_without_synthetic_entries() {
        let devices = super::TabletHardwareManager::query_system_tablets()
            .expect("Windows pointer-device inventory query should succeed");

        eprintln!(
            "Windows attached pen inventory ({} device(s)): {devices:#?}",
            devices.len()
        );

        for device in devices {
            assert!(!device.device_name.trim().is_empty());
            assert!(device.is_attached);
            if let Some(range) = device.pressure_range {
                assert!(range.max > range.min);
            }
        }
    }

    #[test]
    fn reads_only_digitizer_usages_for_pen_capabilities() {
        let parsed = ParsedPenCapabilities::from_hid_properties([
            (0x0D, 0x30, 0, 4096),  // Tip Pressure
            (0x0D, 0x3D, -90, 90),  // X Tilt
            (0x0D, 0x3E, -90, 90),  // Y Tilt
            (0x0D, 0x41, 0, 359),   // Twist
            (0x01, 0x30, 0, 65535), // Desktop X: not pressure
        ]);

        assert_eq!(parsed.pressure_range, Some((0, 4096)));
        assert!(parsed.has_tilt_x);
        assert!(parsed.has_tilt_y);
        assert!(parsed.has_twist);
    }

    #[test]
    fn missing_or_invalid_pressure_is_not_reported_as_a_capability() {
        let parsed = ParsedPenCapabilities::from_hid_properties([
            (0x0D, 0x30, 100, 100),
            (0x0D, 0x3D, -90, 90),
        ]);

        assert_eq!(parsed.pressure_range, None);
        assert!(parsed.has_tilt_x);
        assert!(!parsed.has_tilt_y);
        assert!(!parsed.has_twist);
    }

    #[test]
    fn unknown_devices_do_not_gain_invented_capabilities() {
        let parsed = ParsedPenCapabilities::from_hid_properties([]);

        assert_eq!(parsed.pressure_range, None);
        assert!(!parsed.has_tilt_x);
        assert!(!parsed.has_tilt_y);
        assert!(!parsed.has_twist);
    }
}
