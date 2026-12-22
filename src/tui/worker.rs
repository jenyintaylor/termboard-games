//! Non-blocking single-thread agent worker with atomic cancellation and deterministic teardown.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use crate::core::{AgentDecision, Game, Player, Side};

enum WorkerCommand {
    Think {
        generation: u64,
        side: Side,
        player: Box<dyn Player>,
        game: Box<dyn Game>,
        cancel: Arc<AtomicBool>,
    },
    Shutdown,
}

/// Completed decision and returned `Player` delivered asynchronously by the worker thread.
pub struct WorkerReply {
    /// Request generation identifier used to discard stale pre-reset responses.
    pub generation: u64,
    /// Side for which this move was computed.
    pub side: Side,
    /// Returned player object to check back into `MatchSession`.
    pub player: Box<dyn Player>,
    /// Chosen legal decision, or `None` if no legal action exists.
    pub decision: Option<AgentDecision>,
}

/// Lazy single-thread executor keeping AI search off the interactive render hot path.
pub struct AgentWorker {
    tx: Option<Sender<WorkerCommand>>,
    rx: Option<Receiver<WorkerReply>>,
    active_cancel: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    generation: u64,
    thinking: bool,
}

impl AgentWorker {
    /// Creates an idle worker handle without spawning threads or allocating agent memory.
    pub fn new() -> Self {
        Self {
            tx: None,
            rx: None,
            active_cancel: Arc::new(AtomicBool::new(false)),
            handle: None,
            generation: 0,
            thinking: false,
        }
    }

    fn ensure_spawned(&mut self) {
        if self.tx.is_some() {
            return;
        }
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (rep_tx, rep_rx) = mpsc::channel::<WorkerReply>();

        let handle = thread::Builder::new()
            .name("termchess-agent".to_string())
            .spawn(move || {
                while let Ok(cmd) = cmd_rx.recv() {
                    match cmd {
                        WorkerCommand::Think {
                            generation,
                            side,
                            mut player,
                            game,
                            cancel,
                        } => {
                            let decision = if cancel.load(Ordering::SeqCst) {
                                None
                            } else {
                                player.choose_action(game.as_ref(), &cancel)
                            };
                            let _ = rep_tx.send(WorkerReply {
                                generation,
                                side,
                                player,
                                decision,
                            });
                        }
                        WorkerCommand::Shutdown => break,
                    }
                }
            })
            .expect("spawn agent worker thread");

        self.tx = Some(cmd_tx);
        self.rx = Some(rep_rx);
        self.handle = Some(handle);
    }

    /// Returns true if an agent search for the current generation is currently in flight.
    #[inline]
    pub const fn is_thinking(&self) -> bool {
        self.thinking
    }

    /// Cancels any active search permanently and advances the generation barrier.
    pub fn cancel_active(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.active_cancel.store(true, Ordering::SeqCst);
        self.thinking = false;
        if let Some(rx) = &self.rx {
            while rx.try_recv().is_ok() {}
        }
    }

    /// Submits a checked-out `player` and cloned `game` snapshot for asynchronous search.
    pub fn start_think(&mut self, side: Side, player: Box<dyn Player>, game: Box<dyn Game>) {
        self.ensure_spawned();
        self.active_cancel.store(true, Ordering::SeqCst);
        self.generation = self.generation.wrapping_add(1);
        let req_cancel = Arc::new(AtomicBool::new(false));
        self.active_cancel = Arc::clone(&req_cancel);
        self.thinking = true;
        if let Some(tx) = &self.tx {
            let _ = tx.send(WorkerCommand::Think {
                generation: self.generation,
                side,
                player,
                game,
                cancel: req_cancel,
            });
        }
    }

    /// Polls without blocking for a completed decision matching the active generation.
    pub fn poll_reply(&mut self) -> Option<WorkerReply> {
        let rx = self.rx.as_ref()?;
        loop {
            match rx.try_recv() {
                Ok(reply) if reply.generation == self.generation => {
                    self.thinking = false;
                    return Some(reply);
                }
                Ok(_) => continue,
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return None,
            }
        }
    }
}

impl Default for AgentWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for AgentWorker {
    fn drop(&mut self) {
        self.active_cancel.store(true, Ordering::SeqCst);
        if let Some(tx) = &self.tx {
            let _ = tx.send(WorkerCommand::Shutdown);
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
