// What the spell and grammar checkers share, kept with the document (in its
// settings, so it is the same next time and on another computer): British
// or American English, and the words, rules and problems the user chose to
// ignore.

import { invoke } from "@tauri-apps/api/core";

/** British ("gb"), American ("us"), or either (""), as long as they are not mixed. */
export type English = "gb" | "us" | "";
export type IgnoredIssue = { rule: string; text: string; message: string };
type Proofing = { english: English; words: string[]; rules: string[]; issues: IgnoredIssue[] };

const nothing = (): Proofing => ({ english: "", words: [], rules: [], issues: [] });

let now = nothing();
/** Set while a document's settings are being read, so an answer for the document before is dropped. */
let loading = 0;
const listeners: (() => void)[] = [];
let hooks: { saved: () => void; failed: (error: string) => void } = { saved: () => {}, failed: () => {} };

/** Called when any of it changed: the checkers mark the text again. */
export function onProofingChange(f: () => void) {
  listeners.push(f);
}

/** `saved`: the document's settings changed; `failed`: they could not be written. */
export function setupProofing(h: typeof hooks) {
  hooks = h;
}

function changed(save = true) {
  if (save) void invoke("set_proofing", { proofing: now }).then(hooks.saved, (e) => hooks.failed(String(e)));
  for (const f of listeners) f();
}

/** Reads the opened document's settings. */
export async function loadProofing() {
  const mine = ++loading;
  now = nothing();
  const read = await invoke<Proofing>("get_proofing").catch(() => null);
  if (mine !== loading) return;
  if (read) now = { ...nothing(), ...read };
  changed(false);
}

export function english() {
  return now.english;
}

export function setEnglish(side: English) {
  if (side === now.english) return;
  now.english = side;
  changed();
}

/** Ignored with a capital or without: "Ignore all" on one covers both. */
const sameWord = (a: string, b: string) => a === b || a.toLowerCase() === b.toLowerCase();

export function isWordIgnored(word: string) {
  return now.words.some((w) => sameWord(w, word));
}

export function ignoreWord(word: string) {
  if (isWordIgnored(word)) return;
  now.words.push(word);
  changed();
}

export function isIssueIgnored(rule: string, text: string) {
  return now.rules.includes(rule) || now.issues.some((i) => i.rule === rule && i.text === text);
}

/** Ignore: this problem with this text. */
export function ignoreIssue(issue: IgnoredIssue) {
  if (isIssueIgnored(issue.rule, issue.text)) return;
  now.issues.push({ rule: issue.rule, text: issue.text, message: issue.message });
  changed();
}

/** Ignore rule: every problem of this kind. */
export function ignoreRule(rule: string) {
  if (now.rules.includes(rule)) return;
  now.rules.push(rule);
  changed();
}

/** Everything ignored in this document, each with a way back. */
export function ignoredList(): { label: string; note: string; restore: () => void }[] {
  const without = <T>(list: T[], item: T) => {
    const i = list.indexOf(item);
    if (i >= 0) list.splice(i, 1);
    changed();
  };
  return [
    ...now.words.map((w) => ({ label: w, note: "Spelling", restore: () => without(now.words, w) })),
    ...now.rules.map((r) => ({ label: ruleName(r), note: "Every problem of this kind", restore: () => without(now.rules, r) })),
    ...now.issues.map((i) => ({ label: i.text, note: i.message, restore: () => without(now.issues, i) })),
  ];
}

/** What a rule is about, in words. */
const RULES: Record<string, string> = {
  abbreviation: "Unexplained abbreviations",
  a_an: "“A” or “an”",
  agreement: "Verb that doesn't fit its subject",
  article: "“En” or “et”",
  base_form: "Verb form after “do”",
  brackets: "Brackets without a partner",
  capital_i: "“I” with a small letter",
  capitals: "Capitals written in two ways",
  comma_adverb: "Comma after an opening adverb",
  comma_but: "Comma before “but”",
  comma_clause: "Comma after an opening clause",
  comma_however: "Commas around “however”",
  comma_intro: "Comma after an opening phrase",
  comma_men: "Comma before “men”",
  decimal: "Decimal comma and point mixed",
  double_comparative: "Doubled comparisons (more better)",
  doubled_punctuation: "Doubled punctuation",
  english: "British and American spelling mixed",
  hyphen: "Hyphens used in two ways",
  infinitive: "Infinitive after “at” and modal verbs",
  ize: "-ise and -ize mixed",
  long_sentence: "Long sentences",
  lowercase: "Days and months with a capital",
  modal: "Verb form after a modal verb",
  number: "Singular and plural",
  object: "Pronoun after a preposition",
  p_value: "P-values written in different ways",
  participle: "Verb form after “have”",
  percent: "Space before % in some places",
  phrase: "Common mix-ups",
  present: "Present tense (nutids-r)",
  proper_capital: "Names without a capital",
  range: "Dash and hyphen in ranges",
  redundant: "Saying the same thing twice",
  repeated_word: "Repeated words",
  sentence_capital: "Capital at the start of a sentence",
  space_after_bracket: "Space after a bracket",
  space_after_punctuation: "Space after punctuation",
  space_before_punctuation: "Space before punctuation",
  spaces: "Two spaces",
  spacing: "Words written together",
  split: "Words split in two",
  style: "Wordy phrases",
  unit: "Space before units in some places",
  wordy: "Wordy phrases",
};

function ruleName(rule: string) {
  // "en.mixed.affect_effect"
  const mixed = rule.match(/^en\.mixed\.(.+)_(.+)$/);
  if (mixed) return `“${mixed[1]}” and “${mixed[2].replace("'", "’")}”`;
  return RULES[rule.replace(/^(en|da|doc)\./, "")] ?? rule;
}
