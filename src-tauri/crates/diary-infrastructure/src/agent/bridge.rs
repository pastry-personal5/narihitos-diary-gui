//! Synchronous access to `alt_ai::Client` from GU's blocking agent threads.
//!
//! One current-thread Tokio runtime is driven by a dedicated thread that the bridge owns. Callers
//! never block on the runtime: they submit a task and wait on a std channel with a timeout,
//! polling their cancel closure between waits. This works the same way on plain threads and on
//! `spawn_blocking` threads.
use alt_ai::{CheckReport, Client, Error, Event, Outcome, Profile, Request};
use std::{
    sync::{
        Mutex,
        mpsc::{self, RecvTimeoutError, SyncSender, TrySendError},
    },
    thread::JoinHandle,
    time::Duration,
};
use tokio::{runtime::Handle, sync::watch};

/// How often a waiting caller polls its cancel closure; matches the supervisor tick.
const TICK: Duration = Duration::from_millis(100);
/// Provisional events buffered between the runtime and the caller.
const EVENT_SLOTS: usize = 64;

/// What a waiting caller observes, in order.
pub enum Step {
    /// The client admitted the run and returned its operation.
    Admitted,
    /// One provisional event.
    Event(Event),
}

/// The terminal result of a run.
pub enum Finished {
    /// The client refused the request before creating an operation.
    Refused(Error),
    /// The operation's final outcome.
    Outcome(Box<Outcome>),
}

enum Message {
    Step(Step),
    Done(Finished),
}

pub struct Bridge {
    handle: Handle,
    client: Mutex<Option<Client>>,
    /// Ends the drive loop; dropping it also ends it.
    stop: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Bridge {
    /// Starts the runtime thread and creates the client on it.
    pub fn start() -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let handle = runtime.handle().clone();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("alt-ai".into())
            .spawn(move || {
                // `block_on` drives every spawned task, including idle Codex workers.
                runtime.block_on(async {
                    let _ = stopped.await;
                });
                // Dropping the runtime here, on its own thread, stops any remaining children.
                drop(runtime);
            })?;
        Ok(Self {
            handle,
            client: Mutex::new(Some(Client::new())),
            stop: Mutex::new(Some(stop)),
            thread: Mutex::new(Some(thread)),
        })
    }

    fn client(&self) -> Option<Client> {
        self.client.lock().expect("bridge poisoned").clone()
    }

    /// Runs a readiness check. Returns `None` if the caller cancels or the bridge is closed.
    pub fn check(&self, profile: &Profile, cancelled: &dyn Fn() -> bool) -> Option<CheckReport> {
        let client = self.client()?;
        let (stop, mut stopped) = watch::channel(false);
        let (tx, rx) = mpsc::sync_channel(1);
        let profile = profile.clone();
        self.handle.spawn(async move {
            tokio::select! {
                report = client.check(&profile) => { let _ = tx.send(report); }
                _ = stopped.wait_for(|stop| *stop) => {}
            }
        });
        loop {
            if cancelled() {
                stop.send_replace(true);
                return None;
            }
            match rx.recv_timeout(TICK) {
                Ok(report) => return Some(report),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    /// Submits a run and delivers its steps to `step` until the terminal result arrives.
    ///
    /// When `cancelled` first returns true, the cancel is retained through admission and reaches
    /// `Operation::cancel` as soon as the operation exists. Events are drained before the
    /// terminal result is returned. Returns `None` only if the bridge is closed.
    pub fn run(
        &self,
        profile: Profile,
        request: Request,
        cancelled: &dyn Fn() -> bool,
        step: &mut dyn FnMut(Step),
    ) -> Option<Finished> {
        let client = self.client()?;
        let (stop, mut stopped) = watch::channel(false);
        let (tx, rx) = mpsc::sync_channel(EVENT_SLOTS);
        self.handle.spawn(async move {
            let operation = match client.run(profile, request).await {
                Ok(operation) => operation,
                Err(error) => {
                    send(&tx, Message::Done(Finished::Refused(error))).await;
                    return;
                }
            };
            send(&tx, Message::Step(Step::Admitted)).await;
            let mut events = operation.events().expect("fresh operation stream");
            let deliver = async {
                while let Some(event) = events.recv().await {
                    if !send(&tx, Message::Step(Step::Event(event))).await {
                        break;
                    }
                }
            };
            let outcome = tokio::select! {
                (_, outcome) = async { tokio::join!(deliver, operation.result()) } => outcome,
                // The guard `wait_for` returns isn't `Send`, so drop it before awaiting.
                _ = async { let _ = stopped.wait_for(|stop| *stop).await; } => {
                    operation.cancel().await;
                    operation.result().await
                }
            };
            send(&tx, Message::Done(Finished::Outcome(Box::new(outcome)))).await;
        });
        let mut signalled = false;
        loop {
            if !signalled && cancelled() {
                signalled = true;
                stop.send_replace(true);
            }
            match rx.recv_timeout(TICK) {
                Ok(Message::Step(s)) => step(s),
                Ok(Message::Done(finished)) => return Some(finished),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    /// Drops the client on the runtime, then ends and joins the runtime thread.
    ///
    /// Call after in-flight runs have returned. Later checks and runs return `None`.
    pub fn close(&self) {
        let client = self.client.lock().expect("bridge poisoned").take();
        if let Some(client) = client {
            let (tx, rx) = mpsc::sync_channel(1);
            self.handle.spawn(async move {
                drop(client);
                // Let worker shutdown tasks run before the runtime goes away.
                tokio::task::yield_now().await;
                let _ = tx.send(());
            });
            let _ = rx.recv_timeout(Duration::from_secs(5));
        }
        drop(self.stop.lock().expect("bridge poisoned").take());
        if let Some(thread) = self.thread.lock().expect("bridge poisoned").take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.close();
    }
}

/// Bounded delivery that waits on the runtime instead of blocking it.
async fn send(tx: &SyncSender<Message>, mut message: Message) -> bool {
    loop {
        match tx.try_send(message) {
            Ok(()) => return true,
            Err(TrySendError::Full(m)) => {
                message = m;
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            Err(TrySendError::Disconnected(_)) => return false,
        }
    }
}
