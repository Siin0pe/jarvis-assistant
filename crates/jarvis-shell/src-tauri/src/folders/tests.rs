use parking_lot::Mutex;

use super::{
    Arc, Command, CommandError, CommandOutcome, FolderService, Handler, JarvisFolder, PathBuf,
};

/// The folders under a fake root, and every path the fake file manager
/// was asked to open; `broken` makes it refuse.
fn service(broken: bool) -> (Arc<FolderService>, Arc<Mutex<Vec<String>>>) {
    let opened = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&opened);
    let service = FolderService::new(
        PathBuf::from("/data/jarvis"),
        PathBuf::from("/data/jarvis/logs"),
        PathBuf::from("/data/jarvis/models"),
        Box::new(move |path: &str| {
            anyhow::ensure!(!broken, "no file manager");
            seen.lock().push(path.to_owned());
            Ok(())
        }),
    );
    (service, opened)
}

fn open(folder: JarvisFolder) -> Command {
    Command::FolderOpen { folder }
}

#[tokio::test]
async fn each_folder_opens_its_own_path() {
    let (service, opened) = service(false);
    assert_eq!(
        service.try_handle(open(JarvisFolder::Data)).await,
        Ok(CommandOutcome::Accepted)
    );
    assert_eq!(
        service.try_handle(open(JarvisFolder::Logs)).await,
        Ok(CommandOutcome::Accepted)
    );
    assert_eq!(
        service.try_handle(open(JarvisFolder::Models)).await,
        Ok(CommandOutcome::Accepted)
    );
    assert_eq!(
        *opened.lock(),
        ["/data/jarvis", "/data/jarvis/logs", "/data/jarvis/models"]
    );
}

#[tokio::test]
async fn a_folder_the_system_cannot_open_is_refused_as_unavailable() {
    let (service, _) = service(true);
    assert_eq!(
        service.try_handle(open(JarvisFolder::Logs)).await,
        Ok(CommandOutcome::Rejected {
            error: CommandError::Unavailable {
                command: "folder.open".to_owned(),
            },
        })
    );
}

#[tokio::test]
async fn another_command_goes_to_the_next_service() {
    let (service, opened) = service(false);
    assert_eq!(
        service.try_handle(Command::Status).await,
        Err(Command::Status)
    );
    assert!(opened.lock().is_empty());
}
