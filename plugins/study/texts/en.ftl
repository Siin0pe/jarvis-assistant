# The words of the plugin's window.
window-decks = List the revision decks
window-due = List today's cards
window-add = Add the card "{ $front }"
window-known = Count "{ $front }" as known
window-again = Count "{ $front }" to review again
window-show = Show the answer
window-show-for = Show the answer to "{ $front }"
window-known-button = I knew it
window-known-for = I knew "{ $front }"
window-again-button = Again
window-again-for = Review "{ $front }" again tomorrow
window-due-title = Today's cards
window-decks-title = Decks
window-add-title = Add a card
window-front = Question
window-back = Answer
window-deck = Deck
window-add-button = Add
window-no-due = No card to review today.
window-no-deck = No deck.
window-loading = Reading the cards…
window-failed = Jarvis could not read your cards.
window-refused = Jarvis could not make this change.
window-missing = Write the question, the answer and the deck.
window-locale = en-GB
window-cards = { $cards ->
    [1] 1 card
   *[other] { $cards } cards
}
window-cards-due = { $total } · { $due } to review
# The labels of a written sheet and of its exercises.
document-sheet = Revision sheet
document-key-points = Key points
document-pitfalls = Pitfalls
document-summary = Summary
document-exercises = Exercises
document-correction = Answers
document-exercise = Exercise
document-level-easy = Easy
document-level-medium = Intermediate
document-level-hard = Hard
document-source = Source:{" "}
document-correction-suffix = -answers
# What the quiz asks the model to say, as an example in the user's language.
quiz-say-right = Correct.
quiz-say-wrong = Not quite: { $correction }
quiz-say-score = { $score } out of { $total }.
