//! The Windows [`Platform`]: picks the monitor (the Virtual Display Driver's when installed,
//! else mirroring with NOTICE 5), builds capture + encoder per stream, injects input.

use super::capture::{Capture, Captured};
use super::clipboard::Clipboard;
use super::encoder::{Encoder, EncoderConfig};
use super::input::Injector;
use super::monitors::{self, Monitor};
use super::{audio, ComGuard};
use crate::input::InputTarget;
use crate::negotiate::{auto_bitrate, fit_aspect};
use crate::platform::{
    AudioStream, EncodedFrame, FrameSink, OpenedStream, Platform, StreamRequest, VideoPipeline,
};
use crate::proto::messages::{host_caps, notice, stream_flags, Codec, InputEvent, Message, Notice};
use crate::util::now_us;
use anyhow::{anyhow, bail, Context};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dxgi::Common::DXGI_MODE_ROTATION_IDENTITY;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

pub struct WinPlatform {
    monitor_choice: Option<usize>,
    force_mirror_primary: bool,
    auto_collapse_vdd_on_idle: bool,
    extend_position: crate::settings::ExtendPosition,
    claimed_vdds: Arc<Mutex<HashSet<String>>>,
    claimed_vdd_gdi: Option<String>,
    injector: Injector,
    clipboard: Option<Clipboard>,
    /// GDI name of a display whose mode this session changed.
    mode_changed: Option<String>,
    notices: Option<FrameSink>,
    input_notice_sent: bool,
    _com: ComGuard,
}

impl WinPlatform {
    pub fn new(monitor_choice: Option<usize>) -> anyhow::Result<WinPlatform> {
        Self::new_with_mirror(monitor_choice, false)
    }

    pub fn new_with_mirror(
        monitor_choice: Option<usize>,
        force_mirror_primary: bool,
    ) -> anyhow::Result<WinPlatform> {
        Self::new_with_options(
            monitor_choice,
            force_mirror_primary,
            crate::settings::ExtendPosition::Right,
        )
    }

    pub fn new_with_options(
        monitor_choice: Option<usize>,
        force_mirror_primary: bool,
        extend_position: crate::settings::ExtendPosition,
    ) -> anyhow::Result<WinPlatform> {
        let com = ComGuard::new();
        let monitors = monitors::list()?;
        if monitors.is_empty() {
            bail!("no monitor attached to the desktop");
        }
        if let Some(i) = monitor_choice {
            if i >= monitors.len() {
                bail!(
                    "--monitor {i}: only {} monitor(s), see `acs-cli list`",
                    monitors.len()
                );
            }
        }
        let clipboard = Clipboard::new()
            .map_err(|e| crate::warn!("clipboard unavailable: {e}"))
            .ok();
        Ok(WinPlatform {
            monitor_choice,
            force_mirror_primary,
            auto_collapse_vdd_on_idle: true,
            extend_position,
            claimed_vdds: Arc::new(Mutex::new(HashSet::new())),
            claimed_vdd_gdi: None,
            injector: Injector::new(),
            clipboard,
            mode_changed: None,
            notices: None,
            input_notice_sent: false,
            _com: com,
        })
    }

    pub fn with_auto_collapse(mut self, enabled: bool) -> Self {
        self.auto_collapse_vdd_on_idle = enabled;
        self
    }

    pub fn with_claimed_vdds(mut self, claimed: Arc<Mutex<HashSet<String>>>) -> Self {
        self.claimed_vdds = claimed;
        self
    }

    fn release_claimed_vdd(&mut self, detach: bool) {
        if let Some(gdi) = self.claimed_vdd_gdi.take() {
            if let Ok(mut guard) = self.claimed_vdds.lock() {
                guard.remove(&gdi);
            }
            if detach && self.auto_collapse_vdd_on_idle {
                let _ = monitors::detach_vdd_monitor(&gdi);
            }
        }
    }

    fn pick(&self, monitors: &[Monitor], mirror: bool) -> usize {
        if let Some(i) = self.monitor_choice {
            return i;
        }
        let primary = monitors.iter().position(|m| m.primary).unwrap_or(0);
        if mirror {
            return primary;
        }
        monitors
            .iter()
            .position(|m| m.virtual_display)
            .unwrap_or(primary)
    }
}

fn logical_size(m: &Monitor) -> (u32, u32) {
    let (mut dx, mut dy) = (96u32, 96u32);
    unsafe {
        let _ = GetDpiForMonitor(m.hmonitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    }
    (
        (m.rect.w as u32 * 96) / dx.max(1),
        (m.rect.h as u32 * 96) / dy.max(1),
    )
}

impl Platform for WinPlatform {
    fn host_os(&self) -> String {
        format!("Windows ({})", std::env::consts::ARCH)
    }

    fn host_caps(&self) -> u32 {
        let mut caps = host_caps::MOUSE_SIDE_BUTTONS;
        if self.injector.has_touch() {
            caps |= host_caps::NATIVE_TOUCH;
        }
        if self.injector.has_pen() {
            caps |= host_caps::NATIVE_PEN;
        }
        if self.clipboard.is_some() {
            caps |= host_caps::CLIPBOARD;
        }
        caps
    }

    fn open_stream(
        &mut self,
        req: &StreamRequest<'_>,
        sink: FrameSink,
    ) -> anyhow::Result<OpenedStream> {
        let plan = req.plan;
        let mirror_requested = plan.wants_mirror() || self.force_mirror_primary;
        // Dynamically claim/release a dedicated Virtual Display Driver monitor per session so
        // 2nd, 3rd, 4th+ devices each get their own independent virtual monitor without colliding.
        if !mirror_requested {
            let keep_existing = self.claimed_vdd_gdi.as_deref().is_some_and(|gdi| {
                monitors::list()
                    .map(|ms| ms.iter().any(|m| m.virtual_display && m.gdi_name == gdi))
                    .unwrap_or(false)
            });
            if !keep_existing {
                self.release_claimed_vdd(false);
                if let Ok(mut guard) = self.claimed_vdds.lock() {
                    if let Some(gdi) = monitors::attach_available_vdd(&guard) {
                        guard.insert(gdi.clone());
                        self.claimed_vdd_gdi = Some(gdi);
                    }
                }
            }
        } else {
            self.release_claimed_vdd(true);
            // If no other sessions have claimed a VDD, also collapse any idle unclaimed VDD.
            if self.auto_collapse_vdd_on_idle {
                if let Ok(guard) = self.claimed_vdds.lock() {
                    let _ = monitors::collapse_idle_vdd_except(&guard);
                }
            }
        }
        let monitors = monitors::list()?;
        if monitors.is_empty() {
            bail!("no monitor attached to the desktop");
        }
        let idx = if !mirror_requested {
            if let Some(ref gdi) = self.claimed_vdd_gdi {
                monitors
                    .iter()
                    .position(|m| m.gdi_name == *gdi)
                    .unwrap_or_else(|| self.pick(&monitors, true))
            } else {
                // All available VDD monitors are already claimed by other devices (or VDD not installed).
                self.pick(&monitors, true)
            }
        } else {
            self.pick(&monitors, true)
        }
        .min(monitors.len() - 1);
        let mut m = monitors.into_iter().nth(idx).expect("index checked");
        let extend = m.virtual_display && !mirror_requested && self.claimed_vdd_gdi.as_deref() == Some(m.gdi_name.as_str());
        let mut notices = Vec::new();
        if !mirror_requested && !extend {
            notices.push((
                notice::VIRTUAL_DISPLAY_UNAVAILABLE,
                format!(
                    "No free virtual display available (increase <count> in Virtual Display Driver vdd_settings.xml for more simultaneous monitors); mirroring {}",
                    if m.friendly_name.is_empty() { &m.gdi_name } else { &m.friendly_name }
                ),
            ));
        }

        let (mut w, mut h) = (plan.width, plan.height);
        // Keep the user's mode on rotated displays. Driver modes can reset the orientation.
        // Upgrade VDD out of default low-res modes (e.g. 800x600) in BOTH extend and headless
        // primary-mirror modes so aspect ratio and touch/mouse coordinates are crisp 16:9/1080p.
        if m.virtual_display
            && m.rotation.0 <= DXGI_MODE_ROTATION_IDENTITY.0
            && m.rect.w >= m.rect.h
        {
            let mut switched = false;
            if (m.rect.w as u32, m.rect.h as u32) != (w, h)
                && monitors::set_mode(&m.gdi_name, w, h, plan.fps)
            {
                switched = true;
            } else if (m.rect.w < 1280 || m.rect.h < 720)
                && monitors::set_mode(&m.gdi_name, 1920, 1080, plan.fps)
            {
                switched = true;
            }
            if switched {
                if extend {
                    self.mode_changed = Some(m.gdi_name.clone());
                }
                std::thread::sleep(Duration::from_millis(300));
                let gdi = m.gdi_name.clone();
                m = monitors::list()?
                    .into_iter()
                    .find(|x| x.gdi_name == gdi)
                    .ok_or_else(|| anyhow!("{gdi} vanished after the mode change"))?;
            } else if extend && (m.rect.w as u32, m.rect.h as u32) != (w, h) {
                notices.push((
                    notice::RESOLUTION_UNSUPPORTED,
                    format!(
                        "The virtual display has no {w}x{h} mode (add it to vdd_settings.xml); using {}x{}",
                        m.rect.w, m.rect.h
                    ),
                ));
            }
        }
        if extend {
            let target_pos = crate::settings::ExtendPosition::from_stream_flags(plan.flags)
                .unwrap_or(self.extend_position);
            if monitors::position_vdd_by_gdi(Some(&m.gdi_name), target_pos) {
                let gdi = m.gdi_name.clone();
                if let Some(updated) = monitors::list()?.into_iter().find(|x| x.gdi_name == gdi) {
                    m = updated;
                }
            }
        }
        if m.rect.w < m.rect.h {
            // The decoder's width and height limits apply to the encoded axes.
            if req.device.max_decode_w != 0 {
                w = w.min(u32::from(req.device.max_decode_w));
            }
            if req.device.max_decode_h != 0 {
                h = h.min(u32::from(req.device.max_decode_h));
            }
        }
        if (m.rect.w as u32, m.rect.h as u32) != (w, h) {
            (w, h) = fit_aspect(m.rect.w as u32, m.rect.h as u32, w, h);
        }
        let fps = plan.fps.min(120);
        let client_cursor = plan.wants(stream_flags::CLIENT_CURSOR);

        let mut capture = None;
        let mut last_err = None;
        // Right after a mode change the output may not be ready to duplicate yet.
        for _ in 0..10 {
            match Capture::new(
                &m,
                w,
                h,
                fps,
                !client_cursor,
                client_cursor.then(|| sink.clone()),
            ) {
                Ok(c) => {
                    capture = Some(c);
                    break;
                }
                Err(e) => {
                    last_err = Some(e);
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
        }
        let capture = capture
            .ok_or_else(|| last_err.unwrap())
            .with_context(|| format!("capturing {}", m.gdi_name))?;

        let luid = unsafe { m.adapter.GetDesc1() }?.AdapterLuid;
        let mut codec = plan.codec;
        let kbps_for = |c: Codec| {
            if plan.bitrate_kbps == 0 {
                auto_bitrate(w, h, fps, plan.quality, c)
            } else {
                plan.bitrate_kbps
            }
        };
        let encoder = match Encoder::new(
            &capture.device,
            capture.context(),
            luid,
            EncoderConfig {
                codec,
                width: w,
                height: h,
                fps,
                kbps: kbps_for(codec),
            },
        ) {
            Ok(e) => e,
            Err(e) if codec == Codec::Hevc && req.device.codecs & Codec::H264.bit() != 0 => {
                crate::info!("no HEVC encoder ({e:#}); using H.264");
                codec = Codec::H264;
                Encoder::new(
                    &capture.device,
                    capture.context(),
                    luid,
                    EncoderConfig {
                        codec,
                        width: w,
                        height: h,
                        fps,
                        kbps: kbps_for(codec),
                    },
                )?
            }
            Err(e) => return Err(e),
        };
        if !encoder.hardware {
            notices.push((
                notice::SOFTWARE_ENCODER,
                format!(
                    "Hardware {} encoder unavailable; using software",
                    codec.name()
                ),
            ));
        }

        let mut flags = 0;
        if !extend {
            flags |= stream_flags::MIRROR;
        }
        if client_cursor {
            flags |= stream_flags::CLIENT_CURSOR;
        }
        let (logical_w, logical_h) = logical_size(&m);
        self.injector.set_target(Some(InputTarget {
            monitor: m.rect,
            stream_w: w,
            stream_h: h,
        }));
        self.notices = Some(sink);
        let source = format!(
            "{} ({}) via {}",
            m,
            if extend { "extended" } else { "mirrored" },
            encoder.name
        );
        Ok(OpenedStream {
            width: w,
            height: h,
            fps,
            codec,
            bitrate_kbps: kbps_for(codec),
            flags,
            logical_w,
            logical_h,
            notices,
            hardware_encoder: encoder.hardware,
            source,
            pipeline: Box::new(WinPipeline {
                capture,
                encoder,
                gdi_name: m.gdi_name.clone(),
                expected_rect: m.rect,
                follow_primary: mirror_requested,
                last_topology_check: Instant::now(),
                interval: Duration::from_secs(1) / fps.max(1),
                next_capture: None,
                last_change: None,
                idle_repeats_left: 0,
                _com: None,
            }),
        })
    }

    fn inject(&mut self, event: InputEvent) {
        self.injector.handle(event);
    }

    fn input_tick(&mut self) {
        self.injector.tick();
        if let Some(c) = &self.clipboard {
            c.pump();
        }
        if let (Some(msg), false, Some(sink)) = (
            &self.injector.blocked,
            self.input_notice_sent,
            &self.notices,
        ) {
            self.input_notice_sent = true;
            sink(
                Notice {
                    code: notice::INPUT_PERMISSION,
                    message: format!("{msg}. Windows blocks input into elevated windows unless usethatscreen-win runs as administrator."),
                }
                .frame(),
            );
        }
    }

    fn start_audio(&mut self, sink: FrameSink) -> anyhow::Result<Option<AudioStream>> {
        audio::start(sink).map(Some)
    }

    fn clipboard_changed(&mut self) -> Option<String> {
        self.clipboard.as_mut()?.changed()
    }

    fn set_clipboard(&mut self, text: &str) {
        if let Some(c) = &mut self.clipboard {
            c.set(text);
        }
    }

    fn end_session(&mut self) {
        self.injector.reset();
        self.injector.set_target(None);
        if let Some(gdi) = self.mode_changed.take() {
            monitors::restore_mode(&gdi);
        }
        // Release and detach ONLY this session's claimed virtual display (rescuing only windows
        // from this monitor so physical displays and other active device monitors stay untouched).
        self.release_claimed_vdd(true);
    }
}

impl Drop for WinPlatform {
    fn drop(&mut self) {
        self.release_claimed_vdd(false);
    }
}

/// Delay after the last change before the idle repeats start (PROTOCOL.md 5.2).
const IDLE_DELAY: Duration = Duration::from_millis(100);
/// Some decoders hold frames until more input arrives; this many repeats push a static screen through.
const IDLE_REPEATS: u32 = 8;

/// Capture → NV12 → encoder, paced to the stream rate. Runs on the session's video thread.
struct WinPipeline {
    capture: Capture,
    encoder: Encoder,
    gdi_name: String,
    expected_rect: crate::input::Rect,
    follow_primary: bool,
    last_topology_check: Instant,
    interval: Duration,
    next_capture: Option<Instant>,
    last_change: Option<Instant>,
    idle_repeats_left: u32,
    /// Joins the MTA on the video thread; declared last so it is released after the COM objects.
    _com: Option<ComGuard>,
}

// All COM objects here live in the MTA (`ComGuard`), so they may be used from the video thread.
unsafe impl Send for WinPipeline {}

impl VideoPipeline for WinPipeline {
    fn next_frame(&mut self, force_keyframe: bool) -> anyhow::Result<Option<EncodedFrame>> {
        if self._com.is_none() {
            self._com = Some(ComGuard::new());
        }
        if self.last_topology_check.elapsed() >= Duration::from_millis(1500) {
            self.last_topology_check = Instant::now();
            if let Ok(list) = monitors::list() {
                if self.follow_primary {
                    if let Some(primary) = list.iter().find(|m| m.primary) {
                        if primary.gdi_name != self.gdi_name || primary.rect != self.expected_rect {
                            bail!("display topology changed; reconnecting");
                        }
                    }
                } else {
                    match list.iter().find(|m| m.gdi_name == self.gdi_name) {
                        Some(m) if m.rect == self.expected_rect => {}
                        _ => bail!("display mode changed; reconnecting"),
                    }
                }
            }
        }
        let now = Instant::now();
        let scheduled = self.next_capture.unwrap_or(now);
        if scheduled > now {
            std::thread::sleep(scheduled - now);
        }
        // Keep the cadence across short delays and reset after a missed frame interval.
        let now = Instant::now();
        let next = scheduled + self.interval;
        self.next_capture = Some(if next > now {
            next
        } else {
            now + self.interval
        });
        let timeout = self.interval.as_millis().clamp(1, 100) as u32;
        match self.capture.capture(timeout, force_keyframe)? {
            Captured::Frame(nv12) => {
                self.last_change = Some(Instant::now());
                self.idle_repeats_left = IDLE_REPEATS;
                self.encoder.encode(&nv12, now_us(), force_keyframe)
            }
            Captured::Unchanged => {
                let idle = self.last_change.is_some_and(|t| t.elapsed() >= IDLE_DELAY);
                if !idle || self.idle_repeats_left == 0 {
                    return Ok(None);
                }
                // Re-convert the last image; it is encoded as an ordinary (tiny) P-frame.
                match self.capture.capture(0, true)? {
                    Captured::Frame(nv12) => {
                        self.idle_repeats_left -= 1;
                        self.encoder.encode(&nv12, now_us(), false)
                    }
                    Captured::Unchanged => Ok(None),
                }
            }
        }
    }
}
