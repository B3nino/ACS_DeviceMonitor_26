//! Monitor enumeration (DXGI outputs + DisplayConfig names) and display mode switching.

use super::wide;
use crate::input::Rect;
use crate::vdd;
use std::fmt;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Graphics::Dxgi::Common::DXGI_MODE_ROTATION;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;

pub struct Monitor {
    pub adapter: IDXGIAdapter1,
    pub output: IDXGIOutput1,
    pub adapter_name: String,
    /// GDI name, `\\.\DISPLAYn`.
    pub gdi_name: String,
    /// Desktop coordinates in physical pixels.
    pub rect: Rect,
    pub rotation: DXGI_MODE_ROTATION,
    pub primary: bool,
    pub friendly_name: String,
    pub device_path: String,
    /// The Virtual Display Driver's monitor.
    pub virtual_display: bool,
    pub hmonitor: HMONITOR,
}

// DXGI objects are free-threaded.
unsafe impl Send for Monitor {}

impl fmt::Display for Monitor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} \"{}\" {}x{} at ({},{}) on {}{}{}",
            self.gdi_name,
            self.friendly_name,
            self.rect.w,
            self.rect.h,
            self.rect.x,
            self.rect.y,
            self.adapter_name,
            if self.primary { " [primary]" } else { "" },
            if self.virtual_display {
                " [Virtual Display Driver]"
            } else {
                ""
            }
        )
    }
}

struct TargetName {
    friendly: String,
    path: String,
    edid: Option<(u16, u16)>,
}

/// GDI device name → monitor names, for active display paths.
fn target_names() -> Vec<(String, TargetName)> {
    let mut out = Vec::new();
    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != ERROR_SUCCESS {
            return out;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut np,
            paths.as_mut_ptr(),
            &mut nm,
            modes.as_mut_ptr(),
            None,
        ) != ERROR_SUCCESS
        {
            return out;
        }
        for p in &paths[..np as usize] {
            let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            src.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            src.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            src.header.adapterId = p.sourceInfo.adapterId;
            src.header.id = p.sourceInfo.id;
            if DisplayConfigGetDeviceInfo(&mut src.header) != 0 {
                continue;
            }
            let mut tgt = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            tgt.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            tgt.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            tgt.header.adapterId = p.targetInfo.adapterId;
            tgt.header.id = p.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut tgt.header) != 0 {
                continue;
            }
            // DISPLAYCONFIG_TARGET_DEVICE_NAME_FLAGS bit 1: edidIdsValid.
            let edid_valid = tgt.flags.Anonymous.value & 0x2 != 0;
            out.push((
                wide(&src.viewGdiDeviceName),
                TargetName {
                    friendly: wide(&tgt.monitorFriendlyDeviceName),
                    path: wide(&tgt.monitorDevicePath),
                    edid: edid_valid.then_some((tgt.edidManufactureId, tgt.edidProductCodeId)),
                },
            ));
        }
    }
    out
}

/// Every output attached to the desktop, in DXGI order (the `--monitor` index).
pub fn list() -> anyhow::Result<Vec<Monitor>> {
    let names = target_names();
    let mut out = Vec::new();
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut a = 0;
        while let Ok(adapter) = factory.EnumAdapters1(a) {
            a += 1;
            let adapter_name = adapter
                .GetDesc1()
                .map(|d| wide(&d.Description))
                .unwrap_or_default();
            let mut o = 0;
            while let Ok(output) = adapter.EnumOutputs(o) {
                o += 1;
                let Ok(desc) = output.GetDesc() else { continue };
                if !desc.AttachedToDesktop.as_bool() {
                    continue;
                }
                let Ok(output1) = output.cast::<IDXGIOutput1>() else {
                    continue;
                };
                let gdi_name = wide(&desc.DeviceName);
                let r = desc.DesktopCoordinates;
                let mut mi = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let primary = GetMonitorInfoW(desc.Monitor, &mut mi).as_bool()
                    && mi.dwFlags & windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY
                        != 0;
                let t = names.iter().find(|(n, _)| *n == gdi_name).map(|(_, t)| t);
                let (friendly, path, edid) = t
                    .map(|t| (t.friendly.clone(), t.path.clone(), t.edid))
                    .unwrap_or_default();
                out.push(Monitor {
                    adapter: adapter.clone(),
                    output: output1,
                    adapter_name: adapter_name.clone(),
                    virtual_display: vdd::is_vdd_monitor(&friendly, &path, edid),
                    gdi_name,
                    rect: Rect {
                        x: r.left,
                        y: r.top,
                        w: r.right - r.left,
                        h: r.bottom - r.top,
                    },
                    rotation: desc.Rotation,
                    primary,
                    friendly_name: friendly,
                    device_path: path,
                    hmonitor: desc.Monitor,
                });
            }
        }
    }
    Ok(out)
}

/// Bounds of the whole virtual screen (for `MOUSEEVENTF_VIRTUALDESK`).
pub fn virtual_screen() -> Rect {
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        Rect {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Switches `gdi_name` to `w x h` (preferring `hz`) without saving it to the registry, if the
/// driver offers such a mode. Returns true on success; [`restore_mode`] goes back to the registry mode.
pub fn set_mode(gdi_name: &str, w: u32, h: u32, hz: u32) -> bool {
    let name = to_wide(gdi_name);
    let mut best: Option<DEVMODEW> = None;
    unsafe {
        let mut i = 0;
        loop {
            let mut dm = DEVMODEW {
                dmSize: size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if !EnumDisplaySettingsW(
                PCWSTR(name.as_ptr()),
                ENUM_DISPLAY_SETTINGS_MODE(i),
                &mut dm,
            )
            .as_bool()
            {
                break;
            }
            i += 1;
            if dm.dmPelsWidth == w && dm.dmPelsHeight == h {
                let better = best.is_none_or(|b| {
                    (dm.dmDisplayFrequency as i64 - hz as i64).abs()
                        < (b.dmDisplayFrequency as i64 - hz as i64).abs()
                });
                if better {
                    best = Some(dm);
                }
            }
        }
        let Some(mut dm) = best else { return false };
        dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
        ChangeDisplaySettingsExW(PCWSTR(name.as_ptr()), Some(&dm), None, CDS_TYPE(0), None)
            == DISP_CHANGE_SUCCESSFUL
    }
}

pub fn restore_mode(gdi_name: &str) {
    let name = to_wide(gdi_name);
    unsafe {
        let _ = ChangeDisplaySettingsExW(PCWSTR(name.as_ptr()), None, None, CDS_TYPE(0), None);
    }
}

/// Moves any visible top-level windows (including maximized and minimized windows) whose center
/// falls inside one of `source_rects` onto the Primary monitor's taskbar-safe work area.
/// If `source_rects` is empty, rescues any window whose center is outside the Primary monitor.
pub fn gather_windows_from_rects(source_rects: &[Rect]) -> u32 {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::*;

    let (prim, work) = list()
        .ok()
        .and_then(|ms| {
            ms.into_iter().find(|m| m.primary).map(|m| {
                let mut mi = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let work = unsafe {
                    if GetMonitorInfoW(m.hmonitor, &mut mi).as_bool() {
                        Rect {
                            x: mi.rcWork.left,
                            y: mi.rcWork.top,
                            w: (mi.rcWork.right - mi.rcWork.left).max(640),
                            h: (mi.rcWork.bottom - mi.rcWork.top).max(480),
                        }
                    } else {
                        m.rect
                    }
                };
                (m.rect, work)
            })
        })
        .unwrap_or((
            Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1080,
            },
            Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1040,
            },
        ));

    struct Ctx<'a> {
        prim: Rect,
        work: Rect,
        source_rects: &'a [Rect],
        moved: u32,
    }

    fn point_in(x: i32, y: i32, r: Rect) -> bool {
        x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
    }

    fn should_rescue(cx: i32, cy: i32, ctx: &Ctx<'_>) -> bool {
        if point_in(cx, cy, ctx.prim) {
            return false;
        }
        if ctx.source_rects.is_empty() {
            return true;
        }
        ctx.source_rects.iter().any(|&sr| point_in(cx, cy, sr))
    }

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx<'_>);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
            return BOOL(1);
        }
        let mut title = [0u16; 128];
        if GetWindowTextW(hwnd, &mut title) <= 0 {
            return BOOL(1);
        }

        let step = ((ctx.moved % 8) as i32) * 32;

        // Minimized windows: clamp their saved restore rectangle back onto the primary work area
        // without un-minimizing them, so clicking them later restores them onto the main screen.
        if IsIconic(hwnd).as_bool() {
            let mut wp = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            if GetWindowPlacement(hwnd, &mut wp).is_ok() {
                let nr = wp.rcNormalPosition;
                let w = nr.right - nr.left;
                let h = nr.bottom - nr.top;
                if w >= 100 && h >= 80 {
                    let cx = nr.left + w / 2;
                    let cy = nr.top + h / 2;
                    if should_rescue(cx, cy, ctx) {
                        let new_w = w.clamp(640, (ctx.work.w - 80).max(640));
                        let new_h = h.clamp(420, (ctx.work.h - 80).max(420));
                        let max_x = (ctx.work.x + ctx.work.w - new_w).max(ctx.work.x);
                        let max_y = (ctx.work.y + ctx.work.h - new_h).max(ctx.work.y);
                        let nx = (ctx.work.x + 40 + step).min(max_x);
                        let ny = (ctx.work.y + 32 + step).min(max_y);
                        wp.rcNormalPosition = RECT {
                            left: nx,
                            top: ny,
                            right: nx + new_w,
                            bottom: ny + new_h,
                        };
                        if SetWindowPlacement(hwnd, &wp).is_ok() {
                            ctx.moved += 1;
                        }
                    }
                }
            }
            return BOOL(1);
        }

        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() {
            return BOOL(1);
        }
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w < 100 || h < 80 {
            return BOOL(1);
        }
        let cx = r.left + w / 2;
        let cy = r.top + h / 2;
        if should_rescue(cx, cy, ctx) {
            let was_maximized = IsZoomed(hwnd).as_bool();
            let new_w = w.clamp(640, (ctx.work.w - 80).max(640));
            let new_h = h.clamp(420, (ctx.work.h - 80).max(420));
            let max_x = (ctx.work.x + ctx.work.w - new_w).max(ctx.work.x);
            let max_y = (ctx.work.y + ctx.work.h - new_h).max(ctx.work.y);
            let nx = (ctx.work.x + 40 + step).min(max_x);
            let ny = (ctx.work.y + 32 + step).min(max_y);
            if was_maximized {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            if SetWindowPos(
                hwnd,
                None,
                nx,
                ny,
                new_w,
                new_h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
            .is_ok()
            {
                if was_maximized {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                }
                ctx.moved += 1;
            }
        }
        BOOL(1)
    }

    let mut ctx = Ctx {
        prim,
        work,
        source_rects,
        moved: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    if ctx.moved > 0 {
        crate::info!(
            "Gathered {} off-screen window(s) onto primary monitor",
            ctx.moved
        );
    }
    ctx.moved
}

/// Moves any visible top-level windows (including maximized and minimized windows) trapped on
/// secondary/off-screen monitors back onto the Primary monitor's taskbar-safe work area.
pub fn gather_windows_to_primary() -> u32 {
    gather_windows_from_rects(&[])
}

/// Lightweight idle watchdog check: if a physical monitor (e.g. HDMI) is active alongside any
/// unclaimed Virtual Display Driver monitor(s), rescue windows from those unused VDDs and detach
/// only those unused VDDs (never touching physical monitors or actively claimed device VDDs).
/// Never touches VDD in headless mode (when no physical monitor is active).
pub fn collapse_idle_vdd_except(claimed: &std::collections::HashSet<String>) -> bool {
    let Ok(ms) = list() else { return false };
    let has_physical = ms.iter().any(|m| !m.virtual_display);
    if !has_physical {
        return false;
    }
    let unused_vdds: Vec<String> = ms
        .iter()
        .filter(|m| m.virtual_display && !claimed.contains(&m.gdi_name))
        .map(|m| m.gdi_name.clone())
        .collect();
    if unused_vdds.is_empty() {
        return false;
    }
    crate::info!(
        "Idle display watchdog: collapsing {} unused VDD monitor(s) while physical display is active",
        unused_vdds.len()
    );
    let mut detached_any = false;
    for gdi in unused_vdds {
        if detach_vdd_monitor(&gdi) {
            detached_any = true;
        }
    }
    detached_any
}

/// Finds an unclaimed active VDD monitor, or activates a new available VDD monitor via
/// `SetDisplayConfig` so N concurrent devices can each claim their own independent virtual screen.
pub fn attach_available_vdd(claimed: &std::collections::HashSet<String>) -> Option<String> {
    if let Ok(ms) = list() {
        if let Some(m) = ms
            .iter()
            .find(|m| m.virtual_display && !claimed.contains(&m.gdi_name))
        {
            return Some(m.gdi_name.clone());
        }
    }

    let before_vdds: std::collections::HashSet<String> = list()
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.virtual_display)
        .map(|m| m.gdi_name)
        .collect();

    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ALL_PATHS, &mut np, &mut nm) != ERROR_SUCCESS {
            return None;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(
            QDC_ALL_PATHS,
            &mut np,
            paths.as_mut_ptr(),
            &mut nm,
            modes.as_mut_ptr(),
            None,
        ) != ERROR_SUCCESS
        {
            return None;
        }
        paths.truncate(np as usize);

        let mut used_sources: Vec<(i32, u32, u32)> = Vec::new();
        let mut active_targets: Vec<(i32, u32, u32)> = Vec::new();
        let mut inactive_vdd_indices: Vec<usize> = Vec::new();

        for (idx, p) in paths.iter().enumerate() {
            let active = (p.flags & DISPLAYCONFIG_PATH_ACTIVE) != 0;
            let tgt_key = (
                p.targetInfo.adapterId.HighPart,
                p.targetInfo.adapterId.LowPart,
                p.targetInfo.id,
            );
            if active {
                used_sources.push((
                    p.sourceInfo.adapterId.HighPart,
                    p.sourceInfo.adapterId.LowPart,
                    p.sourceInfo.id,
                ));
                active_targets.push(tgt_key);
                continue;
            }
            if !p.targetInfo.targetAvailable.as_bool() {
                continue;
            }
            let mut tgt = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            tgt.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            tgt.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            tgt.header.adapterId = p.targetInfo.adapterId;
            tgt.header.id = p.targetInfo.id;
            let is_vdd = if DisplayConfigGetDeviceInfo(&mut tgt.header) == 0 {
                let edid_valid = tgt.flags.Anonymous.value & 0x2 != 0;
                let edid = edid_valid.then_some((tgt.edidManufactureId, tgt.edidProductCodeId));
                vdd::is_vdd_monitor(
                    &wide(&tgt.monitorFriendlyDeviceName),
                    &wide(&tgt.monitorDevicePath),
                    edid,
                )
            } else {
                false
            };
            if is_vdd {
                inactive_vdd_indices.push(idx);
            }
        }

        // Pick an inactive VDD path whose target isn't already active and whose source isn't used.
        let chosen = inactive_vdd_indices
            .iter()
            .copied()
            .find(|&idx| {
                let p = &paths[idx];
                let tgt_key = (
                    p.targetInfo.adapterId.HighPart,
                    p.targetInfo.adapterId.LowPart,
                    p.targetInfo.id,
                );
                let src_key = (
                    p.sourceInfo.adapterId.HighPart,
                    p.sourceInfo.adapterId.LowPart,
                    p.sourceInfo.id,
                );
                !active_targets.contains(&tgt_key) && !used_sources.contains(&src_key)
            })
            .or_else(|| {
                inactive_vdd_indices.iter().copied().find(|&idx| {
                    let p = &paths[idx];
                    let tgt_key = (
                        p.targetInfo.adapterId.HighPart,
                        p.targetInfo.adapterId.LowPart,
                        p.targetInfo.id,
                    );
                    !active_targets.contains(&tgt_key)
                })
            })?;

        let mut active_paths: Vec<DISPLAYCONFIG_PATH_INFO> = paths
            .iter()
            .filter(|p| (p.flags & DISPLAYCONFIG_PATH_ACTIVE) != 0)
            .copied()
            .collect();
        let mut new_path = paths[chosen];
        new_path.flags |= DISPLAYCONFIG_PATH_ACTIVE;
        active_paths.push(new_path);
        for p in &mut active_paths {
            p.sourceInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
            p.targetInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
        }
        let r = SetDisplayConfig(
            Some(&active_paths),
            None,
            SDC_APPLY
                | SDC_USE_SUPPLIED_DISPLAY_CONFIG
                | SDC_ALLOW_CHANGES
                | SDC_SAVE_TO_DATABASE,
        );
        if r != 0 {
            return None;
        }
        crate::info!("Activated Virtual Display Driver monitor for extended session");
        std::thread::sleep(std::time::Duration::from_millis(450));
    }

    let after = list().ok()?;
    after
        .iter()
        .find(|m| m.virtual_display && !before_vdds.contains(&m.gdi_name) && !claimed.contains(&m.gdi_name))
        .or_else(|| {
            after
                .iter()
                .find(|m| m.virtual_display && !claimed.contains(&m.gdi_name))
        })
        .map(|m| m.gdi_name.clone())
}

/// Detaches a single specific Virtual Display Driver monitor (`gdi_name`), rescuing ONLY windows
/// on that monitor so other physical monitors and other active device monitors remain untouched.
/// Safety guard: never detaches if it is the sole active display (headless safety).
pub fn detach_vdd_monitor(gdi_name: &str) -> bool {
    let Ok(ms) = list() else { return false };
    let Some(target) = ms
        .iter()
        .find(|m| m.virtual_display && m.gdi_name == gdi_name)
    else {
        return true;
    };
    let other_active = ms.iter().filter(|m| m.gdi_name != gdi_name).count();
    if other_active == 0 {
        return false;
    }
    let target_rect = target.rect;
    gather_windows_from_rects(&[target_rect]);

    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != ERROR_SUCCESS {
            return false;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut np,
            paths.as_mut_ptr(),
            &mut nm,
            modes.as_mut_ptr(),
            None,
        ) != ERROR_SUCCESS
        {
            return false;
        }
        paths.truncate(np as usize);

        let mut remaining: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::with_capacity(paths.len());
        let mut removed = false;
        for p in paths {
            let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            src.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            src.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            src.header.adapterId = p.sourceInfo.adapterId;
            src.header.id = p.sourceInfo.id;
            let src_gdi = if DisplayConfigGetDeviceInfo(&mut src.header) == 0 {
                wide(&src.viewGdiDeviceName)
            } else {
                String::new()
            };
            if src_gdi == gdi_name {
                removed = true;
                continue;
            }
            let mut keep = p;
            keep.sourceInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
            keep.targetInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
            remaining.push(keep);
        }
        if !removed || remaining.is_empty() {
            return false;
        }
        let r = SetDisplayConfig(
            Some(&remaining),
            None,
            SDC_APPLY
                | SDC_USE_SUPPLIED_DISPLAY_CONFIG
                | SDC_ALLOW_CHANGES
                | SDC_SAVE_TO_DATABASE,
        );
        if r == 0 {
            crate::info!("Detached Virtual Display Driver monitor {gdi_name}");
            std::thread::sleep(std::time::Duration::from_millis(350));
            gather_windows_from_rects(&[target_rect]);
            return true;
        }
        false
    }
}

/// Attaches or detaches the Virtual Display Driver monitor cleanly using SetDisplayConfig.
/// Safety guard: never detaches VDD if no other active physical display is present.
pub fn set_vdd_attached(attach: bool) -> bool {
    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ALL_PATHS, &mut np, &mut nm) != ERROR_SUCCESS {
            return false;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(
            QDC_ALL_PATHS,
            &mut np,
            paths.as_mut_ptr(),
            &mut nm,
            modes.as_mut_ptr(),
            None,
        ) != ERROR_SUCCESS
        {
            return false;
        }
        paths.truncate(np as usize);

        let mut vdd_indices = Vec::new();
        let mut active_non_vdd = 0usize;
        let mut used_sources: Vec<(i32, u32, u32)> = Vec::new();

        for (idx, p) in paths.iter().enumerate() {
            let mut tgt = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            tgt.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            tgt.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            tgt.header.adapterId = p.targetInfo.adapterId;
            tgt.header.id = p.targetInfo.id;
            let is_vdd = if DisplayConfigGetDeviceInfo(&mut tgt.header) == 0 {
                let edid_valid = tgt.flags.Anonymous.value & 0x2 != 0;
                let edid = edid_valid.then_some((tgt.edidManufactureId, tgt.edidProductCodeId));
                vdd::is_vdd_monitor(
                    &wide(&tgt.monitorFriendlyDeviceName),
                    &wide(&tgt.monitorDevicePath),
                    edid,
                )
            } else {
                false
            };
            let active = (p.flags & DISPLAYCONFIG_PATH_ACTIVE) != 0;
            if is_vdd {
                vdd_indices.push((idx, active, p.targetInfo.targetAvailable.as_bool()));
            } else if active {
                active_non_vdd += 1;
                used_sources.push((
                    p.sourceInfo.adapterId.HighPart,
                    p.sourceInfo.adapterId.LowPart,
                    p.sourceInfo.id,
                ));
            }
        }

        if vdd_indices.is_empty() {
            return false;
        }

        if !attach {
            // Never detach VDD if it is the only active display (headless field safety).
            if active_non_vdd == 0 {
                return false;
            }
            if !vdd_indices.iter().any(|(_, active, _)| *active) {
                return true;
            }
            // Rescue ONLY windows sitting on active VDD monitors so physical secondary monitors stay untouched.
            let vdd_rects: Vec<Rect> = list()
                .unwrap_or_default()
                .into_iter()
                .filter(|m| m.virtual_display)
                .map(|m| m.rect)
                .collect();
            if !vdd_rects.is_empty() {
                gather_windows_from_rects(&vdd_rects);
            }
            let mut active_paths: Vec<DISPLAYCONFIG_PATH_INFO> = paths
                .iter()
                .enumerate()
                .filter(|(i, p)| {
                    (p.flags & DISPLAYCONFIG_PATH_ACTIVE) != 0
                        && !vdd_indices.iter().any(|(vi, _, _)| vi == i)
                })
                .map(|(_, p)| *p)
                .collect();
            for p in &mut active_paths {
                p.sourceInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
                p.targetInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
            }
            let r = SetDisplayConfig(
                Some(&active_paths),
                None,
                SDC_APPLY
                    | SDC_USE_SUPPLIED_DISPLAY_CONFIG
                    | SDC_ALLOW_CHANGES
                    | SDC_SAVE_TO_DATABASE,
            );
            if r == 0 {
                crate::info!("Detached unused Virtual Display Driver monitor(s)");
                std::thread::sleep(std::time::Duration::from_millis(350));
                if !vdd_rects.is_empty() {
                    gather_windows_from_rects(&vdd_rects);
                }
                return true;
            }
            return false;
        } else {
            if vdd_indices.iter().any(|(_, active, _)| *active) {
                return true;
            }
            // Pick a VDD path with an available target and unused source id so Windows extends it.
            let chosen = vdd_indices
                .iter()
                .find(|(idx, _, avail)| {
                    *avail && {
                        let p = &paths[*idx];
                        !used_sources.contains(&(
                            p.sourceInfo.adapterId.HighPart,
                            p.sourceInfo.adapterId.LowPart,
                            p.sourceInfo.id,
                        ))
                    }
                })
                .or_else(|| vdd_indices.iter().find(|(_, _, avail)| *avail));
            let Some(&(vdd_idx, _, _)) = chosen else {
                return false;
            };
            let mut active_paths: Vec<DISPLAYCONFIG_PATH_INFO> = paths
                .iter()
                .filter(|p| (p.flags & DISPLAYCONFIG_PATH_ACTIVE) != 0)
                .copied()
                .collect();
            let mut vdd_path = paths[vdd_idx];
            vdd_path.flags |= DISPLAYCONFIG_PATH_ACTIVE;
            active_paths.push(vdd_path);
            for p in &mut active_paths {
                p.sourceInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
                p.targetInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
            }
            let r = SetDisplayConfig(
                Some(&active_paths),
                None,
                SDC_APPLY
                    | SDC_USE_SUPPLIED_DISPLAY_CONFIG
                    | SDC_ALLOW_CHANGES
                    | SDC_SAVE_TO_DATABASE,
            );
            if r == 0 {
                crate::info!("Activated Virtual Display Driver as extended 2nd monitor");
                std::thread::sleep(std::time::Duration::from_millis(450));
                return true;
            }
            false
        }
    }
}

/// Positions a specific active Virtual Display Driver monitor (`target_gdi`, or the first active
/// VDD if `None`) on the requested outer edge (`Left`, `Right`, `Top`, or `Bottom`) without
/// overlapping existing physical or virtual monitors — so 2nd, 3rd, 4th+ monitors tile cleanly.
pub fn position_vdd_by_gdi(target_gdi: Option<&str>, pos: crate::settings::ExtendPosition) -> bool {
    use crate::settings::ExtendPosition;
    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != ERROR_SUCCESS {
            return false;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut np,
            paths.as_mut_ptr(),
            &mut nm,
            modes.as_mut_ptr(),
            None,
        ) != ERROR_SUCCESS
        {
            return false;
        }
        paths.truncate(np as usize);
        modes.truncate(nm as usize);

        let mut primary_mode_idx: Option<usize> = None;
        let mut vdd_mode_idx: Option<usize> = None;
        let mut other_mode_indices: Vec<usize> = Vec::new();

        for p in &paths {
            let src_idx = p.sourceInfo.Anonymous.modeInfoIdx as usize;
            if src_idx >= modes.len() {
                continue;
            }
            let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            src.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            src.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            src.header.adapterId = p.sourceInfo.adapterId;
            src.header.id = p.sourceInfo.id;
            let src_gdi = if DisplayConfigGetDeviceInfo(&mut src.header) == 0 {
                wide(&src.viewGdiDeviceName)
            } else {
                String::new()
            };

            let mut tgt = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            tgt.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            tgt.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            tgt.header.adapterId = p.targetInfo.adapterId;
            tgt.header.id = p.targetInfo.id;
            let is_vdd = if DisplayConfigGetDeviceInfo(&mut tgt.header) == 0 {
                let edid_valid = tgt.flags.Anonymous.value & 0x2 != 0;
                let edid = edid_valid.then_some((tgt.edidManufactureId, tgt.edidProductCodeId));
                vdd::is_vdd_monitor(
                    &wide(&tgt.monitorFriendlyDeviceName),
                    &wide(&tgt.monitorDevicePath),
                    edid,
                )
            } else {
                false
            };

            let is_target_vdd = match target_gdi {
                Some(want) => src_gdi == want,
                None => is_vdd && vdd_mode_idx.is_none(),
            };

            if is_target_vdd {
                vdd_mode_idx = Some(src_idx);
            } else {
                other_mode_indices.push(src_idx);
                let sm = modes[src_idx].Anonymous.sourceMode;
                if sm.position.x == 0 && sm.position.y == 0 {
                    primary_mode_idx = Some(src_idx);
                } else if primary_mode_idx.is_none() {
                    primary_mode_idx = Some(src_idx);
                }
            }
        }

        let (Some(p_idx), Some(v_idx)) = (primary_mode_idx, vdd_mode_idx) else {
            return false;
        };
        if p_idx == v_idx {
            return false;
        }

        let p_sm = modes[p_idx].Anonymous.sourceMode;
        let v_sm = modes[v_idx].Anonymous.sourceMode;
        let (pw, ph) = (p_sm.width as i32, p_sm.height as i32);
        let (vw, vh) = (v_sm.width as i32, v_sm.height as i32);
        let (px, py) = (p_sm.position.x, p_sm.position.y);

        // Compute outer bounds of all OTHER active monitors so 3rd/4th+ displays never overlap.
        let mut min_x = px;
        let mut max_x = px + pw;
        let mut min_y = py;
        let mut max_y = py + ph;
        for &oi in &other_mode_indices {
            let sm = modes[oi].Anonymous.sourceMode;
            min_x = min_x.min(sm.position.x);
            max_x = max_x.max(sm.position.x + sm.width as i32);
            min_y = min_y.min(sm.position.y);
            max_y = max_y.max(sm.position.y + sm.height as i32);
        }

        let (nx, ny) = match pos {
            ExtendPosition::Right => (max_x, py),
            ExtendPosition::Left => (min_x - vw, py),
            ExtendPosition::Top => (px + (pw - vw) / 2, min_y - vh),
            ExtendPosition::Bottom => (px + (pw - vw) / 2, max_y),
        };

        if v_sm.position.x == nx && v_sm.position.y == ny {
            return true;
        }

        modes[v_idx].Anonymous.sourceMode.position.x = nx;
        modes[v_idx].Anonymous.sourceMode.position.y = ny;

        let r = SetDisplayConfig(
            Some(&paths),
            Some(&modes),
            SDC_APPLY
                | SDC_USE_SUPPLIED_DISPLAY_CONFIG
                | SDC_ALLOW_CHANGES
                | SDC_SAVE_TO_DATABASE,
        );
        if r == 0 {
            crate::info!(
                "Positioned Virtual Display Driver ({}) to {} ({nx}, {ny})",
                target_gdi.unwrap_or("default"),
                pos.label()
            );
            std::thread::sleep(std::time::Duration::from_millis(250));
            return true;
        }
        false
    }
}

/// Positions the first active Virtual Display Driver monitor relative to the Primary monitor.
pub fn position_vdd(pos: crate::settings::ExtendPosition) -> bool {
    position_vdd_by_gdi(None, pos)
}
