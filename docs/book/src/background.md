# Background work

`update` must return quickly. Reading a file, a network request or a long computation goes
through one of three APIs, and its result arrives in `update` as a message:

- `Ui::spawn(future)` runs a future and sends its output to `update`.
- `Ui::sender()` gives a thread-safe `Sender<M>` for work that is not a future.
- `Ui::set_timer(interval, message)` sends a message on a schedule.

All three deliver messages in send order and none keeps the app alive after its last form
closes.

<img src="images/background.png" width="308" alt="The Background work sample: Start and Stop buttons, an empty progress bar and the status label Ready.">

```rust
{{#include ../samples/src/bin/background.rs}}
```

## Futures

`Ui::spawn(future)` returns a `Task` and sends the future's output as a message. On desktop
the future runs on a thread of its own, so it can block on I/O or computation; its type must
be `Send` (`MaybeSend` is `Send` on desktop and an empty bound in the browser). In the browser
it runs on the page event loop, where it must not block.

`Task::abort()` stops the task the next time it would be polled; its message is never sent.
`Task::is_finished()` reports whether it sent its message or was aborted. Dropping the
handle lets the task keep running; aborting is explicit. Store the `Task` in a field to
cancel it later.

## Senders

For a thread or callback that is not a future, take a sender:

```rust
{{#include ../samples/src/bin/snippets.rs:sender}}
```

`Sender<M>` is `Clone` and `Send`. Each `send` wakes the event loop. Never touch widgets from
another thread; send a message and change widgets in `update`. In the browser there are no
threads: use `Ui::spawn` with non-blocking futures there.

## Timers

`Ui::set_timer(interval, message)` is Win32's `SetTimer` and VCL's `TTimer`. It sends
`message` every interval until `Ui::kill_timer(timer)`. Intervals below 10 ms count as
10 ms, and ticks do not pile up: if the app was busy past several ticks, one message is
delivered and the next tick comes a full interval later. The message type must be `Clone`.

In the sample, `Start` starts a computed background future and a 100 ms progress timer; `Tick`
updates the bar and elapsed label; `Done` kills the timer and shows the result; `Stop`
aborts the task and kills the timer.

## Animation

Continuous repaint is opt-in. Animated GPU content uses `Viewport::animate(true)` with
`on_frame(|since| Msg::Frame(since))`; a `Canvas` redraws when the app edits its `Drawing` or
a timer requests a redraw. Nothing runs at idle, so an idle bevel app holds 0% CPU.

## Traps

- Events such as zero-argument `on_click` messages and timers need `M: Clone`; keep the
  message cheap to clone.
- A future returned to `ui.spawn` is `Send` on desktop; move owned data (or convert it) into
  the async block instead of borrowing local UI state.
- `Task::abort` is best effort: a task that already finished has already sent its message.
  Ignore late messages with a generation id or check in `update` whether the work is still
  current.
- `kill_timer` returns false when the timer was already stopped; it is safe to call.
- Do not run blocking work in `update` or in a browser future; the window cannot repaint
  while it is blocked.
- Messages from tasks, senders and timers arrive through `update`, never re-entrantly from
  inside the widget callback.

Next: [translation](translation.md).
