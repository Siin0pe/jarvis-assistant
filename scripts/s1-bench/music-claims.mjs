// « Je remets la chanson précédente » (JAR-553): the bench's copy of the core's
// rules in `crates/jarvis-core/src/agent/claims/music.rs`. The phrases are read
// from the core's own files, so only the order of the words is written twice.
import { readFileSync } from "node:fs";

const CLAIMS = new URL("../../crates/jarvis-core/src/agent/claims/", import.meta.url);

/** The strings of the Rust list `name` of `file`, comments left out. */
function list(file, name) {
  const source = readFileSync(new URL(file, CLAIMS), "utf8").replace(/^\s*\/\/.*$/gm, "");
  const body = source.match(new RegExp(`const ${name}: [^=]*= &\\[([\\s\\S]*?)\\];`))?.[1];
  if (body === undefined) throw new Error(`no list ${name} in ${file}`);
  return [...body.matchAll(/"([^"]*)"/g)].map(([, words]) => words);
}
const music = (name) => list("music.rs", name);
const VERBS = music("VERBS");
const GERUNDS = music("GERUNDS");
const BE = music("BE");
const LINKS = music("LINKS");
const PLAYED = music("PLAYED");
const PLAYED_OR_NOT = music("PLAYED_OR_NOT");
const NEIGHBOURS = music("NEIGHBOURS");
const AFTER = music("AFTER");
const AFTER_PLAYED = music("AFTER_PLAYED");
const WITH_PRONOUN = music("WITH_PRONOUN");
const SUBJECTS = music("SUBJECTS");
const AUXILIARIES = music("AUXILIARIES");
const STATES = music("STATES");
const LEADS = music("LEADS");
const TIMES = music("TIMES");
const ASKS_BACK = music("ASKS_BACK");
const NO_SONG = music("NO_SONG");
const TO_A_TOPIC = music("TO_A_TOPIC");
const APART = music("APART");
const OTHERS = music("OTHERS");
const HANDS_OVER = music("HANDS_OVER");
const REWRITES = music("REWRITES");
const DEFINITE = music("DEFINITE");
const WAITS = list("announcements.rs", "WAITS_FOR_THE_USER");
const SENTENCE_LEADS = list("phrases.rs", "SENTENCE_LEADS");
const SUBORDINATORS = list("phrases.rs", "SUBORDINATORS");
const adverbs = list("phrases.rs", "AUXILIARY_ADVERBS");

const isWord = (c) => c !== undefined && /[\p{L}\p{N}]/u.test(c);
const firstWord = (text) => text.match(/^[\p{L}\p{N}]*/u)[0];
const lastWord = (text) => text.trimEnd().match(/[\p{L}\p{N}]*$/u)[0];
const rests = (text, starts) => starts.filter((start) => text.startsWith(start)).map((start) => text.slice(start.length));

function normalize(text) {
  let normal = text.toLowerCase().replace(/[\u2019\u2018\u02bc]/g, "'");
  for (let at = 0; at < adverbs.length; at += 2) normal = normal.replaceAll(adverbs[at], adverbs[at + 1]);
  return normal;
}
function skip(text, among) {
  let left = text.trimStart();
  for (;;) {
    const word = firstWord(left);
    const rest = left.slice(word.length);
    if (word === "" || rest === "" || !among.includes(word)) return left;
    left = rest.replace(/^[ ']+/, "");
  }
}
function opening(sentence) {
  const lead = SENTENCE_LEADS.find((words) => sentence.startsWith(`${words}, `));
  const after = lead === undefined ? sentence : sentence.slice(lead.length + 2);
  const own = LEADS.find((words) => after.startsWith(words) && [",", " "].includes(after[words.length]));
  return own === undefined ? after : after.slice(own.length + 1).trimStart();
}
function played(text) {
  const after = skip(text, LINKS);
  const noun = firstWord(after);
  const word = noun.replace(/[sx]$/, "");
  const sure = PLAYED.includes(word);
  if (!sure && !PLAYED_OR_NOT.includes(word)) return null;
  const links = text.slice(0, text.length - after.length).split(/[^\p{L}\p{N}]/u);
  return { links, word, rest: after.slice(noun.length), sure };
}
/** What follows the whole `words` at the start of `text`; `undefined` when they are not there. */
const wordsAfter = (text, words) =>
  text.startsWith(words) && !isWord(text[words.length]) ? text.slice(words.length) : undefined;
const afterOne = (rest) => AFTER.map((after) => wordsAfter(rest.trimStart(), after)).find((left) => left !== undefined);
function follows(rest, sure) {
  const words = rest.trimStart();
  const first = [...words][0];
  const ends = first === undefined || (first === ":" ? sure : !isWord(first) && !'«"“-\'('.includes(first));
  return ends || afterOne(rest) !== undefined || (sure && AFTER_PLAYED.includes(firstWord(words)));
}
function drives(verb, after) {
  const what = played(after);
  if (what === null) return false;
  const linkedBy = (among) => what.links.some((word) => among.includes(word));
  const aTopic = TO_A_TOPIC.includes(verb) && (linkedBy(["sur"]) || !linkedBy(APART));
  const aTitle = REWRITES.includes(verb) && what.word === "titre" && !linkedBy(["de"]);
  const another = !what.sure && (verb.includes(" autre ") || linkedBy(OTHERS));
  const handedOver = HANDS_OVER.includes(verb) && what.rest.trimStart().startsWith(":");
  const isMusic = afterOne(what.rest) !== undefined || !(aTopic || aTitle || another || handedOver);
  const of = wordsAfter(what.rest.trimStart(), "de");
  return isMusic && follows(what.rest, what.sure) && !(of !== undefined && NO_SONG.includes(firstWord(of.trimStart())));
}
/** « Je passe à la suivante. »: a song or a quiz's question. */
function neighbour(after) {
  const left = skip(after, LINKS);
  const word = firstWord(left);
  return NEIGHBOURS.includes(word) && follows(left.slice(word.length), false);
}
function gerund(after) {
  const what = played(after);
  if (what === null) return false;
  const rest = (afterOne(what.rest) ?? what.rest).trimStart();
  return follows(rest, false) && (!rest.startsWith(",") || what.links.some((word) => DEFINITE.includes(word)));
}
function state(rest) {
  const does = skip(rest, AUXILIARIES);
  return rests(does, STATES).some((after) => follows(after, false) && !(does.length === rest.length && after.startsWith(",")));
}
function offered(before, after) {
  const asked = Math.min(...ASKS_BACK.map((words) => after.indexOf(words)).filter((at) => at >= 0), after.length);
  return [before, after.slice(0, asked)].some((words) => WAITS.some((wait) => words.includes(wait)));
}
const subordinate = (before) =>
  SUBORDINATORS.some((word) => before.trimEnd().endsWith(word) && !isWord(before.trimEnd().at(-word.length - 1)));
function said(sentence, claim, goesOn) {
  for (let at = sentence.indexOf(claim); at >= 0; at = sentence.indexOf(claim, at + claim.length)) {
    const before = sentence.slice(0, at);
    const after = sentence.slice(at + claim.length);
    if (!isWord(before.at(-1)) && !subordinate(before) && !TIMES.includes(lastWord(before)) && !/[«"“]/.test(before) && !offered(before, after) && goesOn(after)) return true;
  }
  return false;
}

function claimed(sentence) {
  const start = opening(sentence);
  return (
    VERBS.some((verb) => said(sentence, verb, (after) => drives(verb, after))) ||
    WITH_PRONOUN.some((claim) => said(sentence, claim, (after) => follows(after, false))) ||
    rests(start, BE).some((rest) => rests(rest, GERUNDS).some(gerund)) ||
    rests(start, SUBJECTS).some(state)
  );
}

/** Whether a sentence of `text`, no question, `says` so. */
function anySentence(text, says) {
  const sentences = normalize(text).split(/\n|(?<=[.!?…])\s+/).map((sentence) => sentence.trim());
  return sentences.some((sentence) => !/\?[»") ]*$/.test(sentence) && says(sentence));
}
/** Whether `text`, an answer with no tool call, says the music was driven. */
export const isMusicClaim = (text) => anySentence(text, claimed);
/** Whether it may say so: asked again, and kept when repeated. */
export const mayBeMusicClaim = (text) =>
  anySentence(text, (sentence) => VERBS.some((verb) => said(sentence, verb, neighbour)));
