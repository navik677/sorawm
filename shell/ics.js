.pragma library
// Reads iCalendar files (RFC 5545): what a calendar of appointments needs of it.
// Days are numbers since 1970; times are what the clock on the wall shows in `zone`:
// null is here, "UTC", or a name like "Europe/Kyiv".

function day(year, month, date) { return Math.round(Date.UTC(year, month - 1, date) / 86400000); }
function parts(number) {
    const date = new Date(number * 86400000);
    return { year: date.getUTCFullYear(), month: date.getUTCMonth() + 1, date: date.getUTCDate(), week: (date.getUTCDay() + 6) % 7 };
}
function plain(text) { return text.replace(/\\n/gi, "\n").replace(/\\([\\;,])/g, "$1").trim(); }

/// "20261223T140000" -> { day, seconds, zone, whole }
function when(value, options) {
    const found = /^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)(\d\d)?(Z)?)?$/.exec(value.trim());
    if (!found) return null;
    const zone = found[7] ? "UTC" : /^[A-Za-z0-9_+\-]+(\/[A-Za-z0-9_+\-]+)*$/.test(options.TZID || "") ? options.TZID : null;
    return {
        day: day(+found[1], +found[2], +found[3]),
        seconds: found[4] ? +found[4] * 3600 + +found[5] * 60 + +(found[6] || 0) : 0,
        zone: found[4] ? zone : null,
        whole: !found[4]
    };
}
function same(a, b) { return a.day === b.day && a.seconds === b.seconds; }

function rule(text) {
    const found = {};
    for (const part of text.split(";")) {
        const at = part.indexOf("=");
        if (at > 0) found[part.slice(0, at).toUpperCase()] = part.slice(at + 1);
    }
    const numbers = name => found[name] ? found[name].split(",").map(Number).filter(number => number) : [];
    const until = found.UNTIL ? when(found.UNTIL, {}) : null;
    return {
        every: found.FREQ, interval: Math.max(1, parseInt(found.INTERVAL) || 1), count: parseInt(found.COUNT) || 0, until: until,
        months: numbers("BYMONTH"), dates: numbers("BYMONTHDAY"), pick: numbers("BYSETPOS"),
        week: (found.BYDAY || "").split(",").map(text => /^([+-]?\d+)?(MO|TU|WE|TH|FR|SA|SU)$/.exec(text.trim())).filter(part => part)
            .map(part => ({ nth: +(part[1] || 0), day: ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].indexOf(part[2]) }))
    };
}

/// Every VEVENT of any number of calendars in one text.
function parse(text) {
    const events = [];
    let event = null, inside = 0;
    // A line that starts with a space goes on with the one before.
    for (const line of text.replace(/\r/g, "").replace(/\n[ \t]/g, "").split("\n")) {
        const found = /^([A-Za-z-]+)((?:;[A-Za-z-]+=(?:"[^"]*"|[^;:"]*))*):(.*)$/.exec(line);
        if (!found) continue;
        const name = found[1].toUpperCase(), value = found[3];
        if (name === "BEGIN") {
            if (value === "VEVENT") { event = { title: "", place: "", id: "", start: null, end: null, rule: null, not: [], also: [], instead: null }; inside = 0; }
            else if (event) inside++;
            continue;
        }
        if (name === "END") {
            if (value === "VEVENT") { if (event && event.start) events.push(event); event = null; }
            else if (event) inside--;
            continue;
        }
        // An alarm inside an event has a text of its own.
        if (!event || inside) continue;
        const options = {};
        for (const option of found[2].match(/[^;=]+=(?:"[^"]*"|[^;]*)/g) || []) {
            const at = option.indexOf("=");
            options[option.slice(0, at).toUpperCase()] = option.slice(at + 1).replace(/"/g, "");
        }
        if (name === "SUMMARY") event.title = plain(value);
        else if (name === "LOCATION") event.place = plain(value);
        else if (name === "UID") event.id = value;
        else if (name === "STATUS") event.cancelled = value.toUpperCase() === "CANCELLED";
        else if (name === "DTSTART") event.start = when(value, options);
        else if (name === "DTEND") event.end = when(value, options);
        else if (name === "DURATION") event.lasts = length(value);
        else if (name === "RRULE") event.rule = rule(value);
        else if (name === "RECURRENCE-ID") event.instead = when(value, options);
        else if (name === "EXDATE" || name === "RDATE")
            for (const one of value.split(",")) { const time = when(one, options); if (time) event[name === "EXDATE" ? "not" : "also"].push(time); }
    }
    return events;
}
function length(text) {
    const found = /^\+?P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$/.exec(text.trim());
    return found ? (+(found[1] || 0) * 7 + +(found[2] || 0)) * 86400 + +(found[3] || 0) * 3600 + +(found[4] || 0) * 60 + +(found[5] || 0) : 0;
}

/// The days of one month that a rule means.
function ofMonth(rule, year, month, first) {
    const begin = day(year, month, 1), size = day(month === 12 ? year + 1 : year, month === 12 ? 1 : month + 1, 1) - begin;
    if (!rule.dates.length && !rule.week.length) return first.date <= size ? [begin + first.date - 1] : [];
    const found = [];
    for (let date = 1; date <= size; date++) {
        if (rule.dates.length && !rule.dates.some(wanted => wanted === date || wanted < 0 && size + wanted + 1 === date)) continue;
        const week = parts(begin + date - 1).week;
        const nth = Math.ceil(date / 7), last = -Math.ceil((size - date + 1) / 7);
        if (rule.week.length && !rule.week.some(wanted => wanted.day === week && (!wanted.nth || wanted.nth === nth || wanted.nth === last))) continue;
        found.push(begin + date - 1);
    }
    return found;
}
/// The days of the nth turn of a rule, in order.
function turn(rule, start, first, n) {
    const step = n * rule.interval;
    if (rule.every === "DAILY") {
        const number = start + step, at = parts(number);
        return (!rule.week.length || rule.week.some(wanted => wanted.day === at.week)) && (!rule.months.length || rule.months.includes(at.month)) ? [number] : [];
    }
    if (rule.every === "WEEKLY") {
        const monday = start - first.week + step * 7;
        const week = rule.week.length ? rule.week.map(wanted => wanted.day).sort((a, b) => a - b) : [first.week];
        return week.map(at => monday + at);
    }
    let found = [];
    if (rule.every === "MONTHLY") {
        const months = first.year * 12 + first.month - 1 + step, month = months % 12 + 1;
        found = rule.months.length && !rule.months.includes(month) ? [] : ofMonth(rule, Math.floor(months / 12), month, first);
    } else if (rule.every === "YEARLY") {
        for (const month of (rule.months.length ? rule.months.slice().sort((a, b) => a - b) : [first.month]))
            found = found.concat(ofMonth(rule, first.year + step, month, first));
    }
    if (rule.pick.length) found = found.filter((number, i) => rule.pick.includes(i + 1) || rule.pick.includes(i - found.length));
    return found;
}
/// The days an event begins on, from `from` up to and with `to`.
function begins(event, from, to) {
    const start = event.start.day, rule = event.rule;
    let found = [];
    if (!rule || !["DAILY", "WEEKLY", "MONTHLY", "YEARLY"].includes(rule.every)) found = [start];
    else {
        const first = parts(start);
        let count = 0;
        // Without a count the turns before the time asked for need not be looked at.
        const days = { DAILY: 1, WEEKLY: 7, MONTHLY: 31, YEARLY: 366 }[rule.every] * rule.interval;
        let n = rule.count ? 0 : Math.max(0, Math.floor((from - start) / days) - 1);
        all: for (let turns = 0; turns < 5000; turns++, n++) {
            // Some turns have no day at all, like a 30th of February.
            const empty = start + (n - 1) * days * 0.9 > to;
            for (const number of turn(rule, start, first, n)) {
                if (number < start) continue;
                if (number > to || rule.until && number > rule.until.day) break all;
                if (rule.until && !rule.until.whole && number === rule.until.day && event.start.seconds > rule.until.seconds && rule.until.zone === event.start.zone) break all;
                found.push(number);
                if (rule.count && ++count >= rule.count) break all;
            }
            if (empty) break;
        }
    }
    return found.concat(event.also.map(time => time.day)).filter((number, i, all) => number >= from && number <= to && all.indexOf(number) === i);
}

/// What takes place from day `from` to day `to`: { title, place, start, end }, where
/// start and end are times as above and may lie a little outside.
function expand(events, from, to) {
    const found = [];
    const changed = {};
    for (const event of events) if (event.instead) (changed[event.id] = changed[event.id] || []).push(event.instead);
    for (const event of events) {
        if (event.cancelled) continue;
        const start = event.start;
        const lasts = event.end ? (event.end.day - start.day) * 86400 + event.end.seconds - start.seconds : event.lasts || (start.whole ? 86400 : 0);
        // A day more on both sides: the zone may move it, and it may last long.
        const long = Math.ceil(Math.max(0, lasts) / 86400);
        for (const number of begins(event, from - 1 - Math.min(long, 366), to + 1)) {
            const time = { day: number, seconds: start.seconds, zone: start.zone, whole: start.whole };
            if (event.not.some(not => not.whole ? not.day === number : same(not, time) || not.zone !== start.zone && not.day === number)) continue;
            if (!event.instead && (changed[event.id] || []).some(other => other.zone === time.zone ? same(other, time) : other.day === number)) continue;
            const end = start.seconds + Math.max(0, lasts);
            found.push({
                title: event.title || "Busy", place: event.place, start: time,
                end: { day: number + Math.floor(end / 86400), seconds: end % 86400, zone: event.end && event.end.zone !== start.zone ? event.end.zone : start.zone, whole: start.whole }
            });
        }
    }
    return found;
}

/// A line for `date -f -`.
function asked(time) {
    const at = parts(time.day), two = number => String(number).padStart(2, "0");
    return (time.zone ? 'TZ="' + time.zone + '" ' : "") + at.year + "-" + two(at.month) + "-" + two(at.date) + " "
        + two(Math.floor(time.seconds / 3600)) + ":" + two(Math.floor(time.seconds % 3600 / 60)) + ":" + two(time.seconds % 60);
}
