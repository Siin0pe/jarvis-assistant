use jarvis_protocol::mock::MockSettingsStore;

use super::{
    Arc, Autostart, AutostartService, Command, CommandError, CommandOutcome, Handler, LoginItem,
    Mutex, OsString, rejected, started_hidden,
};

/// The system's entries in memory, which can be broken.
#[derive(Default)]
struct FakeItem {
    enabled: Mutex<bool>,
    broken: Mutex<bool>,
    /// Takes a change and keeps its state, as an entry turned off
    /// elsewhere does.
    deaf: Mutex<bool>,
}

impl FakeItem {
    fn check(&self) -> anyhow::Result<()> {
        anyhow::ensure!(!*self.broken.lock(), "the registry is locked");
        Ok(())
    }
}

impl LoginItem for Arc<FakeItem> {
    fn is_enabled(&self) -> anyhow::Result<bool> {
        self.check()?;
        Ok(*self.enabled.lock())
    }

    fn set(&self, enabled: bool) -> anyhow::Result<()> {
        self.check()?;
        if *self.deaf.lock() {
            return Ok(());
        }
        *self.enabled.lock() = enabled;
        Ok(())
    }
}

struct Setup {
    item: Arc<FakeItem>,
    store: Arc<MockSettingsStore>,
    service: Arc<AutostartService>,
}

fn setup(asked: bool) -> Setup {
    let item = Arc::new(FakeItem::default());
    let store = Arc::new(MockSettingsStore::new(true));
    let service = AutostartService::new(
        Some(Box::new(Arc::clone(&item))),
        asked,
        Arc::clone(&store) as _,
    );
    Setup {
        item,
        store,
        service,
    }
}

async fn send(service: &Arc<AutostartService>, command: Command) -> CommandOutcome {
    service.try_handle(command).await.expect("handled")
}

fn state(enabled: bool, ask: bool) -> CommandOutcome {
    CommandOutcome::Autostart {
        autostart: Autostart { enabled, ask },
    }
}

#[test]
fn only_the_hidden_argument_starts_hidden() {
    let args = |args: &[&str]| started_hidden(args.iter().map(OsString::from));
    assert!(args(&["--hidden"]));
    assert!(args(&["--verbose", "--hidden"]));
    assert!(!args(&[]));
    assert!(!args(&["--hidden=false"]));
    assert!(!args(&["hidden"]));
}

#[tokio::test]
async fn a_first_launch_asks_and_changes_nothing() {
    let s = setup(false);
    assert_eq!(
        send(&s.service, Command::AutostartGet).await,
        state(false, true)
    );
    assert!(!*s.item.enabled.lock());
    assert!(!s.store.autostart_asked());
}

#[tokio::test]
async fn a_yes_adds_the_entry_and_is_remembered() {
    let s = setup(false);
    let yes = Command::AutostartSet { enabled: true };
    assert_eq!(send(&s.service, yes).await, state(true, false));
    assert!(*s.item.enabled.lock());
    assert!(s.store.autostart_asked());
}

#[tokio::test]
async fn a_refusal_is_remembered_and_not_asked_again() {
    let s = setup(false);
    let no = Command::AutostartSet { enabled: false };
    assert_eq!(send(&s.service, no).await, state(false, false));
    assert!(s.store.autostart_asked());
    assert_eq!(
        send(&s.service, Command::AutostartGet).await,
        state(false, false)
    );
    // The next start reads the answer back from the file.
    let next = setup(true);
    assert_eq!(
        send(&next.service, Command::AutostartGet).await,
        state(false, false)
    );
}

#[tokio::test]
async fn the_state_is_read_from_the_system_not_from_the_answer() {
    let s = setup(false);
    send(&s.service, Command::AutostartSet { enabled: true }).await;
    // Removed elsewhere (Task Manager, the autostart folder).
    *s.item.enabled.lock() = false;
    assert_eq!(
        send(&s.service, Command::AutostartGet).await,
        state(false, false)
    );
}

#[tokio::test]
async fn an_entry_already_there_is_not_asked_about() {
    let s = setup(false);
    *s.item.enabled.lock() = true;
    assert_eq!(
        send(&s.service, Command::AutostartGet).await,
        state(true, false)
    );
}

#[tokio::test]
async fn an_unreadable_system_is_an_error_never_a_default() {
    let s = setup(false);
    *s.item.broken.lock() = true;
    let failed = rejected(CommandError::AutostartFailed);
    assert_eq!(send(&s.service, Command::AutostartGet).await, failed);
}

#[tokio::test]
async fn a_yes_the_system_refuses_is_asked_again_a_no_is_not() {
    let s = setup(false);
    *s.item.broken.lock() = true;
    let failed = rejected(CommandError::AutostartFailed);
    let yes = Command::AutostartSet { enabled: true };
    assert_eq!(send(&s.service, yes).await, failed);
    assert!(!s.store.autostart_asked());
    let no = Command::AutostartSet { enabled: false };
    assert_eq!(send(&s.service, no).await, failed);
    assert!(s.store.autostart_asked());
}

#[tokio::test]
async fn a_yes_that_leaves_the_entry_off_is_asked_again() {
    let s = setup(false);
    *s.item.deaf.lock() = true;
    let yes = Command::AutostartSet { enabled: true };
    assert_eq!(send(&s.service, yes).await, state(false, true));
    assert!(!s.store.autostart_asked());
}

#[tokio::test]
async fn an_answer_the_file_cannot_keep_still_holds_while_jarvis_runs() {
    let s = setup(false);
    s.store.fail_save(true);
    let no = Command::AutostartSet { enabled: false };
    assert_eq!(send(&s.service, no).await, state(false, false));
}

#[tokio::test]
async fn a_build_without_a_start_entry_says_so_and_asks_nothing() {
    let store = Arc::new(MockSettingsStore::new(true));
    let service = AutostartService::new(None, false, Arc::clone(&store) as _);
    let yes = Command::AutostartSet { enabled: true };
    assert_eq!(
        send(&service, yes).await,
        rejected(CommandError::Unavailable {
            command: "autostart.set".into()
        })
    );
    assert!(!store.autostart_asked());
    assert!(service.try_handle(Command::Status).await.is_err());
}
