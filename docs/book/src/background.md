# Background work

`update` must return quickly. Anything long-running — reading a file, a network request, a
computation — goes through one of three APIs, and its result comes back as a message:

- `Ui::spawn(future)` runs a future and sends its output to `update`.
- `Ui::sender()` gives a thread-safe `Sender<M>` for work that is not a future.
- `Ui::set_timer(interval, message)` sends a message on a schedule.

All three deliver messages in the order they were sent, and none of them keeps the app alive
after its last form closes.

## Futures

```rust,ignore
enum Msg {
    Loaded(Vec<u8>),
    Saved,
}

// In update, for a "Load" command:
self.load = Some(ui.spawn(async {
    let bytes = std::fs::read("map.dat").unwrap_or_default();
    Msg::Loaded(bytes)
}));

// To cancel:
if let Some(task) = self.load.take() {
    task.abort();
}
```

On desktop a task runs on a thread of its own, so it may block and its future must be `Send`
(`MaybeSend` is `Send` on desktop and an empty bound in the browser). In the browser it runs
on the page's event loop and may await JavaScript promises. `Task::abort` stops a task before
it polls again; `Task::is_finished` reports whether it sent its message or was aborted. Drop
the handle and the task keeps running — aborting is explicit.

## Senders

When the work is a thread or a callback that is not a future, take a sender:

```rust,ignore
let sender = ui.sender();
std::thread::spawn(move || {
    let result = expensive_work();
    sender.send(Msg::Loaded(result));
});
```

`Sender<M>` is `Clone` and `Send`; each `send` wakes the event loop, so a background thread
never touches the widget tree.

## Timers

`Ui::set_timer` is Win32's `SetTimer`/VCL's `TTimer`: it sends a message every interval until
`Ui::kill_timer`. Intervals below 10 ms count as 10 ms, and ticks do not pile up — if the app
was busy, one message is delivered and the next tick comes a full interval later.

```rust,ignore
let clock = ui.set_timer(Duration::from_secs(1), Msg::Tick);
// Later:
ui.kill_timer(clock);
```

A widget can have its own timer too, used by the widgets that blink or repeat (the caret,
scroll buttons, auto-repeat); that is internal to the widget API.

## Animation

Continuous repaint is opt-in. Animated custom drawing uses `Viewport::animate(true)` with
`on_frame(|since| Msg::Frame(since))`; a Canvas redraws when the app edits its `Drawing`.
Nothing runs at idle, so an idle bevel app holds 0% CPU.

The [mapper example](../../../examples/mapper/src/main.rs) combines background tasks, timers
and an animated Viewport.

Next: [testing apps](testing.md).
