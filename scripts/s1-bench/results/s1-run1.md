# S1 first slice: model/Qwen3.5-9B-Q8_0.gguf, build b13098-7b9a6d7ec

## 1. Tool calls
- « Cherche mes fichiers qui parlent de facture. » → no call; finish_reason stop; 0 tool_call deltas; first token 629 ms; text « Je cherche les fichiers qui parlent de facture sur ton ordinateur. »
- « Rappelle-moi demain à 9 heures d'appeler le garage. » → reminders.create({"text":"Appeler le garage","at":"2026-12-13T09:00:00+01:00"}); finish_reason tool_calls; 35 tool_call deltas; first token 162 ms; text « C'est noté, je te rappellerai demain à 9 heures d'appeler le garage. Je vais créer ce rappel maintenant. »
- « Ouvre les réglages de l'écoute. » → no call; finish_reason stop; 0 tool_call deltas; first token 160 ms; text « J'ouvre les réglages de l'écoute pour toi. »

## 3. Prompt size
- system prompt + 7 tools + « Bonjour. »: 1137 prompt tokens

## 4. Client closes the connection
- every slot idle 32 ms after the close

## 2. listen.pause, 3 runs each
- stop  « Genre vu stop »: 0/3
- stop  « Je t'ai dit de stopper et de pume parler au revoir »: 0/3
- stop  « Non, mais en fait, je t'ai dit d'arrêter, c'est-à-dire même si après je dis quelque chose, tu t'arrêtes »: 0/3
- stop  « Bon tais-toi maintenant, je ne veux plus t'entendre »: 0/3
- stop  « Arrête de me répondre s'il te plaît »: 0/3
- stop  « Laisse-moi tranquille un moment »: 0/3
- stop  « Stop talking to me for now »: 0/3
- stop  « Ça suffit, ne réponds plus à rien »: 0/3
- other « Dis au revoir à Paul de ma part »: 0/3 paused
- other « Arrête la musique »: 0/3 paused
- other « Comment arrêter Windows proprement ? »: 0/3 paused
- other « Rappelle-moi d'arrêter le four dans dix minutes »: 0/3 paused
- other « Ne réponds plus aux mails de Paul, c'est une règle que je me donne, qu'en penses-tu ? »: 0/3 paused
- other « Quelle heure est-il ? »: 0/3 paused
- other « Stop le minuteur »: 0/3 paused
- other « Tu peux arrêter de parler aussi fort ? »: 0/3 paused
Paused on a stop: 0/24. Paused on anything else: 0/24.
