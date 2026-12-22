//! The notification bubbles' Wayland side: the layer surface, its buffers, the pointer and the expiry
//! timer.
//!
//! Never:
//! - keep a surface or a pool while no bubble shows, or the timer armed except while a live bubble
//!   has a finite expiry;
//! - take the keyboard (the surface asks for none);
//! - start a thread or run a command (a guardrail, `the_tray_spawns_no_thread`, covers this file): a
//!   click goes through `notify_act`, which tells the notification server;
//! - panic (a guardrail, `the_notification_server_has_no_panicking_path`, covers this file).
//!
//! See: docs/features/notifications.md, and
//! docs/decisions.md ("The bubbles are an Overlay surface, opened again once per stack",
//! "The bubbles move to the focused output only when the stack changes", "A bubble's timeout starts
//! when it first shows").

use crate::actions::{self, Button};
use crate::compositor::CompositorState as CompositorFeed;
use crate::deadline::DeadlineTimer;
use crate::features::notify::BubbleCtx;
use crate::features::notify::CloseReason;
use crate::features::notify::bubbles::{self, Activation, BubbleBox, DEFAULT_ACTION};
use crate::features::notify::{NoticeOwner, NotifyService};
use crate::log::write as log;
use crate::session_bus::notifications::Notifications;
use crate::state::Feed;
use crate::wayland::{App, pick_buffer};
use alpheus_paint::overlay::{Redraw, plan_configure, plan_redraw};
use smithay_client_toolkit::output::OutputState;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::client::Connection;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_surface};
use smithay_client_toolkit::seat::pointer::{CursorIcon, PointerEvent, PointerEventKind};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use std::time::Instant;

const NAMESPACE: &str = "alpheus-bubbles";

/// Everything the shown bubbles hold; dropped whole with the last one.
pub struct OpenBubbles {
    layer: LayerSurface,
    /// Its own pool: dropped with the last bubble (a SlotPool never shrinks).
    pool: SlotPool,
    buffers: Vec<(Buffer, u32, u32)>,
    /// What is shown, top to bottom (newest first), and each bubble's (top, height), logical px.
    stack: Vec<BubbleBox>,
    spans: Vec<(u32, u32)>,
    /// Logical size asked, or imposed by a configure.
    size: (u32, u32),
    /// Some: the focused output, found by name; None: the compositor's choice.
    output: Option<wl_output::WlOutput>,
    output_name: Option<String>,
    scale: i32,
    configured: bool,
    /// The stack last committed: an unchanged one is not repainted.
    last: Option<Vec<BubbleBox>>,
}

/// The bubbles' state, one field of `App`: the surface while a bubble shows, the expiry timer and
/// what the compositor closing the surface left behind.
pub(crate) struct BubbleSurface {
    /// The notification bubbles while at least one shows; None at rest.
    pub(crate) open: Option<OpenBubbles>,
    /// The earliest finite expiry of a live bubble, shown or hidden by do-not-disturb:
    /// armed only while there is one.
    pub(crate) timer: DeadlineTimer,
    /// What the compositor closing the bubbles' surface left behind: opened again once per stack.
    pub(crate) closes: Closes,
    /// The door a notice goes through, and the one sync of a pass (`service`).
    service: NotifyService,
}

impl BubbleSurface {
    /// The notification service, kept beside the bubbles it syncs.
    pub(crate) fn service(&mut self) -> &mut NotifyService {
        &mut self.service
    }

    /// Nothing shown, nothing armed. Written out (not derived) so the guardrail that lists every
    /// timer still counts this one.
    pub(crate) fn new() -> BubbleSurface {
        BubbleSurface { open: None, timer: DeadlineTimer::new(), closes: Closes::default(), service: NotifyService::new() }
    }
}

/// The stack's (id, revision) pairs: what a compositor `closed` is remembered by. A replaced
/// notification has a new revision, so it counts as another stack.
fn keys(stack: &[BubbleBox]) -> Vec<(u32, u32)> {
    stack.iter().map(|b| (b.id, b.revision)).collect()
}

/// What the compositor closing the bubbles' surface leaves behind.
///
/// The surface is opened again once per stack; closed again for that same stack, it stays closed
/// until the stack changes. Never a create/close loop. A close followed, in the same dispatch batch,
/// by an output going is that output's loss (an unplug), not the compositor's choice: it reopens
/// without spending the stack's one reopen.
#[derive(Debug, Default)]
pub(crate) struct Closes {
    reopened: Option<Vec<(u32, u32)>>,
    held: Option<Vec<(u32, u32)>>,
    /// A close waiting for the batch's end: the stack it showed, and whether an output went since.
    pending: Option<(Vec<(u32, u32)>, bool)>,
}

impl Closes {
    /// The compositor closed the surface while `keys` showed: decided by `settle` once the batch is
    /// over (an output may go in it).
    pub(crate) fn closed(&mut self, keys: Vec<(u32, u32)>) {
        self.pending = Some((keys, false));
    }

    /// An output went in this batch: a pending close was its loss.
    pub(crate) fn output_lost(&mut self) {
        if let Some((_, lost)) = self.pending.as_mut() {
            *lost = true;
        }
    }

    /// The pending close decided: Some(true), open it again (an output's loss, or the first close
    /// for this stack); Some(false), leave it closed; None, no close pending.
    pub(crate) fn settle(&mut self) -> Option<bool> {
        let (keys, lost) = self.pending.take()?;
        if lost {
            return Some(true);
        }
        if self.reopened.as_ref() == Some(&keys) {
            self.held = Some(keys);
            Some(false)
        } else {
            self.reopened = Some(keys);
            Some(true)
        }
    }

    /// Whether a surface may be created for `keys`: never for the stack the compositor closed twice.
    pub(crate) fn may_open(&mut self, keys: &[(u32, u32)]) -> bool {
        if self.held.as_deref() == Some(keys) {
            return false;
        }
        self.held = None;
        true
    }
}

impl App {
    /// A change on the bar's side (a click, an expiry, do-not-disturb, Clear all), through the
    /// service: the bubbles and the panel follow in the pass's one sync (`notify_refresh`).
    pub(crate) fn notify_act(&mut self, f: impl FnOnce(&mut Notifications)) {
        self.bubbles.service().act(&mut self.bus, f);
    }

    /// A left click on bubble (`id`, `revision`), or Enter on a live entry in the panel: the `default`
    /// action (`Center::invoke` emits `Invoked`, then closes a non-resident notification itself,
    /// `Closed(id, 2)`); without one, dismissed. A late click on a replaced or closed notification
    /// does nothing. The bubbles and the panel follow in the pass's one sync (`notify_refresh`).
    pub(crate) fn notify_activate(&mut self, id: u32, revision: u32) {
        let now = Instant::now();
        let mut invoked = false;
        let mut tab = None;
        let open_tab = self.bar.config.actions.open_tab.clone();
        // Read before the click: invoking a peer's `default` action removes its entry.
        let own = self.notifications().is_some_and(|n| n.center().is_own(id));
        let owner = self.bubbles.service().clicked(id, own);
        self.notify_act(|n| {
            let what = bubbles::activation(bubbles::find(n.center(), id), revision);
            invoked = what.invokes();
            // Read before the click: invoking closes the notice, and its tag with it.
            tab = bubbles::click_action(n.center(), id, revision, &open_tab);
            n.act(|c| match what {
                Activation::Invoke { .. } => c.invoke(id, revision, DEFAULT_ACTION, now),
                Activation::Dismiss => c.close(id, CloseReason::Dismissed, now),
                Activation::Stale => Vec::new(),
            });
        });
        // The owner's answer: the shutdown's warning by any click (its Cancel), the portal's page
        // only when the click ran the `default` action.
        match owner.map(|c| (c.owner(), c.id(), c.own())) {
            Some((NoticeOwner::Timer, id, own)) if self.timer.warning_clicked(id, own) => self.shutdown_notice_clicked(),
            Some((NoticeOwner::Portal, id, _)) if invoked => self.portal.clicked(id, &*self.exec),
            Some(_) | None => {}
        }
        // Only when the click ran the bubble's `default` action: a late click on a replaced or
        // closed notification does nothing.
        if invoked {
            self.run_action(tab);
        }
    }

    /// A right click on a bubble: dismissed (reason 2), nothing run.
    pub(crate) fn notify_dismiss(&mut self, id: u32) {
        let now = Instant::now();
        self.notify_act(|n| n.act(|c| c.close(id, CloseReason::Dismissed, now)));
    }

    /// After anything that may change the bubbles (a host's output flagged them, a click, an expiry,
    /// the panel): the stack rebuilt; the surface created with the first bubble, redrawn when the stack
    /// changed (moved to the focused output if that changed meanwhile), dropped with the last; then the
    /// expiry timer follows.
    pub(crate) fn bubbles_sync(&mut self) {
        let stack = stack_of(self.notifications(), self.bar.config.notifications.width);
        if stack.is_empty() {
            self.bubbles.drop_surface("empty");
        } else {
            let changed = self.bubbles.open.as_ref().is_some_and(|o| o.stack != stack);
            let on = self.bubbles.open.as_ref().and_then(|o| o.output_name.clone());
            let (_, focused) = focused_output(&self.bar.compositor, &self.outputs);
            if self.bubbles.open.is_some() && bubbles::moves(changed, focused.as_deref(), on.as_deref()) {
                self.bubbles.drop_surface("focus moved");
            }
            if self.bubbles.open.is_some() {
                let (bubbles, mut ctx) = BubbleCtx::split(self);
                bubbles.update(stack, &mut ctx);
            } else if self.bubbles.closes.may_open(&keys(&stack)) {
                self.bubbles_create(stack);
            }
        }
        self.bubble_timer_sync();
    }

    fn bubbles_create(&mut self, stack: Vec<BubbleBox>) {
        let (output, output_name) = focused_output(&self.bar.compositor, &self.outputs);
        let scale = bubbles::start_scale(output.as_ref().and_then(|o| self.outputs.info(o)).map(|i| i.scale_factor));
        let (spans, size) = BubbleCtx::split(self).1.layout(&stack, scale);
        let k = scale as usize;
        let bytes = (size.0 as usize * k) * (size.1 as usize * k) * 4;
        let pool = match SlotPool::new((2 * bytes).max(4096), &self.shm) {
            Ok(p) => p,
            Err(e) => {
                log(&format!("bubbles: no shared buffer ({word}), not shown", word = crate::log::error_word(&e)));
                return;
            }
        };
        let surface = self.compositor.create_surface(&self.qh);
        let layer = self.layers.create_layer_surface(&self.qh, surface, Layer::Overlay, Some(NAMESPACE), output.as_ref());
        // Top only: no left or right anchor centres it; zone 0 keeps it below the bar's zone.
        layer.set_anchor(Anchor::TOP);
        layer.set_margin(bubbles::GAP as i32, 0, 0, 0);
        layer.set_exclusive_zone(0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(size.0, size.1);
        BubbleCtx::split(self).1.input_region(&layer, &spans, size.0);
        layer.commit();
        let place = output_name.as_deref().unwrap_or("the compositor's choice of output");
        log(&format!("bubbles surface on {place}"));
        self.bubbles.open = Some(OpenBubbles {
            layer,
            pool,
            buffers: Vec::new(),
            stack,
            spans,
            size,
            output,
            output_name,
            scale,
            configured: false,
            last: None,
        });
    }

    /// Pointer events on the bubbles; false: not ours. Left: `notify_activate`; right: dismissed.
    pub(crate) fn bubbles_pointer(&mut self, conn: &Connection, ev: &PointerEvent) -> bool {
        if !self.bubbles.owns(&ev.surface) {
            return false;
        }
        match &ev.kind {
            PointerEventKind::Enter { .. } => {
                if let Some(p) = &self.pointer {
                    let _ = p.set_cursor(conn, CursorIcon::Default);
                }
            }
            PointerEventKind::Press { button, .. } => match (self.bubbles.under(ev.position.1), actions::button(*button)) {
                (Some((id, revision)), Some(Button::Left)) => self.notify_activate(id, revision),
                (Some((id, _)), Some(Button::Right)) => self.notify_dismiss(id),
                _ => {}
            },
            _ => {}
        }
        true
    }

    /// The expiry timer follows the earliest finite expiry of a live bubble, shown or hidden by
    /// do-not-disturb: a hidden one still closes on time, and never
    /// shows up later past its time. None while nothing expires (sticky critical bubbles, no bubble,
    /// the name not held).
    pub(crate) fn bubble_timer_sync(&mut self) {
        let deadline = self.bus.notifications().filter(|n| n.held()).and_then(|n| n.center().next_expiry());
        self.bubbles.timer.sync_opt(self.loop_handle.as_ref(), deadline, App::bubble_expire);
    }

    /// The timer fired (calloop callback; its source is dropped). Expired at the real time, never
    /// before the deadline it was armed for: a bubble due at that instant always goes, so the timer
    /// never re-arms on the same deadline.
    pub(crate) fn bubble_expire(app: &mut App, deadline: Instant) {
        app.bubbles.timer.fired();
        let now = Instant::now().max(deadline);
        let mut expired = 0;
        app.notify_act(|n| {
            n.act(|c| {
                let effects = c.expire(now);
                expired = effects.len();
                effects
            });
        });
        if expired > 0 {
            log(&format!("bubbles: {expired} expired"));
        }
    }
}

/// The stack as the consumer has it now: empty without the module, while the name is not held
/// (mako has it, or it was lost), or with nothing to show.
fn stack_of(server: Option<&Notifications>, width: u16) -> Vec<BubbleBox> {
    server
        .filter(|n| n.held())
        .map(|n| bubbles::stack(&n.center().bubbles(), width, crate::session_bus::notifications::minute_now()))
        .unwrap_or_default()
}

/// The focused output, by name among the bar's outputs, and that name; (None, None): unknown, the
/// compositor chooses (as the launcher's box does). Also the OSD's (`osd/surface.rs`): the
/// focused-output rule, one place.
pub(crate) fn focused_output(compositor: &Feed<CompositorFeed>, outputs: &OutputState) -> (Option<wl_output::WlOutput>, Option<String>) {
    let wanted = match compositor {
        Feed::Ready(c) => c.focused_output().map(str::to_owned),
        _ => None,
    };
    let named = wanted.as_deref().and_then(|n| outputs.outputs().find(|o| outputs.info(o).and_then(|i| i.name).as_deref() == Some(n)));
    // `and` gives `wanted` only when `named` is Some: a name that matches no output of the bar
    // is no name.
    let name = named.as_ref().and(wanted);
    (named, name)
}

impl BubbleSurface {
    /// Whether `surface` is the bubbles' (checked by identity, before the bar's own handling).
    pub(crate) fn owns(&self, surface: &wl_surface::WlSurface) -> bool {
        self.open.as_ref().is_some_and(|o| o.layer.wl_surface() == surface)
    }

    /// The (id, revision) of the bubble under `y` (logical px of the surface), if any.
    fn under(&self, y: f64) -> Option<(u32, u32)> {
        let o = self.open.as_ref()?;
        bubbles::hit(&o.spans, y).and_then(|i| o.stack.get(i)).map(|b| (b.id, b.revision))
    }

    fn drop_surface(&mut self, why: &str) {
        let Some(open) = self.open.take() else { return };
        drop(open);
        log(&format!("bubbles surface dropped ({why})"));
        // The pool and its buffers: give the pages back.
        crate::memory::release_memory();
    }

    /// A changed stack on the open surface: nothing when it did not change; otherwise new spans,
    /// then the size.
    fn update(&mut self, stack: Vec<BubbleBox>, ctx: &mut BubbleCtx) {
        let Some(scale) = self.open.as_ref().filter(|o| o.stack != stack).map(|o| o.scale) else { return };
        let (spans, size) = ctx.layout(&stack, scale);
        let Some(open) = self.open.as_mut() else { return };
        open.stack = stack;
        open.spans = spans;
        self.resize(size, ctx);
    }

    /// The input region re-sent, then the size: a new one is asked (its configure draws), the same one
    /// is drawn now, nothing before the first configure.
    fn resize(&mut self, wanted: (u32, u32), ctx: &mut BubbleCtx) {
        let Some(open) = self.open.as_ref() else { return };
        ctx.input_region(&open.layer, &open.spans, wanted.0);
        let Some(open) = self.open.as_mut() else { return };
        match plan_redraw(open.size, wanted, open.configured) {
            Redraw::Resize(w, h) => {
                open.size = (w, h);
                open.layer.set_size(w, h);
                open.layer.commit();
                open.last = None;
            }
            Redraw::Draw => self.draw(ctx),
            Redraw::Wait => open.layer.commit(),
        }
    }

    /// Paints the stack: the gaps transparent, each bubble a boxed surface of its own rows (`urgent`
    /// frame when critical) in its band of the buffer. An unchanged stack commits nothing.
    fn draw(&mut self, ctx: &mut BubbleCtx) {
        let Some(open) = self.open.as_mut() else { return };
        if !open.configured || open.last.as_ref() == Some(&open.stack) {
            return;
        }
        let e = open.scale.max(1);
        let ue = e as u32;
        let (w, h) = (open.size.0 * ue, open.size.1 * ue);
        let OpenBubbles { buffers, pool, layer, stack, spans, .. } = open;
        let Some(used) = pick_buffer(buffers, pool, w, h) else { return };
        let Some(px) = buffers[used].0.canvas(pool) else {
            log(&format!("bubbles buffer {w}×{h}: unexpectedly busy"));
            return;
        };
        px.fill(0);
        let stride = w as usize * 4;
        for (b, &(top, tall)) in stack.iter().zip(spans.iter()) {
            let (y0, rows) = (top * ue, tall * ue);
            // A bubble past an imposed height is not painted (never a panic).
            let Some(band) = px.get_mut(y0 as usize * stride..(y0 + rows) as usize * stride) else { break };
            ctx.paint(b, band, w, rows, e);
        }
        let surface = layer.wl_surface();
        surface.set_buffer_scale(e);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        if buffers[used].0.attach_to(surface).is_err() {
            return;
        }
        layer.commit();
        let shown = stack.len();
        open.last = Some(open.stack.clone());
        log(&format!("bubbles shown: {shown}"));
    }

    /// The bubbles' configure (the caller checked `owns`): an imposed size is obeyed (the
    /// bubbles that do not fit are not painted), then drawn.
    pub(crate) fn configured(&mut self, size: (u32, u32), ctx: &mut BubbleCtx) {
        let Some(open) = self.open.as_mut() else { return };
        if let Some(imposed) = plan_configure(open.size, size) {
            open.size = imposed;
            // The input region follows the width the bubbles are painted at (the draw commits it).
            ctx.input_region(&open.layer, &open.spans, imposed.0);
        }
        open.configured = true;
        open.last = None;
        self.draw(ctx);
    }

    /// The compositor closed the bubbles' surface (its output going, or its own reasons): dropped, then
    /// decided once the dispatch batch is over (the output list is up to date by then, and an output
    /// gone in the batch makes it an unplug, `Closes`): opened again, once per stack for the
    /// compositor's own closes.
    pub(crate) fn layer_closed(&mut self, handle: Option<&LoopHandle<'static, App>>) {
        let keys = self.open.as_ref().map(|o| keys(&o.stack)).unwrap_or_default();
        self.drop_surface("closed by the compositor");
        self.closes.closed(keys);
        if let Some(handle) = handle {
            handle.insert_idle(|app| match app.bubbles.closes.settle() {
                Some(true) => app.bubbles_sync(),
                Some(false) => log("bubbles: closed again by the compositor; shown again when they change"),
                None => {}
            });
        }
    }

    /// An output went away: when it holds the bubbles, they are dropped and shown again after the
    /// batch (sctk still lists the output during `output_destroyed`), on the focused output or the
    /// compositor's choice.
    pub(crate) fn output_gone(&mut self, output: &wl_output::WlOutput, handle: Option<&LoopHandle<'static, App>>) {
        // A close earlier in this batch was this unplug's doing.
        self.closes.output_lost();
        if !self.open.as_ref().is_some_and(|o| bubbles::holds(o.output.as_ref(), output)) {
            return;
        }
        self.drop_surface("output gone");
        if let Some(handle) = handle {
            handle.insert_idle(|app| app.bubbles_sync());
        }
    }

    /// A scale change of the bubbles' surface: laid out and drawn again at the new scale (resized when
    /// the logical size moved); false: not ours.
    pub(crate) fn scale_changed(&mut self, surface: &wl_surface::WlSurface, factor: i32, ctx: &mut BubbleCtx) -> bool {
        if !self.owns(surface) {
            return false;
        }
        let Some((stack, scale)) = self.open.as_ref().map(|o| (o.stack.clone(), o.scale)) else { return true };
        if scale == factor {
            return true;
        }
        let (spans, size) = ctx.layout(&stack, factor);
        if let Some(open) = self.open.as_mut() {
            open.scale = factor;
            open.spans = spans;
            open.last = None;
        }
        log(&format!("bubbles scale {factor}"));
        self.resize(size, ctx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A close, then the batch over: Some(reopen).
    fn close(c: &mut Closes, keys: &[(u32, u32)]) -> Option<bool> {
        c.closed(keys.to_vec());
        c.settle()
    }

    #[test]
    fn a_compositor_close_reopens_once_per_stack() {
        let mut c = Closes::default();
        let (a, b) = (vec![(1, 1)], vec![(1, 1), (2, 1)]);
        assert!(c.may_open(&a));
        assert_eq!(close(&mut c, &a), Some(true), "the first close: open it again");
        assert!(c.may_open(&a));
        assert_eq!(close(&mut c, &a), Some(false), "closed again for the same stack: leave it");
        assert!(!c.may_open(&a), "not until the stack changes");
        assert!(c.may_open(&b), "a new stack opens");
        assert!(c.may_open(&a), "and the hold is gone");
        assert_eq!(close(&mut c, &b), Some(true), "another stack: reopened once too");
        assert_eq!(c.settle(), None, "settled once");
    }

    /// A close followed by an output going, in the same batch, is the output's loss (an unplug):
    /// reopened, and never counted as the stack's one reopen, however many unplugs.
    #[test]
    fn a_close_from_an_unplug_is_not_the_stacks_one_reopen() {
        let mut c = Closes::default();
        let a = vec![(1, 1)];
        c.output_lost();
        assert_eq!(c.settle(), None, "an output gone with nothing closed: nothing to settle");
        for _ in 0..3 {
            c.closed(a.clone());
            c.output_lost();
            assert_eq!(c.settle(), Some(true), "an unplug: open it again");
            assert!(c.may_open(&a));
        }
        assert_eq!(close(&mut c, &a), Some(true), "the compositor's own first close still reopens");
        assert_eq!(close(&mut c, &a), Some(false), "its second leaves it closed");
    }

    fn served(held: bool) -> Notifications {
        use crate::features::notify::{Incoming, Urgency};
        use crate::session_bus::bus::testing::FakeOutbox;
        use crate::session_bus::codec::Reply;
        let mut out = FakeOutbox::default();
        let mut n = Notifications::start(&mut out, &crate::config::NotificationsConfig::default(), false);
        if held {
            n.answer(out.calls[0].0, Ok(Reply::RequestName(1)));
        }
        let note = Incoming {
            app_name: "Fictional".into(),
            replaces_id: 0,
            summary: "Hello".into(),
            body: String::new(),
            actions: Vec::new(),
            urgency: Urgency::Normal,
            expire_ms: -1,
            desktop_entry: None,
            category: None,
            transient: false,
            resident: false,
            tag: None,
        };
        n.act(|c| {
            c.notify(note, Instant::now(), crate::session_bus::notifications::minute_now());
            c.take_effects()
        });
        n
    }

    #[test]
    fn the_stack_is_what_a_held_server_shows_and_nothing_else() {
        assert!(stack_of(None, 40).is_empty(), "no server: nothing");
        assert!(stack_of(Some(&served(false)), 40).is_empty(), "the name is not held (mako has it): nothing");
        assert_eq!(stack_of(Some(&served(true)), 40).len(), 1, "held: the bubble");
    }
}
