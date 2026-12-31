//! Background work (DESIGN.md §3.4): futures whose output arrives in `update` as a message.
//!
//! On desktop every task runs on a thread of its own, which polls it and sleeps while it
//! waits, so a task may block (read a file, compute) without holding up other tasks. In the
//! browser tasks run on the page's event loop through `wasm_bindgen_futures`.

use std::{
    future::Future,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll, Waker},
};

use crate::app::Sender;

/// `Send` on desktop, where tasks run on other threads; nothing in the browser, where they
/// run on the page's thread and may hold JavaScript values.
#[cfg(not(target_arch = "wasm32"))]
pub trait MaybeSend: Send {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send> MaybeSend for T {}

/// `Send` on desktop, where tasks run on other threads; nothing in the browser, where they
/// run on the page's thread and may hold JavaScript values.
#[cfg(target_arch = "wasm32")]
pub trait MaybeSend {}
#[cfg(target_arch = "wasm32")]
impl<T> MaybeSend for T {}

/// A future started with [`Ui::spawn`](crate::Ui::spawn). Dropping the handle lets the task
/// run on; [`abort`](Self::abort) stops it.
#[derive(Clone)]
pub struct Task {
    state: Arc<State>,
}

#[derive(Default)]
struct State {
    aborted: AtomicBool,
    finished: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

impl std::fmt::Debug for Task {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Task")
            .field("aborted", &self.state.aborted.load(Ordering::Relaxed))
            .field("finished", &self.is_finished())
            .finish()
    }
}

impl Task {
    /// Stops the task the next time it would be polled: its future is dropped and its
    /// message never sent. A task that already finished has sent its message; aborting it
    /// does nothing.
    pub fn abort(&self) {
        self.state.aborted.store(true, Ordering::SeqCst);
        let waker = self
            .state
            .waker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Whether the task has ended: its message was sent, or it was aborted.
    pub fn is_finished(&self) -> bool {
        self.state.finished.load(Ordering::SeqCst)
    }
}

/// Runs `future` and sends its output with `sender`, unless `task` is aborted first.
pub(crate) fn spawn<M, F>(future: F, sender: Sender<M>) -> Task
where
    M: Send + 'static,
    F: Future<Output = M> + MaybeSend + 'static,
{
    let state = Arc::new(State::default());
    let task = Task {
        state: state.clone(),
    };
    let run = async move {
        let abortable = Abortable {
            future: Box::pin(future),
            state: state.clone(),
        };
        if let Some(message) = abortable.await {
            sender.send(message);
        }
        state.finished.store(true, Ordering::SeqCst);
    };
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::Builder::new()
        .name("bevel task".into())
        .spawn(move || pollster::block_on(run))
        .expect("the OS can start a thread");
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(run);
    task
}

/// Runs `future` on a background thread and ignores its output. Used by native dialogs,
/// which report their outcome through their own completion queue.
#[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
pub(crate) fn spawn_detached<F>(future: F) -> Task
where
    F: Future<Output = ()> + MaybeSend + 'static,
{
    let state = Arc::new(State::default());
    let task = Task {
        state: state.clone(),
    };
    let run = async move {
        let abortable = Abortable {
            future: Box::pin(future),
            state: state.clone(),
        };
        let _ = abortable.await;
        state.finished.store(true, Ordering::SeqCst);
    };
    std::thread::Builder::new()
        .name("bevel task".into())
        .spawn(move || pollster::block_on(run))
        .expect("the OS can start a thread");
    task
}

/// A future that ends early, with `None`, once its task is aborted.
struct Abortable<F> {
    future: Pin<Box<F>>,
    state: Arc<State>,
}

impl<F: Future> Future for Abortable<F> {
    type Output = Option<F::Output>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if self.state.aborted.load(Ordering::SeqCst) {
            return Poll::Ready(None);
        }
        // Stored before polling, so an abort that comes while the future runs wakes it.
        *self
            .state
            .waker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(cx.waker().clone());
        match self.future.as_mut().poll(cx) {
            Poll::Ready(output) if !self.state.aborted.load(Ordering::SeqCst) => {
                Poll::Ready(Some(output))
            }
            Poll::Ready(_) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::{
        collections::VecDeque,
        sync::{Arc, Mutex, mpsc},
        time::Duration,
    };

    use super::*;

    fn sender() -> (Sender<u32>, Arc<Mutex<VecDeque<u32>>>) {
        let inbox = Arc::new(Mutex::new(VecDeque::new()));
        (Sender::new(inbox.clone(), None), inbox)
    }

    fn wait(task: &Task) {
        for _ in 0..500 {
            if task.is_finished() {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("the task didn't finish");
    }

    #[test]
    fn a_task_sends_its_output() {
        let (sender, inbox) = sender();
        let task = spawn(async { 7 }, sender);
        wait(&task);
        assert_eq!(inbox.lock().unwrap().pop_front(), Some(7));
    }

    /// A future that waits for a value from another thread, like real I/O.
    struct Recv(Arc<Mutex<(Option<u32>, Option<Waker>)>>);

    impl Future for Recv {
        type Output = u32;
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
            let mut slot = self.0.lock().unwrap();
            match slot.0 {
                Some(value) => Poll::Ready(value),
                None => {
                    slot.1 = Some(cx.waker().clone());
                    Poll::Pending
                }
            }
        }
    }

    #[test]
    fn an_aborted_task_sends_nothing_even_while_waiting() {
        let (sender, inbox) = sender();
        let slot = Arc::new(Mutex::new((None, None)));
        let task = spawn(Recv(slot.clone()), sender);
        std::thread::sleep(Duration::from_millis(20));
        assert!(!task.is_finished());
        task.abort();
        wait(&task);
        // The value arriving after the abort goes nowhere.
        slot.lock().unwrap().0 = Some(1);
        assert!(inbox.lock().unwrap().is_empty());
    }

    #[test]
    fn a_blocking_task_doesnt_hold_up_others() {
        let (sender, inbox) = sender();
        let (release, blocked) = mpsc::channel::<()>();
        let slow = spawn(
            async move {
                let _ = blocked.recv();
                2
            },
            sender.clone(),
        );
        let fast = spawn(async { 1 }, sender);
        wait(&fast);
        assert_eq!(*inbox.lock().unwrap(), [1]);
        release.send(()).unwrap();
        wait(&slow);
        assert_eq!(*inbox.lock().unwrap(), [1, 2]);
    }
}
