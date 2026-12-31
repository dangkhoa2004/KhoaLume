//! Keep WS_MAXIMIZE and the native restore rectangle. All coordinates are physical pixels.
use super::*;

#[derive(Clone, Copy)]
struct Placement {
    original: RECT,
    outer: RECT,
    visible: RECT,
    radius: i32,
    previous_clip: Option<RECT>,
}

struct SavedRegion(HRGN);

impl Drop for SavedRegion {
    fn drop(&mut self) {
        // SAFETY: This region remains locally owned until transferred to Windows.
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

fn save_region(hwnd: HWND) -> Option<SavedRegion> {
    // SAFETY: GetWindowRgn copies into our newly allocated region.
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        if region.is_invalid() {
            return None;
        }
        let saved = SavedRegion(region);
        (GetWindowRgn(hwnd, region).0 != 0).then_some(saved)
    }
}

fn near_work_area(r: RECT, work: RECT, scale: f32) -> bool {
    let tolerance = (24. * scale).round() as i32;
    [
        r.left - work.left,
        r.top - work.top,
        r.right - work.right,
        r.bottom - work.bottom,
    ]
    .iter()
    .all(|d| d.abs() <= tolerance)
}

pub(super) fn eligible(style: u32) -> bool {
    style & WS_CHILD.0 == 0
        && (style & WS_CAPTION.0 == WS_CAPTION.0 || style & (WS_THICKFRAME.0 | WS_MAXIMIZEBOX.0) != 0)
}

fn plan(original: RECT, work: RECT, scale: f32) -> Option<Placement> {
    let px = |v: f32| (v * scale).round() as i32;
    // Accept the invisible frame Windows adds outside the work area, but not custom layouts.
    let margins = [
        work.left - original.left,
        work.top - original.top,
        original.right - work.right,
        original.bottom - work.bottom,
    ];
    if margins.iter().any(|v| !(-px(24.)..=px(24.)).contains(v))
        || work.right - work.left < px(400.)
        || work.bottom - work.top < px(280.)
    {
        return None;
    }
    let inset = |r: RECT| RECT {
        left: r.left + px(10.),
        top: r.top + px(6.),
        right: r.right - px(10.),
        bottom: r.bottom - px(10.),
    };
    Some(Placement {
        original,
        outer: RECT {
            left: work.left + px(10.) - px(8.),
            top: work.top + px(6.) - px(8.),
            right: work.right - px(10.) + px(8.),
            bottom: work.bottom - px(10.) + px(8.),
        },
        visible: inset(work),
        radius: px(18.),
        previous_clip: None,
    })
}

fn bounds(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    // SAFETY: The output is a writable RECT.
    unsafe { GetWindowRect(hwnd, &mut r) }.ok()?;
    Some(r)
}

fn position(hwnd: HWND, r: RECT) -> bool {
    // SAFETY: Preserve focus, stacking order, and the normal placement maintained by Windows.
    unsafe {
        SetWindowPos(
            hwnd,
            None,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            // Chromium resets the proposed rectangle to the entire work area in WM_WINDOWPOSCHANGING.
            // WM_WINDOWPOSCHANGED still delivers the final size so the client can relayout.
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING,
        )
        .is_ok()
    }
}

impl Placement {
    fn installed(self, hwnd: HWND) -> bool {
        // SAFETY: Both regions are temporary GDI objects owned by this function.
        unsafe {
            let current = CreateRectRgn(0, 0, 0, 0);
            let ours = self.region();
            let matches = !current.is_invalid()
                && !ours.is_invalid()
                && GetWindowRgn(hwnd, current).0 != 0
                && EqualRgn(current, ours).as_bool();
            let _ = DeleteObject(current.into());
            let _ = DeleteObject(ours.into());
            matches
        }
    }

    fn install(self, hwnd: HWND) -> bool {
        let region = self.region();
        // SAFETY: Windows takes ownership only when SetWindowRgn succeeds.
        unsafe {
            if !region.is_invalid() && SetWindowRgn(hwnd, Some(region), true) != 0 {
                return true;
            }
            let _ = DeleteObject(region.into());
        }
        false
    }

    fn region(self) -> HRGN {
        let (v, o, d) = (self.visible, self.outer, self.radius * 2);
        // SAFETY: Coordinates are relative to the outer window. Right and bottom are exclusive.
        unsafe {
            CreateRoundRectRgn(
                v.left - o.left,
                v.top - o.top,
                v.right - o.left + 1,
                v.bottom - o.top + 1,
                d,
                d,
            )
        }
    }

    fn clear(self, hwnd: HWND, saved: &mut Option<SavedRegion>) {
        // SAFETY: Only clear a region matching the one we installed. Both comparison regions are local.
        unsafe {
            let current = CreateRectRgn(0, 0, 0, 0);
            let ours = self.region();
            if !current.is_invalid()
                && !ours.is_invalid()
                && GetWindowRgn(hwnd, current).0 != 0
                && EqualRgn(current, ours).as_bool()
            {
                let same_size = bounds(hwnd) == Some(self.outer);
                let old = if let Some(region) = saved.take().filter(|_| same_size) {
                    let raw = region.0;
                    std::mem::forget(region);
                    Some(raw)
                } else {
                    self.previous_clip
                        .filter(|_| IsZoomed(hwnd).as_bool() && bounds(hwnd) == Some(self.outer))
                        .map(|r| CreateRectRgn(r.left, r.top, r.right, r.bottom))
                };
                if SetWindowRgn(hwnd, old, true) == 0
                    && let Some(region) = old
                {
                    let _ = DeleteObject(region.into());
                }
            }
            let _ = DeleteObject(current.into());
            let _ = DeleteObject(ours.into());
        }
    }
}

#[derive(Default)]
pub(super) struct Layout {
    previous_corner: Option<i32>,
    active: Option<Placement>,
    rejected: Option<RECT>,
    last_move: Option<std::time::Instant>,
    saved_region: Option<SavedRegion>,
}

impl Layout {
    pub(super) fn active(&self) -> bool {
        self.active.is_some()
    }
    fn corner(hwnd: HWND, value: i32) -> bool {
        // SAFETY: DWM copies this 32-bit preference during the call.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const value).cast(),
                size_of::<i32>() as u32,
            )
            .is_ok()
        }
    }

    fn native_corners(&mut self, hwnd: HWND, enable: bool) {
        if enable && self.previous_corner.is_none() {
            if let Some(old) = attribute::<i32>(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE)
                && old != DWMWCP_ROUND.0
                && Self::corner(hwnd, DWMWCP_ROUND.0)
            {
                self.previous_corner = Some(old);
            }
        } else if !enable
            && let Some(old) = self.previous_corner.take()
            && attribute::<i32>(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE) == Some(DWMWCP_ROUND.0)
        {
            Self::corner(hwnd, old);
        }
    }

    pub(super) fn restore(&mut self, hwnd: HWND) {
        self.native_corners(hwnd, false);
        self.restore_bounds(hwnd);
    }

    fn restore_bounds(&mut self, hwnd: HWND) {
        if let Some(p) = self.active.take() {
            p.clear(hwnd, &mut self.saved_region);
            // SAFETY: Query only, never resize a restored or minimized window.
            if !unsafe { IsIconic(hwnd).as_bool() } && bounds(hwnd) == Some(p.outer) && p.original != p.outer {
                position(hwnd, p.original);
            }
        }
    }

    pub(super) fn update(&mut self, hwnd: HWND, zoomed: bool, scale: f32) -> Option<(RECT, i32)> {
        let bits = style(hwnd, GWL_STYLE) as u32;
        let caption = eligible(bits);
        // Keep DWM shadows and resize handles on normal windows.
        self.native_corners(hwnd, caption && !zoomed);
        if !caption {
            self.rejected = None;
            self.last_move = None;
            self.restore_bounds(hwnd);
            return None;
        }
        let original = bounds(hwnd)?;
        if self.rejected == Some(original) && self.last_move.is_some_and(|at| at.elapsed().as_secs() < 5) {
            return None;
        }
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: Read monitor geometry for the target and avoid synchronous calls to hung apps.
        unsafe {
            if IsHungAppWindow(hwnd).as_bool()
                || !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut monitor).as_bool()
            {
                return None;
            }
        }
        let work = monitor.rcWork;
        // Chromium and other custom frames sometimes fill the work area without
        // setting WS_MAXIMIZE. Recognize that geometry on the target monitor.
        let zoomed = zoomed || (bits & WS_MAXIMIZEBOX.0 != 0 && near_work_area(original, work, scale));
        if !zoomed {
            self.rejected = None;
            self.last_move = None;
            self.restore_bounds(hwnd);
            return None;
        }
        if let Some(p) = self.active {
            if original == p.outer {
                if plan(work, work, scale).is_some_and(|next| next.visible == p.visible) {
                    // Chromium may replace the region after a DPI or compositor change.
                    if !p.installed(hwnd) {
                        if p.install(hwnd) {
                            let _ = position(hwnd, p.outer);
                        }
                        if bounds(hwnd) != Some(p.outer) || !p.installed(hwnd) {
                            return None;
                        }
                    }
                    return Some((p.visible, p.radius));
                }
                self.restore(hwnd);
                return None;
            }
            self.active = None;
            p.clear(hwnd, &mut self.saved_region);
            // Some applications immediately force their own geometry. Do not fight them.
            if original == p.original && self.last_move.is_some_and(|at| at.elapsed().as_millis() < 350) {
                self.rejected = Some(original);
                return None;
            }
        }
        // Leave genuine borderless fullscreen alone. Maximized Chromium windows
        // can report the monitor rectangle even when the taskbar occupies it.
        let monitor_sized = original == monitor.rcMonitor;
        if monitor_sized && bits & (WS_CAPTION.0 | WS_MAXIMIZEBOX.0) == 0 {
            return None;
        }
        let mut existing = RECT::default();
        // SAFETY: Read the app's own clip. Preserve complex and partial regions.
        let kind = unsafe { GetWindowRgnBox(hwnd, &mut existing) };
        let p = if kind.0 == 0 {
            if monitor_sized {
                let mut layout = plan(work, work, scale)?;
                layout.original = original;
                layout
            } else {
                plan(original, work, scale)?
            }
        } else if kind == SIMPLEREGION {
            // Some frameless apps occupy the monitor but clip their client to rcWork.
            let left = original.left + existing.left;
            let top = original.top + existing.top;
            let right = original.left + existing.right;
            let bottom = original.top + existing.bottom;
            let tolerance = (16. * scale).round() as i32;
            if [
                left - work.left,
                top - work.top,
                right - work.right,
                bottom - work.bottom,
            ]
            .iter()
            .any(|d| d.abs() > tolerance)
            {
                return None;
            }
            let mut layout = plan(original, work, scale).unwrap_or(plan(work, work, scale)?);
            layout.original = original;
            layout.previous_clip = Some(existing);
            layout
        } else if kind == COMPLEXREGION && near_work_area(original, work, scale) {
            let mut layout = plan(original, work, scale)?;
            layout.previous_clip = None;
            layout
        } else {
            return None;
        };
        // Never change the placement of a normal window that was restored during the query.
        // SAFETY: IsZoomed reads the state of this top-level window.
        if bounds(hwnd) != Some(original) {
            return None;
        }
        self.rejected = Some(original);
        self.last_move = Some(std::time::Instant::now());
        // Apply the clip first. Electron can revert the size on the frame-change notification
        // generated by SetWindowRgn, so the last operation must be the actual resize.
        self.saved_region = save_region(hwnd);
        if !p.install(hwnd) {
            self.saved_region = None;
            return None;
        }
        if !position(hwnd, p.outer) || bounds(hwnd) != Some(p.outer) {
            p.clear(hwnd, &mut self.saved_region);
            // SAFETY: Do not override a user restore/minimize in progress.
            if unsafe { IsZoomed(hwnd).as_bool() && !IsIconic(hwnd).as_bool() } {
                position(hwnd, original);
            }
            return None;
        }
        self.active = Some(p);
        self.last_move = Some(std::time::Instant::now());
        self.rejected = None;
        Some((p.visible, p.radius))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_title_bars_do_not_need_a_system_menu() {
        assert!(eligible(0x15c70000));
        assert!(eligible(0x15070000));
        assert!(eligible(WS_OVERLAPPEDWINDOW.0));
        assert!(!eligible(WS_POPUP.0));
        assert!(!eligible(WS_CHILD.0 | WS_CAPTION.0));
    }
    #[test]
    #[ignore = "creates a temporary native test window"]
    fn native_maximize_and_restore() {
        // SAFETY: This test owns the window for its entire lifetime.
        unsafe {
            for style in [
                WS_OVERLAPPEDWINDOW,
                WS_OVERLAPPEDWINDOW & !WS_SYSMENU,
                WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX,
            ] {
                let h = CreateWindowExW(
                    WS_EX_NOACTIVATE,
                    w!("Static"),
                    w!("KhoaLume layout test"),
                    style | WS_MAXIMIZE | WS_VISIBLE,
                    150,
                    140,
                    640,
                    480,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();
                let mut layout = Layout::default();
                let original = bounds(h).unwrap();
                let scale = GetDpiForWindow(h) as f32 / 96.;
                let clipped = !style.contains(WS_CAPTION);
                if clipped {
                    let full = CreateRectRgn(0, 0, original.right - original.left, original.bottom - original.top);
                    assert_ne!(SetWindowRgn(h, Some(full), true), 0);
                }
                let first = layout.update(h, IsZoomed(h).as_bool(), scale);
                let second = layout.update(h, IsZoomed(h).as_bool(), scale);
                let mut r = RECT::default();
                let rounded = GetWindowRgnBox(h, &mut r).0;
                layout.restore(h);
                let restored = bounds(h);
                let cleared = GetWindowRgnBox(h, &mut r).0;
                let _ = DestroyWindow(h);
                assert!(first.is_some(), "{original:?}");
                assert_eq!(first, second);
                assert_eq!(rounded, COMPLEXREGION.0);
                assert_eq!(restored, Some(original));
                assert_eq!(cleared, if clipped { SIMPLEREGION.0 } else { 0 });
            }
        }
    }
    #[test]
    fn floating_maximize_tracks_each_work_area() {
        for x in [0, -1920] {
            let work = RECT {
                left: x,
                top: 60,
                right: x + 1920,
                bottom: 1080,
            };
            let native = RECT {
                left: x - 8,
                top: 52,
                right: x + 1928,
                bottom: 1088,
            };
            let p = plan(native, work, 1.).unwrap();
            assert_eq!(
                p.visible,
                RECT {
                    left: x + 10,
                    top: 66,
                    right: x + 1910,
                    bottom: 1070
                }
            );
            assert_eq!(p.radius, 18);
            assert!(plan(RECT { top: 0, ..native }, work, 1.).is_none());
            assert_eq!(plan(p.outer, work, 1.).unwrap().outer, p.outer);
            assert!(near_work_area(p.outer, work, 1.));
            assert_eq!(plan(native, work, 1.5).unwrap().radius, 27);
        }
    }
}
