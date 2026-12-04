use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

use windows::{
    Win32::{
        Foundation::{HWND, POINT, RECT, WPARAM},
        Graphics::{DirectManipulation::*, Gdi::ScreenToClient},
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::{Input::Pointer::GetPointerType, WindowsAndMessaging::*},
    },
    core::{Ref, Result, implement},
};

use crate::{
    Modifiers, NativeScrollStatus, NativeScrollTracker, Pixels, PlatformInput, Point, ScrollDelta,
    ScrollWheelEvent, TouchPhase, WindowsWindowInner, point, px,
};

pub(super) const TOUCHPAD_TIMER_ID: usize = 2;

// A virtual native viewport supplies Windows' own touchpad acceleration and
// inertia. It does not own application content or apply a second animation.
pub(super) struct Touchpad {
    hwnd: HWND,
    manager: IDirectManipulationManager,
    update_manager: IDirectManipulationUpdateManager,
    viewport: IDirectManipulationViewport,
    content: IDirectManipulationContent,
    status_cookie: u32,
    pending_status: Arc<AtomicU8>,
    contact: Option<u32>,
    position: Point<Pixels>,
    modifiers: Modifiers,
    motion: NativeScrollTracker,
    scale_factor: f32,
    active: bool,
}

impl Touchpad {
    pub(super) fn new(hwnd: HWND) -> Result<Self> {
        // OLE/COM is already initialized by WindowsPlatform on this UI thread.
        unsafe {
            let manager: IDirectManipulationManager =
                CoCreateInstance(&DirectManipulationManager, None, CLSCTX_INPROC_SERVER)?;
            let update_manager: IDirectManipulationUpdateManager = manager.GetUpdateManager()?;
            let viewport: IDirectManipulationViewport = manager.CreateViewport(None, hwnd)?;
            viewport.SetViewportOptions(
                DIRECTMANIPULATION_VIEWPORT_OPTIONS_MANUALUPDATE
                    | DIRECTMANIPULATION_VIEWPORT_OPTIONS_EXPLICITHITTEST
                    | DIRECTMANIPULATION_VIEWPORT_OPTIONS_DISABLEPIXELSNAPPING,
            )?;
            viewport.ActivateConfiguration(
                DIRECTMANIPULATION_CONFIGURATION_INTERACTION
                    | DIRECTMANIPULATION_CONFIGURATION_TRANSLATION_X
                    | DIRECTMANIPULATION_CONFIGURATION_TRANSLATION_Y
                    | DIRECTMANIPULATION_CONFIGURATION_TRANSLATION_INERTIA,
            )?;
            let content: IDirectManipulationContent = viewport.GetPrimaryContent()?;
            let pending_status = Arc::new(AtomicU8::new(0));
            let handler: IDirectManipulationViewportEventHandler = ViewportStatusSink {
                pending_status: pending_status.clone(),
            }
            .into();
            let status_cookie = viewport.AddEventHandler(Some(hwnd), &handler)?;
            let mut bounds = RECT::default();
            GetClientRect(hwnd, &mut bounds)?;
            bounds.right = bounds.right.max(1);
            bounds.bottom = bounds.bottom.max(1);
            viewport.SetViewportRect(&bounds)?;
            manager.Activate(hwnd)?;
            // Enable input before the first hit-test, not only after SetContact.
            viewport.Enable()?;
            update_manager.Update(None)?;
            Ok(Self {
                hwnd,
                manager,
                update_manager,
                viewport,
                content,
                status_cookie,
                pending_status,
                contact: None,
                position: Point::default(),
                modifiers: Modifiers::default(),
                motion: NativeScrollTracker::default(),
                scale_factor: 1.0,
                active: false,
            })
        }
    }

    fn accept(&mut self, pointer_id: u32, scale_factor: f32) -> Result<()> {
        self.stop();
        unsafe {
            let mut bounds = RECT::default();
            GetClientRect(self.hwnd, &mut bounds)?;
            if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
                return Err(windows::core::Error::from_win32());
            }
            self.viewport.SetViewportRect(&bounds)?;
            // Application scroll limits are enforced by its actual viewport.
            // Keep the native virtual content far from its own pan boundaries.
            self.content.SetContentRect(&RECT {
                left: -1_000_000,
                top: -1_000_000,
                right: 1_000_000,
                bottom: 1_000_000,
            })?;
            self.viewport
                .ZoomToRect(0.0, 0.0, bounds.right as f32, bounds.bottom as f32, false)?;
            self.viewport.Enable()?;
            let mut cursor = POINT::default();
            GetCursorPos(&mut cursor)?;
            ScreenToClient(self.hwnd, &mut cursor).ok()?;
            let mut transform = [0.0; 6];
            self.content.GetContentTransform(&mut transform)?;
            self.motion.reset([transform[4], transform[5]]);
            self.scale_factor = scale_factor;
            self.position = point(
                px(cursor.x as f32 / scale_factor),
                px(cursor.y as f32 / scale_factor),
            );
            self.modifiers = super::current_modifiers();
            self.pending_status.store(0, Ordering::Relaxed);
            self.viewport.SetContact(pointer_id)?;
            self.contact = Some(pointer_id);
            self.active = true;
            if SetTimer(Some(self.hwnd), TOUCHPAD_TIMER_ID, USER_TIMER_MINIMUM, None) == 0 {
                self.stop();
                return Err(windows::core::Error::from_win32());
            }
        }
        Ok(())
    }

    fn event(
        &self,
        delta: [f32; 2],
        touch_phase: TouchPhase,
        is_momentum: bool,
    ) -> ScrollWheelEvent {
        ScrollWheelEvent {
            // Preserve gesture ownership even if the pointer moves elsewhere.
            position: self.position,
            delta: ScrollDelta::Pixels(point(
                px(delta[0] / self.scale_factor),
                px(delta[1] / self.scale_factor),
            )),
            modifiers: self.modifiers,
            touch_phase,
            is_momentum,
        }
    }

    fn update(&mut self) -> Result<Vec<ScrollWheelEvent>> {
        if !self.active {
            return Ok(Vec::new());
        }
        unsafe {
            self.update_manager.Update(None)?;
            let status = self.viewport.GetStatus()?;
            let mut transform = [0.0; 6];
            self.content.GetContentTransform(&mut transform)?;
            let status = match status {
                DIRECTMANIPULATION_RUNNING => NativeScrollStatus::Direct,
                DIRECTMANIPULATION_INERTIA => NativeScrollStatus::Coasting,
                DIRECTMANIPULATION_READY
                | DIRECTMANIPULATION_ENABLED
                | DIRECTMANIPULATION_BUILDING => NativeScrollStatus::Idle,
                _ => NativeScrollStatus::Stopped,
            };
            // The status callback preserves RUNNING/INERTIA transitions even
            // when a short manipulation reaches READY within this one update.
            match self.pending_status.swap(0, Ordering::Relaxed) {
                1 => self.motion.observe_status(NativeScrollStatus::Direct),
                2 => self.motion.observe_status(NativeScrollStatus::Coasting),
                _ => {}
            }
            let (delta, finished) = self.motion.sample([transform[4], transform[5]], status);
            let mut events = Vec::new();
            if let Some(delta) = delta {
                events.push(self.event(delta.delta, delta.touch_phase, delta.is_momentum));
            }
            if finished {
                if self.motion.has_started() {
                    events.push(self.event([0.0; 2], TouchPhase::Ended, false));
                }
                self.stop();
            }
            Ok(events)
        }
    }

    fn stop(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TOUCHPAD_TIMER_ID);
            let _ = self.viewport.Stop();
            let _ = self.viewport.ReleaseAllContacts();
        }
        self.pending_status.store(0, Ordering::Relaxed);
        self.contact = None;
        self.active = false;
        self.motion = NativeScrollTracker::default();
    }
}

// The native callback may run during Update. Record only the latest non-idle
// motion kind: an idle transition must not erase a short, already ended pan.
// This sink never calls application code, borrows a window, or waits on a lock.
#[implement(IDirectManipulationViewportEventHandler)]
struct ViewportStatusSink {
    pending_status: Arc<AtomicU8>,
}

#[allow(non_snake_case)]
impl IDirectManipulationViewportEventHandler_Impl for ViewportStatusSink_Impl {
    fn OnViewportStatusChanged(
        &self,
        _viewport: Ref<'_, IDirectManipulationViewport>,
        current: DIRECTMANIPULATION_STATUS,
        _previous: DIRECTMANIPULATION_STATUS,
    ) -> Result<()> {
        match current {
            DIRECTMANIPULATION_RUNNING => self.pending_status.store(1, Ordering::Relaxed),
            DIRECTMANIPULATION_INERTIA => self.pending_status.store(2, Ordering::Relaxed),
            _ => {}
        }
        Ok(())
    }

    fn OnViewportUpdated(&self, _viewport: Ref<'_, IDirectManipulationViewport>) -> Result<()> {
        Ok(())
    }

    fn OnContentUpdated(
        &self,
        _viewport: Ref<'_, IDirectManipulationViewport>,
        _content: Ref<'_, IDirectManipulationContent>,
    ) -> Result<()> {
        Ok(())
    }
}

impl Drop for Touchpad {
    fn drop(&mut self) {
        self.stop();
        unsafe {
            let _ = self.viewport.RemoveEventHandler(self.status_cookie);
            let _ = self.viewport.Abandon();
            let _ = self.manager.Deactivate(self.hwnd);
        }
    }
}

impl WindowsWindowInner {
    pub(super) fn handle_touchpad_hit_test(&self, _hwnd: HWND, wparam: WPARAM) -> Option<isize> {
        let pointer_id = (wparam.0 & 0xffff) as u32;
        let mut pointer_type = POINTER_INPUT_TYPE::default();
        if unsafe { GetPointerType(pointer_id, &mut pointer_type) }.is_err()
            || pointer_type != PT_TOUCHPAD
        {
            return None;
        }
        let scale_factor = self.state.borrow().scale_factor;
        let mut touchpad = self.touchpad.borrow_mut();
        let touchpad = touchpad.as_mut()?;
        match touchpad.accept(pointer_id, scale_factor) {
            // Only accepted touchpad contacts are consumed. Discrete wheel input
            // and failures keep the existing DefWindowProc/WM_MOUSEWHEEL route.
            Ok(()) => Some(0),
            Err(error) => {
                touchpad.stop();
                log::warn!("Unable to accept native touchpad gesture: {error}");
                None
            }
        }
    }

    pub(super) fn handle_touchpad_pointer_up(&self, wparam: WPARAM) -> Option<isize> {
        let pointer_id = (wparam.0 & 0xffff) as u32;
        if self.touchpad.borrow().as_ref()?.contact != Some(pointer_id) {
            return None;
        }
        // A whole short gesture can occur before the first timer tick. Flush
        // both its transform and status callbacks before deciding it did not move.
        self.update_touchpad();
        let mut touchpad = self.touchpad.borrow_mut();
        let touchpad = touchpad.as_mut()?;
        if touchpad.contact == Some(pointer_id) && !touchpad.motion.has_motion() {
            // Unrecognized gestures have no native inertia to drain.
            touchpad.stop();
        }
        None
    }

    pub(super) fn interrupt_touchpad(&self) {
        if let Some(touchpad) = self.touchpad.borrow_mut().as_mut() {
            touchpad.stop();
        }
    }

    pub(super) fn update_touchpad(&self) {
        let events = {
            let mut touchpad = self.touchpad.borrow_mut();
            let Some(touchpad) = touchpad.as_mut() else {
                return;
            };
            match touchpad.update() {
                Ok(events) => events,
                Err(error) => {
                    touchpad.stop();
                    log::warn!("Unable to update native touchpad gesture: {error}");
                    return;
                }
            }
        };
        for event in events {
            let Some(mut callback) = self.state.borrow_mut().callbacks.input.take() else {
                self.interrupt_touchpad();
                return;
            };
            callback(PlatformInput::ScrollWheel(event));
            self.state.borrow_mut().callbacks.input = Some(callback);
        }
    }
}
