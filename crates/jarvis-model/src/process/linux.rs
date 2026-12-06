//! Linux: the kernel kills llama-server with `SIGKILL` when Jarvis dies, even
//! when Jarvis is killed or crashes (`PR_SET_PDEATHSIG`, [prctl(2)]).
//!
//! The death signal is tied to the *thread* that started the child, not to
//! the process: it fires when that thread exits. A tokio task may run on a
//! thread that ends long before Jarvis: a blocking pool thread is retired
//! after a while idle, and a worker that called `block_in_place` may become
//! one. So llama-server is started from one thread of its own, which lives
//! as long as Jarvis: the signal fires when Jarvis dies, and only then.
//!
//! `process-wrap`'s `PropagateThreadDeath` sets the signal in the child, then
//! checks that the starting thread still runs, so a child whose parent died
//! before the setting took effect fails to start instead of running unowned.
//!
//! The signal is not inherited: a process llama-server starts outlives a
//! crashed Jarvis. llama-server starts none.
//!
//! [prctl(2)]: https://man7.org/linux/man-pages/man2/prctl.2.html

use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;
use std::thread;

use parking_lot::Mutex;
use process_wrap::tokio::{ChildWrapper, CommandWrap, PropagateThreadDeath};
use tokio::runtime::Handle;
use tokio::sync::oneshot;

/// The started child, or the error of the start.
type Spawned = io::Result<Box<dyn ChildWrapper>>;

/// A command to start, the runtime the child belongs to, and where to send it.
type Request = (CommandWrap, Handle, oneshot::Sender<Spawned>);

/// The channel to the starting thread, created on the first start.
static STARTER: Mutex<Option<mpsc::Sender<Request>>> = Mutex::new(None);

/// Asks the kernel to kill the process when the thread that starts it exits.
///
/// # Errors
///
/// An [`io::Error`] if `SIGKILL` is not a valid signal (never on Linux).
pub(super) fn wrap(command: &mut CommandWrap) -> io::Result<()> {
    command.wrap(PropagateThreadDeath::new(libc::SIGKILL)?);
    Ok(())
}

/// Starts `command` from the starting thread, in the caller's runtime.
///
/// Cancel safe: if the caller stops waiting, the child is killed.
///
/// # Errors
///
/// The [`io::Error`] of the start, or one saying the starting thread is gone.
pub(super) async fn spawn(command: CommandWrap) -> Spawned {
    let runtime = Handle::try_current().map_err(io::Error::other)?;
    let (reply, spawned) = oneshot::channel();
    send((command, runtime, reply))?;
    spawned
        .await
        .map_err(|_thread_gone| io::Error::other("the llama-server starting thread stopped"))?
}

/// Sends a request to the starting thread, starting it first if needed.
fn send(request: Request) -> io::Result<()> {
    let mut starter = STARTER.lock();
    let sender = if let Some(sender) = starter.take() {
        sender
    } else {
        let (sender, requests) = mpsc::channel();
        thread::Builder::new()
            .name("llama-server-starter".into())
            .spawn(move || serve(&requests))?;
        sender
    };
    if sender.send(request).is_err() {
        // The thread ended, which `serve` never does: the next call starts
        // another.
        return Err(io::Error::other("the llama-server starting thread stopped"));
    }
    *starter = Some(sender);
    Ok(())
}

/// Starts each requested command, and never returns while Jarvis may send
/// one: the sender lives in [`STARTER`] until the process ends.
fn serve(requests: &mpsc::Receiver<Request>) {
    while let Ok((mut command, runtime, reply)) = requests.recv() {
        // tokio registers the child with the runtime of the current context.
        let _context = runtime.enter();
        // A panic would end this thread, and so kill every server started
        // from it: it becomes the error of this start.
        let spawned = panic::catch_unwind(AssertUnwindSafe(|| command.spawn()))
            .unwrap_or_else(|_| Err(io::Error::other("starting llama-server panicked")));
        if let Err(Ok(mut child)) = reply.send(spawned) {
            tracing::debug!("llama-server start abandoned, killing it");
            if let Err(err) = child.start_kill() {
                tracing::debug!(error = %err, "abandoned llama-server already gone");
            }
        }
    }
}
