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
        game: Box<dyn Game>,
        cancel: Arc<AtomicBool>,
    },
    ResetAgents,
    Shutdown,
}

/// Completed decision delivered asynchronously by the background agent worker.
pub struct WorkerReply {
    /// Request generation identifier used to discard stale pre-reset responses.
    pub generation: u64,
    /// Side for which this move was computed.
    pub side: Side,
    /// Chosen legal decision, or `None` if no legal action exists.
    pub decision: Option<AgentDecision>,
}

/// Background single-thread executor keeping AI search off the interactive render hot path.
pub struct AgentWorker {
    tx: Sender<WorkerCommand>,
    rx: Receiver<WorkerReply>,
    active_cancel: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    generation: u64,
    thinking: bool,
}

impl AgentWorker {
    /// Spawns one dedicated worker thread owning reusable agent objects for both sides.
    pub fn spawn(mut agents: [Box<dyn Player>; 2]) -> Self {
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
                            game,
                            cancel,
                        } => {
                            if cancel.load(Ordering::SeqCst) {
                                continue;
                            }
                            let decision =
                                agents[side.index()].choose_action(game.as_ref(), &cancel);
                            let _ = rep_tx.send(WorkerReply {
                                generation,
                                side,
                                decision,
                            });
                        }
                        WorkerCommand::ResetAgents => {
                            agents[0].reset();
                            agents[1].reset();
                        }
                        WorkerCommand::Shutdown => break,
                    }
                }
            })
            .expect("spawn agent worker thread");

        Self {
            tx: cmd_tx,
            rx: rep_rx,
            active_cancel: Arc::new(AtomicBool::new(false)),
            handle: Some(handle),
            generation: 0,
            thinking: false,
        }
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
        while self.rx.try_recv().is_ok() {}
    }

    /// Cancels active work and resets both agents' internal transposition caches.
    pub fn reset(&mut self) {
        self.cancel_active();
        let _ = self.tx.send(WorkerCommand::ResetAgents);
    }

    /// Submits a new asynchronous search request for `side` on a cloned `game` snapshot.
    pub fn start_think(&mut self, side: Side, game: Box<dyn Game>) {
        self.active_cancel.store(true, Ordering::SeqCst);
        self.generation = self.generation.wrapping_add(1);
        let req_cancel = Arc::new(AtomicBool::new(false));
        self.active_cancel = Arc::clone(&req_cancel);
        self.thinking = true;
        let _ = self.tx.send(WorkerCommand::Think {
            generation: self.generation,
            side,
            game,
            cancel: req_cancel,
        });
    }

    /// Polls without blocking for a completed decision matching the active generation.
    pub fn poll_reply(&mut self) -> Option<WorkerReply> {
        loop {
            match self.rx.try_recv() {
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

impl Drop for AgentWorker {
    fn drop(&mut self) {
        self.active_cancel.store(true, Ordering::SeqCst);
        let _ = self.tx.send(WorkerCommand::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
