// node shell/tests/ics.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const source = readFileSync(new URL("../ics.js", import.meta.url), "utf8").replace(".pragma library", "");
const ics = new Function(source + "; return { day, parts, parse, expand, asked };")();
const event = (...lines) => ["BEGIN:VEVENT", "UID:a", "SUMMARY:x", ...lines, "END:VEVENT"].join("\r\n");
const at = text => ics.day(...text.split("-").map(Number));
const name = day => { const p = ics.parts(day); return [p.year, p.month, p.date].map(n => String(n).padStart(2, "0")).join("-"); };
/// The days on which something begins in the time asked for.
const days = (text, from, to) => ics.expand(ics.parse(text), at(from), at(to)).map(one => one.start.day)
    .filter(day => day >= at(from) && day <= at(to)).sort((a, b) => a - b).map(name);
const rule = (start, text, from, to, ...more) => days(event("DTSTART:" + start + "T100000", "RRULE:" + text, ...more), from, to);

// Text: folded lines, escapes, an alarm with a text of its own.
const [one] = ics.parse(event("SUMMARY;LANGUAGE=en:Lunch\\, with", " \tMia", 'DTSTART;TZID="Europe/Kyiv":20261223T140000', "DURATION:PT1H30M", "BEGIN:VALARM", "SUMMARY:no", "END:VALARM"));
assert.equal(one.title, "Lunch, with\tMia");
const [lunch] = ics.expand([one], at("2026-12-23"), at("2026-12-23"));
assert.equal(ics.asked(lunch.start), 'TZ="Europe/Kyiv" 2026-12-23 14:00:00');
assert.equal(ics.asked(lunch.end), 'TZ="Europe/Kyiv" 2026-12-23 15:30:00');
// A zone never becomes a part of a command, and rubbish is no event.
assert.equal(ics.parse(event('DTSTART;TZID=$(id) x:20261223T140000'))[0].start.zone, null);
assert.deepEqual(ics.parse("hello\nBEGIN:VEVENT\nDTSTART:never\nEND:VEVENT\nBEGIN:VEVENT"), []);

assert.deepEqual(rule("20261201", "FREQ=DAILY;INTERVAL=10", "2026-12-05", "2027-01-05"), ["2026-12-11", "2026-12-21", "2026-12-31"]);
assert.deepEqual(rule("20200106", "FREQ=WEEKLY;BYDAY=MO,WE", "2026-12-21", "2026-12-30"), ["2026-12-21", "2026-12-23", "2026-12-28", "2026-12-30"]);
assert.deepEqual(rule("20261202", "FREQ=WEEKLY;COUNT=3;BYDAY=MO,WE", "2026-12-01", "2027-02-01"), ["2026-12-02", "2026-12-07", "2026-12-09"]);
assert.deepEqual(rule("20261201", "FREQ=DAILY;UNTIL=20261203T100000", "2026-11-01", "2027-02-01"), ["2026-12-01", "2026-12-02", "2026-12-03"]);
assert.deepEqual(rule("20260131", "FREQ=MONTHLY", "2026-01-01", "2026-05-31"), ["2026-01-31", "2026-03-31", "2026-05-31"]);
assert.deepEqual(rule("20260130", "FREQ=MONTHLY;BYDAY=-1FR", "2026-11-01", "2026-12-31"), ["2026-11-27", "2026-12-25"]);
assert.deepEqual(rule("20260130", "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1", "2026-10-01", "2026-11-30"), ["2026-10-30", "2026-11-30"]);
assert.deepEqual(rule("20201126", "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH", "2026-01-01", "2027-12-31"), ["2026-11-26", "2027-11-25"]);
assert.deepEqual(rule("20240229", "FREQ=YEARLY", "2025-01-01", "2032-12-31"), ["2028-02-29", "2032-02-29"]);
// A rule that never happens again ends, and so does one of a kind nobody knows.
assert.deepEqual(rule("20260101", "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30", "2026-01-01", "2040-01-01"), []);
assert.deepEqual(rule("20260101", "FREQ=SECONDLY", "2026-01-01", "2026-01-05"), ["2026-01-01"]);
// Left out, moved to another day, called off.
const weekly = event("DTSTART:20261201T100000", "RRULE:FREQ=WEEKLY", "EXDATE:20261208T100000");
assert.deepEqual(days(weekly + "\n" + event("DTSTART:20261216T120000", "RECURRENCE-ID:20261215T100000"), "2026-12-01", "2026-12-22"), ["2026-12-01", "2026-12-16", "2026-12-22"]);
assert.deepEqual(days(event("DTSTART:20261201T100000", "STATUS:CANCELLED"), "2026-12-01", "2026-12-02"), []);
// One that began long before the time asked for and still goes on.
const trip = ics.expand(ics.parse(event("DTSTART;VALUE=DATE:20261201", "DTEND;VALUE=DATE:20261231")), at("2026-12-20"), at("2026-12-20"));
assert.deepEqual([name(trip[0].start.day), name(trip[0].end.day), trip[0].start.whole], ["2026-12-01", "2026-12-31", true]);
console.log("ics: ok");
