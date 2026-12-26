//! The words that go with a « oui » or a « non » and mean neither alone.

/// What a « oui » may be said with, and is none without it: « oui, s'il te
/// plaît », « oui, je te dis oui », « oui, lance ». No reserve is here: « oui
/// mais… » is for the model. « d'accord » and
/// « ok » accept a card by themselves too (`refusal::AGREES`).
pub(super) const YES: &[&str] = &[
    "s'il te plaît",
    "s'il vous plaît",
    "please",
    "merci",
    "thanks",
    "thank you",
    "bien sûr",
    "je te dis",
    "je t'ai dit",
    "j'ai dit",
    "je dis",
    "puisque je te dis",
    "puisque je te le dis",
    "je te le dis",
    "allez",
    "bon",
    "bien",
    "parfait",
    "exactement",
    "tout à fait",
    "absolument",
    "c'est ça",
    "i said",
    "of course",
    "sure",
    "c'est bon",
    "d'accord",
    "ok",
    "okay",
    "all right",
    "alright",
    "lance",
    "lance-le",
    "lance-la",
];

/// What a « non » may be said with: « non merci », « non, annule ».
pub(super) const NO: &[&str] = &["merci", "annule", "thanks", "thank you", "cancel"];
