//! Bounded single-flight background agent worker with dual-generation safe cancellation.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use crate::core::{AgentDecision, Game, Player, Side};

enum WorkerCommand {
    Think {
        session_gen: u64,
        turn_gen: u64,
        side: Side,
        player: Box<dyn Player>,
        game: Box<dyn Game>,
        cancel: Arc<AtomicBool>,
    },
    Shutdown,
}

struct RawReply {
    session_gen: u64,
    turn_gen: u64,
    side: Side,
    player: Box<dyn Player>,
    decision: Option<AgentDecision>,
}

/// Completed outcome delivered by `AgentWorker::poll_reply`.
pub enum WorkerOutcome {
    /// Active turn completed with a decision and returned `Player`.
    Completed {
        /// Side for which the decision was computed.
        side: Side,
        /// Returned `Player` object to check back into `MatchSession`.
        player: Box<dyn Player>,
        /// Computed legal action and search stats, or `None`.
        decision: Option<AgentDecision>,
    },
    /// Same-session canceled search finished; check `player` back in and discard decision.
    ReturnedPlayer {
        /// Side owning the returned `Player`.
        side: Side,
        /// Returned `Player` object.
        player: Box<dyn Player>,
    },
}

/// Lazy single-flight background worker guaranteeing at most one queued search at any instant.
pub struct AgentWorker {
    tx: Option<Sender<WorkerCommand>>,
    rx: Option<Receiver<RawReply>>,
    active_cancel: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    session_gen: u64,
    turn_gen: u64,
    in_flight: bool,
    active_thinking: bool,
}

impl AgentWorker {
    /// Creates an idle worker handle without spawning threads or allocating agent memory.
    pub fn new() -> Self {
        Self {
            tx: None,
            rx: None,
            active_cancel: Arc::new(AtomicBool::new(false)),
            handle: None,
            session_gen: 0,
            turn_gen: 0,
            in_flight: false,
            active_thinking: false,
        }
    }

    fn ensure_spawned(&mut self) {
        if self.tx.is_some() {
            return;
        }
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (rep_tx, rep_rx) = mpsc::channel::<RawReply>();

        let handle = thread::Builder::new()
            .name("termchess-agent".to_string())
            .spawn(move || {
                while let Ok(cmd) = cmd_rx.recv() {
                    match cmd {
                        WorkerCommand::Think {
                            session_gen,
                            turn_gen,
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
                            let _ = rep_tx.send(RawReply {
                                session_gen,
                                turn_gen,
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

    /// Returns true if an uncanceled search for the current turn is actively running.
    #[inline]
    pub const fn is_thinking(&self) -> bool {
        self.active_thinking
    }

    /// Returns true if the background thread still owns an in-flight (possibly unwinding) search.
    #[inline]
    pub const fn is_busy(&self) -> bool {
        self.in_flight
    }

    /// Cancels the current turn's search while preserving the session so the `Player` returns.
    pub fn cancel_turn(&mut self) {
        self.turn_gen = self.turn_gen.wrapping_add(1);
        self.active_cancel.store(true, Ordering::SeqCst);
        self.active_thinking = false;
    }

    /// Cancels any active search across a full session reset, dropping dead-session players.
    pub fn cancel_session(&mut self) {
        self.session_gen = self.session_gen.wrapping_add(1);
        self.turn_gen = self.turn_gen.wrapping_add(1);
        self.active_cancel.store(true, Ordering::SeqCst);
        self.active_thinking = false;
        let _ = self.poll_reply();
    }

    /// Submits a single checked-out `player` for asynchronous search; returns it if busy.
    pub fn start_think(
        &mut self,
        side: Side,
        player: Box<dyn Player>,
        game: Box<dyn Game>,
    ) -> Result<(), Box<dyn Player>> {
        if self.in_flight {
            return Err(player);
        }
        self.ensure_spawned();
        self.turn_gen = self.turn_gen.wrapping_add(1);
        let req_cancel = Arc::new(AtomicBool::new(false));
        self.active_cancel = Arc::clone(&req_cancel);
        self.in_flight = true;
        self.active_thinking = true;
        if let Some(tx) = &self.tx {
            match tx.send(WorkerCommand::Think {
                session_gen: self.session_gen,
                turn_gen: self.turn_gen,
                side,
                player,
                game,
                cancel: req_cancel,
            }) {
                Ok(()) => Ok(()),
                Err(send_err) => {
                    self.in_flight = false;
                    self.active_thinking = false;
                    match send_err.0 {
                        WorkerCommand::Think { player, .. } => Err(player),
                        WorkerCommand::Shutdown => unreachable!(),
                    }
                }
            }
        } else {
            self.in_flight = false;
            self.active_thinking = false;
            Err(player)
        }
    }

    /// Polls without blocking for a completed or returned player from the background thread.
    pub fn poll_reply(&mut self) -> Option<WorkerOutcome> {
        let rx = self.rx.as_ref()?;
        loop {
            match rx.try_recv() {
                Ok(reply) => {
                    self.in_flight = false;
                    self.active_thinking = false;
                    if reply.session_gen != self.session_gen {
                        continue;
                    }
                    if reply.turn_gen != self.turn_gen {
                        return Some(WorkerOutcome::ReturnedPlayer {
                            side: reply.side,
                            player: reply.player,
                        });
                    }
                    return Some(WorkerOutcome::Completed {
                        side: reply.side,
                        player: reply.player,
                        decision: reply.decision,
                    });
                }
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
