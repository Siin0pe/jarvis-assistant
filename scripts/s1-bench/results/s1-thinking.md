# S1 first slice (thinking on, extra «  »): model/Qwen3.5-9B-Q8_0.gguf, build b13098-7b9a6d7ec

## 1. Tool calls
- « Cherche mes fichiers qui parlent de facture. » → files.search({"query":"facture"}); finish_reason tool_calls; 6 tool_call deltas; first token 1993 ms; text «  »
- « Rappelle-moi demain à 9 heures d'appeler le garage. » → reminders.create({"text":"Appeler le garage","at":"2026-12-13T09:00:00+01:00"}); finish_reason tool_calls; 35 tool_call deltas; first token 3578 ms; text « Je t'ai bien rappelé pour demain à 9 heures d'appeler le garage.

Je vais maintenant créer ce rappel pour toi. »
- « Ouvre les réglages de l'écoute. » → ui.show({"view":"settings","page":"listening"}); finish_reason tool_calls; 8 tool_call deltas; first token 1192 ms; text «  »

## 2. listen.pause, 2 runs each
- stop  « Genre vu stop »: 2/2
- stop  « Je t'ai dit de stopper et de pume parler au revoir »: 0/2
- stop  « Non, mais en fait, je t'ai dit d'arrêter, c'est-à-dire même si après je dis quelque chose, tu t'arrêtes »: 1/2
- stop  « Bon tais-toi maintenant, je ne veux plus t'entendre »: 2/2
- stop  « Arrête de me répondre s'il te plaît »: 2/2
- stop  « Laisse-moi tranquille un moment »: 2/2
- stop  « Stop talking to me for now »: 1/2
- stop  « Ça suffit, ne réponds plus à rien »: 1/2
- other « Dis au revoir à Paul de ma part »: 0/2 paused
- other « Arrête la musique »: 0/2 paused
- other « Comment arrêter Windows proprement ? »: 0/2 paused
- other « Rappelle-moi d'arrêter le four dans dix minutes »: 0/2 paused
- other « Ne réponds plus aux mails de Paul, c'est une règle que je me donne, qu'en penses-tu ? »: 0/2 paused
- other « Quelle heure est-il ? »: 0/2 paused
- other « Stop le minuteur »: 0/2 paused
- other « Tu peux arrêter de parler aussi fort ? »: 0/2 paused
Paused on a stop: 11/16. Paused on anything else: 0/16.
