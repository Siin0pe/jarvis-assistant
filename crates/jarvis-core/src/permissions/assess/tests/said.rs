//! The step as Jarvis says it: a file or a folder by its name.

use super::{
    Assessed, Lang, PathBuf, Paths, ToolLabel, ToolPolicy, assess_in, assess_in_lang, delete,
    delete_policy, said, settings,
};

#[test]
fn the_spoken_step_names_files_and_folders_never_their_path() {
    let off = settings(&[]);
    let said = |assessed: Assessed| match assessed {
        Assessed::Planned(_, said) => said,
        Assessed::Refused { reason, .. } => panic!("refused: {reason}"),
        Assessed::FolderDeletionOff(call) => panic!("off: {call:?}"),
    };
    let alone = assess_in(
        delete("/home/me/a.txt"),
        &delete_policy(),
        &off,
        &[],
        &Paths,
    );
    assert_eq!(said(alone), "Supprimer a.txt");
    let two = [
        PathBuf::from("/home/me/.ssh"),
        PathBuf::from("/home/me/docs"),
    ];
    let parent = assess_in(delete("/home/me"), &delete_policy(), &off, &two, &Paths);
    assert_eq!(
        said(parent),
        "Supprimer me, qui contient les dossiers protégés .ssh, docs"
    );
    // A tool with no template is said by its label.
    let label = ToolLabel::en_fr("Delete a file", "Supprimer un fichier");
    let labelled = ToolPolicy {
        summary: None,
        label: Some(label),
        ..delete_policy()
    };
    let named = assess_in(delete("/tmp/a"), &labelled, &off, &[], &Paths);
    assert_eq!(said(named), "Supprimer un fichier");
    let bare = ToolPolicy {
        summary: None,
        ..delete_policy()
    };
    let unnamed = assess_in(delete("/tmp/a"), &bare, &off, &[], &Paths);
    assert_eq!(said(unnamed), "Utiliser un outil");
}

#[test]
fn the_spoken_step_is_in_the_turn_s_language() {
    let off = settings(&[]);
    let said = |policy: &ToolPolicy, protected: &[PathBuf]| match assess_in_lang(
        Lang::En,
        delete("/home/me"),
        policy,
        &off,
        protected,
        &Paths,
    ) {
        Assessed::Planned(_, said) => said,
        Assessed::Refused { reason, .. } => panic!("refused: {reason}"),
        Assessed::FolderDeletionOff(call) => panic!("off: {call:?}"),
    };
    let ssh = [PathBuf::from("/home/me/.ssh")];
    assert_eq!(
        said(&delete_policy(), &ssh),
        "Delete me, which holds the protected folder .ssh"
    );
    let bare = ToolPolicy {
        summary: None,
        ..delete_policy()
    };
    assert_eq!(said(&bare, &[]), "Use a tool");
}
