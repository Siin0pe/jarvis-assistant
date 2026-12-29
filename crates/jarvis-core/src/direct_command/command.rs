//! The direct commands the core handles itself, in French and English, on
//! fixed word families.

use super::step::StepVerb;

/// A command recognized in an utterance by [`DirectCommand::recognize`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DirectCommand {
    /// « stop », « arrête-toi », « tais-toi », « chut », « shut up »: stop
    /// the voice and the running turn (EF-05), with no word said after.
    /// The follow-up window and the session stay open.
    Interrupt,
    /// « merci », « c'est bon », « thanks »: close the follow-up window; the
    /// conversation stays open.
    CloseFollowUp,
    /// « pause », « arrête de m'écouter », « laisse-moi tranquille »: pause
    /// listening and keep the session (EF-26). The HUD's `listen.pause` and
    /// `conversation.suspend` pause listening too.
    Pause,
    /// « arrête d'écouter », « au revoir », « goodbye »: stop listening and
    /// close the session (EF-27).
    EndSession,
    /// « répète »: say the last answer again.
    Repeat,
    /// « plus court »: ask for a shorter answer.
    Shorter,
    /// « oui », « ouais », « vas-y », « je confirme »: accept the pending card.
    Yes,
    /// « oui, supprime-le », « oui, annule »: accept the pending card when all it
    /// asks is that step (ADR-0157); any other card is not answered.
    ConfirmStep(StepVerb),
    /// « non »: refuse the pending card.
    No,
    /// « nouvelle conversation », « on recommence »: close the session, which
    /// stays in the history, and go on listening.
    NewConversation,
    /// « coupe ta voix », « réponds par écrit »: answer in text only, as
    /// `voice.output` off (EF-14).
    MuteVoice,
    /// « reparle », « remets ta voix »: speak the answers again, as
    /// `voice.output` on.
    UnmuteVoice,
    /// « oui, relance-le »: turn on again the plugin whose notice asks for
    /// it.
    Relaunch,
    /// « es-tu là ? », « tu es là ? »: say that Jarvis is there.
    Presence,
}
