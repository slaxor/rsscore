// SPDX-License-Identifier: GPL-3.0-only
//! LilyPond files, rsscore's own format: writing a score, and reading the
//! part of LilyPond rsscore understands. Notes are written with absolute
//! pitches, every duration spelled out and a bar check at every bar, so
//! the file stays easy to read and to edit by hand; reading also takes
//! `\relative`, carried durations, variables and multi-bar rests.
//! Anything else is refused with its line, so nothing is lost silently.

use std::collections::HashMap;
use std::fmt::{self, Write};

use crate::music::{Clef, Duration, Event, Key, Pitch, STEP_NAMES, Score, Staff, Time};

/// The LilyPond version files are written for.
pub const VERSION: &str = "2.24.0";

// Writing.

/// The score as a LilyPond file.
pub fn write(score: &Score) -> String {
    let mut out = format!("\\version \"{VERSION}\"\n\n");
    if !score.header.is_empty() {
        out.push_str("\\header {\n");
        for (name, value) in &score.header {
            let _ = writeln!(out, "  {name} = {}", quoted(value));
        }
        out.push_str("}\n\n");
    }
    out.push_str("\\score {\n");
    let several = score.staves.len() > 1;
    let indent = if several { "    " } else { "  " };
    if several {
        let group = if score.piano { "\\new PianoStaff " } else { "" };
        let _ = writeln!(out, "  {group}<<");
    }
    let bars = score.bar_times();
    for staff in &score.staves {
        write_staff(&mut out, staff, indent, &bars);
    }
    if several {
        out.push_str("  >>\n");
    }
    out.push_str("  \\layout { }\n}\n");
    out
}

fn write_staff(out: &mut String, staff: &Staff, indent: &str, bars: &[u32]) {
    let with = if staff.name.is_empty() {
        String::new()
    } else {
        format!("\\with {{ instrumentName = {} }} ", quoted(&staff.name))
    };
    let _ = writeln!(out, "{indent}\\new Staff {with}{{");
    let mut line = String::new();
    let mut t = 0;
    for event in &staff.events {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&event_text(event));
        t += event.ticks();
        if event.ticks() > 0 && bars.contains(&t) {
            let _ = writeln!(out, "{indent}  {line} |");
            line.clear();
        }
    }
    if !line.is_empty() {
        line.push(' ');
    }
    let _ = writeln!(out, "{indent}  {line}\\bar \"|.\"");
    let _ = writeln!(out, "{indent}}}");
}

fn event_text(event: &Event) -> String {
    match event {
        Event::Note {
            pitches,
            duration,
            tie,
        } => {
            let tie = if *tie { " ~" } else { "" };
            match pitches.as_slice() {
                [one] => format!("{}{}{tie}", pitch_text(*one), duration.lily()),
                many => {
                    let inside: Vec<String> = many.iter().map(|p| pitch_text(*p)).collect();
                    format!("<{}>{}{tie}", inside.join(" "), duration.lily())
                }
            }
        }
        Event::Rest(d) => format!("r{}", d.lily()),
        Event::Clef(c) => format!("\\clef {}", c.name()),
        Event::Key(k) => {
            let mode = if k.minor { "minor" } else { "major" };
            format!("\\key {} \\{mode}", name_text(k.tonic()))
        }
        Event::Time(t) => format!("\\time {}/{}", t.beats, t.unit),
    }
}

/// A pitch as LilyPond writes it absolutely: `cis''`, `bes,`.
pub fn pitch_text(p: Pitch) -> String {
    let marks = if p.octave >= 0 { "'" } else { "," };
    format!(
        "{}{}",
        name_text(p),
        marks.repeat(usize::from(p.octave.unsigned_abs()))
    )
}

/// The note name without octave: `c`, `fis`, `ees`, `aeses`.
fn name_text(p: Pitch) -> String {
    let suffix = match p.alter {
        2 => "isis",
        1 => "is",
        -1 => "es",
        -2 => "eses",
        _ => "",
    };
    format!("{}{suffix}", STEP_NAMES[usize::from(p.step % 7)])
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

// Reading.

/// An absolute pitch from its name: `fis`, `bes'`.
pub fn read_pitch(text: &str) -> Option<Pitch> {
    let parser = Parser {
        tokens: Vec::new(),
        at: 0,
        variables: HashMap::new(),
        end_line: 1,
    };
    parser.absolute_pitch(text.trim()).ok()
}

/// Why a file could not be read, and where.
#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub msg: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.msg)
    }
}

impl std::error::Error for Error {}

/// Reads a LilyPond file.
pub fn read(src: &str) -> Result<Score, Error> {
    let tokens = tokens(src)?;
    let mut p = Parser {
        tokens,
        at: 0,
        variables: HashMap::new(),
        end_line: src.lines().count().max(1),
    };
    p.file()
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    Command(String),
    Word(String),
    Str(String),
    Sym(&'static str),
}

const SYMBOLS: [&str; 10] = ["<<", ">>", "{", "}", "<", ">", "~", "|", "=", "/"];

fn tokens(src: &str) -> Result<Vec<(Tok, usize)>, Error> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line) = (0, 1);
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    while i < chars.len() {
        let c = chars[i];
        let start_line = line;
        match c {
            '\n' => {
                line += 1;
                i += 1;
            }
            c if c.is_whitespace() => i += 1,
            '%' if at(i + 1) == '{' => {
                while i < chars.len() && !(chars[i] == '%' && at(i + 1) == '}') {
                    line += usize::from(chars[i] == '\n');
                    i += 1;
                }
                i += 2;
            }
            '%' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '"' => {
                let mut s = String::new();
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                    }
                    line += usize::from(chars[i] == '\n');
                    s.push(chars[i]);
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(Error {
                        line: start_line,
                        msg: "string without its closing quote".into(),
                    });
                }
                i += 1;
                out.push((Tok::Str(s), start_line));
            }
            '\\' => {
                let mut name = String::new();
                i += 1;
                while at(i).is_ascii_alphabetic()
                    || (at(i) == '-' && at(i + 1).is_ascii_alphabetic())
                {
                    name.push(chars[i]);
                    i += 1;
                }
                out.push((Tok::Command(name), start_line));
            }
            _ => {
                let two: String = chars[i..chars.len().min(i + 2)].iter().collect();
                if let Some(sym) = SYMBOLS.iter().find(|s| two.starts_with(**s)) {
                    out.push((Tok::Sym(sym), start_line));
                    i += sym.len();
                    continue;
                }
                let mut word = String::new();
                while i < chars.len()
                    && !chars[i].is_whitespace()
                    && !"{}<>~|=/\"%\\".contains(chars[i])
                {
                    word.push(chars[i]);
                    i += 1;
                }
                if word.is_empty() {
                    return Err(Error {
                        line,
                        msg: format!("unexpected {c:?}"),
                    });
                }
                out.push((Tok::Word(word), start_line));
            }
        }
    }
    Ok(out)
}

/// Music as written, before it becomes staves.
#[derive(Clone, Debug)]
enum Music {
    Seq(Vec<Event>),
    Par(Vec<Music>),
    Staff(String, Box<Music>),
    Piano(Box<Music>),
}

struct Parser {
    tokens: Vec<(Tok, usize)>,
    at: usize,
    variables: HashMap<String, Music>,
    /// The last line, where errors at the end of the file are.
    end_line: usize,
}

/// How notes are read: absolute, or relative to the one before.
#[derive(Clone, Copy)]
struct Mode {
    relative: Option<Pitch>,
    duration: Duration,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.at).map(|(t, _)| t)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.tokens.get(self.at).map(|(t, _)| t.clone());
        self.at += 1;
        t
    }

    fn line(&self) -> usize {
        self.tokens.get(self.at).map_or(self.end_line, |(_, l)| *l)
    }

    fn error<T>(&self, msg: impl Into<String>) -> Result<T, Error> {
        Err(Error {
            line: self.line(),
            msg: msg.into(),
        })
    }

    fn expect(&mut self, sym: &str) -> Result<(), Error> {
        match self.next() {
            Some(Tok::Sym(s)) if s == sym => Ok(()),
            other => {
                self.at -= 1;
                self.error(format!(
                    "expected {sym}, found {}",
                    describe(other.as_ref())
                ))
            }
        }
    }

    fn string(&mut self) -> Result<String, Error> {
        match self.next() {
            Some(Tok::Str(s) | Tok::Word(s)) => Ok(s),
            other => {
                self.at -= 1;
                self.error(format!(
                    "expected a string, found {}",
                    describe(other.as_ref())
                ))
            }
        }
    }

    fn file(&mut self) -> Result<Score, Error> {
        let mut score = Score {
            header: Vec::new(),
            staves: Vec::new(),
            piano: false,
        };
        let mut music = None;
        while let Some(tok) = self.next() {
            match tok {
                Tok::Command(c) if c == "version" => {
                    self.string()?;
                }
                Tok::Command(c) if c == "language" => {
                    let language = self.string()?;
                    if language != "nederlands" {
                        return self.error(format!("only Dutch note names so far, not {language}"));
                    }
                }
                Tok::Command(c) if c == "header" => score.header = self.header()?,
                Tok::Command(c) if c == "score" => music = Some(self.score()?),
                Tok::Command(c) if matches!(c.as_str(), "paper" | "layout" | "midi") => {
                    self.skip_block()?;
                }
                Tok::Word(name) if self.peek() == Some(&Tok::Sym("=")) => {
                    self.next();
                    let value = self.music(Mode::absolute())?;
                    self.variables.insert(name, value);
                }
                _ => {
                    self.at -= 1;
                    music = Some(self.music(Mode::absolute())?);
                }
            }
        }
        let Some(music) = music else {
            return self.error("no music in the file");
        };
        let (staves, piano) = staves(music).map_err(|msg| Error { line: 1, msg })?;
        score.staves = staves;
        score.piano = piano;
        Ok(score)
    }

    fn header(&mut self) -> Result<Vec<(String, String)>, Error> {
        self.expect("{")?;
        let mut fields = Vec::new();
        loop {
            match self.next() {
                Some(Tok::Sym("}")) => return Ok(fields),
                Some(Tok::Word(name)) => {
                    self.expect("=")?;
                    let value = self.string()?;
                    fields.push((name, value));
                }
                other => {
                    self.at -= 1;
                    return self.error(format!("header: unexpected {}", describe(other.as_ref())));
                }
            }
        }
    }

    fn score(&mut self) -> Result<Music, Error> {
        self.expect("{")?;
        let music = self.music(Mode::absolute())?;
        loop {
            match self.next() {
                Some(Tok::Sym("}")) => return Ok(music),
                Some(Tok::Command(c)) if matches!(c.as_str(), "layout" | "midi") => {
                    self.skip_block()?;
                }
                other => {
                    self.at -= 1;
                    return self.error(format!("score: unexpected {}", describe(other.as_ref())));
                }
            }
        }
    }

    /// Skips a `{ ... }` block, nested ones included.
    fn skip_block(&mut self) -> Result<(), Error> {
        self.expect("{")?;
        let mut depth = 1;
        while depth > 0 {
            match self.next() {
                Some(Tok::Sym("{")) => depth += 1,
                Some(Tok::Sym("}")) => depth -= 1,
                Some(_) => {}
                None => return self.error("block without its closing }"),
            }
        }
        Ok(())
    }

    fn music(&mut self, mut mode: Mode) -> Result<Music, Error> {
        match self.next() {
            Some(Tok::Sym("{")) => {
                let mut events = Vec::new();
                self.sequence(&mut events, &mut mode)?;
                Ok(Music::Seq(events))
            }
            Some(Tok::Sym("<<")) => {
                let mut parts = Vec::new();
                while self.peek() != Some(&Tok::Sym(">>")) {
                    if self.peek().is_none() {
                        return self.error("<< without its >>");
                    }
                    parts.push(self.music(mode)?);
                }
                self.next();
                Ok(Music::Par(parts))
            }
            Some(Tok::Command(c)) if c == "new" => {
                let context = self.string()?;
                let name = if self.peek() == Some(&Tok::Command("with".into())) {
                    self.next();
                    self.with()?
                } else {
                    String::new()
                };
                let inner = Box::new(self.music(mode)?);
                match context.as_str() {
                    "Staff" => Ok(Music::Staff(name, inner)),
                    "PianoStaff" | "GrandStaff" => Ok(Music::Piano(inner)),
                    "StaffGroup" | "ChoirStaff" => Ok(*inner),
                    other => self.error(format!("\\new {other} is not supported yet")),
                }
            }
            Some(Tok::Command(c)) if c == "relative" || c == "fixed" => {
                let from = if matches!(self.peek(), Some(Tok::Word(_))) {
                    let Some(Tok::Word(w)) = self.next() else {
                        unreachable!("peeked a word")
                    };
                    self.absolute_pitch(&w)?
                } else {
                    Pitch::new(3, 0, 0)
                };
                let relative = (c == "relative").then_some(from);
                let fixed = Mode {
                    relative,
                    duration: mode.duration,
                };
                if c == "fixed" {
                    return self.fixed(from, fixed);
                }
                self.music(fixed)
            }
            Some(Tok::Command(name)) if self.variables.contains_key(&name) => {
                Ok(self.variables[&name].clone())
            }
            other => {
                self.at -= 1;
                self.error(format!(
                    "expected music, found {}",
                    describe(other.as_ref())
                ))
            }
        }
    }

    /// `\fixed c' { ... }`: absolute pitches shifted by an octave count.
    fn fixed(&mut self, from: Pitch, mode: Mode) -> Result<Music, Error> {
        let Music::Seq(events) = self.music(Mode {
            relative: None,
            ..mode
        })?
        else {
            return self.error("\\fixed takes a { } sequence");
        };
        let shift = |p: Pitch| Pitch {
            octave: p.octave + from.octave,
            ..p
        };
        let events = events
            .into_iter()
            .map(|e| match e {
                Event::Note {
                    pitches,
                    duration,
                    tie,
                } => Event::Note {
                    pitches: pitches.into_iter().map(shift).collect(),
                    duration,
                    tie,
                },
                other => other,
            })
            .collect();
        Ok(Music::Seq(events))
    }

    /// `\with { instrumentName = "..." }`: the name, other settings refused.
    fn with(&mut self) -> Result<String, Error> {
        self.expect("{")?;
        let mut name = String::new();
        loop {
            match self.next() {
                Some(Tok::Sym("}")) => return Ok(name),
                Some(Tok::Word(w)) if w == "instrumentName" => {
                    self.expect("=")?;
                    name = self.string()?;
                }
                other => {
                    self.at -= 1;
                    return self.error(format!(
                        "\\with: {} is not supported yet",
                        describe(other.as_ref())
                    ));
                }
            }
        }
    }

    /// Events up to the closing `}`, nested sequences flattened.
    fn sequence(&mut self, events: &mut Vec<Event>, mode: &mut Mode) -> Result<(), Error> {
        loop {
            match self.next() {
                Some(Tok::Sym("}")) => return Ok(()),
                Some(Tok::Sym("{")) => self.sequence(events, mode)?,
                Some(Tok::Sym("|")) => {}
                Some(Tok::Sym("~")) => match events.last_mut() {
                    Some(Event::Note { tie, .. }) => *tie = true,
                    _ => return self.error("~ without a note before it"),
                },
                Some(Tok::Sym("<")) => events.push(self.chord(mode)?),
                Some(Tok::Word(w)) => events.extend(self.note_or_rest(&w, mode)?),
                Some(Tok::Command(c)) => self.command(&c, events, mode)?,
                None => return self.error("{ without its }"),
                Some(other) => {
                    self.at -= 1;
                    return self.error(format!("unexpected {}", describe(Some(&other))));
                }
            }
        }
    }

    fn command(&mut self, c: &str, events: &mut Vec<Event>, mode: &mut Mode) -> Result<(), Error> {
        match c {
            "clef" => {
                let name = self.string()?;
                match Clef::parse(&name) {
                    Some(clef) => events.push(Event::Clef(clef)),
                    None => return self.error(format!("the {name} clef is not supported yet")),
                }
            }
            "key" => {
                let Some(Tok::Word(w)) = self.next() else {
                    return self.error("\\key needs a note name");
                };
                let tonic = self.absolute_pitch(&w)?;
                let minor = match self.next() {
                    Some(Tok::Command(m)) if m == "major" => false,
                    Some(Tok::Command(m)) if m == "minor" => true,
                    _ => return self.error("\\key needs \\major or \\minor"),
                };
                match Key::of(tonic, minor) {
                    Some(key) => events.push(Event::Key(key)),
                    None => return self.error(format!("no key signature for {w}")),
                }
            }
            "time" => {
                let (Some(Tok::Word(beats)), Some(Tok::Sym("/")), Some(Tok::Word(unit))) =
                    (self.next(), self.next(), self.next())
                else {
                    return self.error("\\time needs n/d");
                };
                match (beats.parse(), unit.parse()) {
                    (Ok(beats), Ok(unit @ (1 | 2 | 4 | 8 | 16 | 32))) if beats > 0 => {
                        events.push(Event::Time(Time { beats, unit }));
                    }
                    _ => {
                        return self
                            .error(format!("\\time {beats}/{unit} is not a time signature"));
                    }
                }
            }
            "bar" => {
                self.string()?;
            }
            name if self.variables.contains_key(name) => match self.variables[name].clone() {
                Music::Seq(inner) => events.extend(inner),
                _ => return self.error(format!("\\{name} is not a sequence")),
            },
            "relative" | "fixed" => {
                self.at -= 1;
                let Music::Seq(inner) = self.music(*mode)? else {
                    return self.error("expected a { } sequence");
                };
                events.extend(inner);
            }
            other => return self.error(format!("\\{other} is not supported yet")),
        }
        Ok(())
    }

    fn chord(&mut self, mode: &mut Mode) -> Result<Event, Error> {
        let mut pitches = Vec::new();
        let mut reference = mode.relative;
        loop {
            match self.next() {
                Some(Tok::Sym(">")) => break,
                Some(Tok::Word(w)) => {
                    let (pitch, rest) = self.pitch(&w, reference)?;
                    if !rest.is_empty() {
                        return self.error(format!("{w}: durations go after the chord"));
                    }
                    if mode.relative.is_some() {
                        reference = Some(pitch);
                    }
                    pitches.push(pitch);
                }
                other => {
                    self.at -= 1;
                    return self.error(format!("chord: unexpected {}", describe(other.as_ref())));
                }
            }
        }
        if pitches.is_empty() {
            return self.error("empty chord");
        }
        if mode.relative.is_some() {
            mode.relative = pitches.first().copied();
        }
        let duration = match self.peek() {
            Some(Tok::Word(w)) if w.starts_with(|c: char| c.is_ascii_digit()) => {
                let w = w.clone();
                self.next();
                self.duration(&w)?.0
            }
            _ => mode.duration,
        };
        mode.duration = duration;
        Ok(Event::Note {
            pitches,
            duration,
            tie: false,
        })
    }

    /// A note, a rest, or several rests for `R1*4`.
    fn note_or_rest(&mut self, w: &str, mode: &mut Mode) -> Result<Vec<Event>, Error> {
        let first = w.chars().next().unwrap_or(' ');
        if matches!(first, 'r' | 'R' | 's') && !w.starts_with("re") {
            let (duration, times) = match &w[1..] {
                "" => (mode.duration, 1),
                d => self.duration(d)?,
            };
            mode.duration = duration;
            return Ok(vec![Event::Rest(duration); times]);
        }
        let (pitch, rest) = self.pitch(w, mode.relative)?;
        let duration = match rest {
            "" => mode.duration,
            d => {
                let (duration, times) = self.duration(d)?;
                if times != 1 {
                    return self.error(format!("{w}: only rests repeat with *"));
                }
                duration
            }
        };
        if mode.relative.is_some() {
            mode.relative = Some(pitch);
        }
        mode.duration = duration;
        Ok(vec![Event::Note {
            pitches: vec![pitch],
            duration,
            tie: false,
        }])
    }

    fn absolute_pitch(&self, w: &str) -> Result<Pitch, Error> {
        match self.pitch(w, None)? {
            (p, "") => Ok(p),
            _ => self.error(format!("{w} is not a pitch")),
        }
    }

    /// The pitch at the start of `w`, relative to `reference` if given,
    /// and what follows it.
    fn pitch<'w>(&self, w: &'w str, reference: Option<Pitch>) -> Result<(Pitch, &'w str), Error> {
        let letters = w.find(|c: char| !c.is_ascii_lowercase()).unwrap_or(w.len());
        let (name, rest) = w.split_at(letters);
        let Some((step, alter)) = note_name(name) else {
            return self.error(format!("{w}: unknown note name"));
        };
        let marks = rest
            .find(|c| !matches!(c, '\'' | ',' | '!' | '?'))
            .unwrap_or(rest.len());
        let (octave_marks, rest) = rest.split_at(marks);
        let shift =
            octave_marks.matches('\'').count() as i8 - octave_marks.matches(',').count() as i8;
        let pitch = match reference {
            Some(r) => {
                let near = Pitch::nearest(step, r);
                Pitch::new(step, alter, near.octave + shift)
            }
            None => Pitch::new(step, alter, shift),
        };
        Ok((pitch, rest))
    }

    /// `4.`, `8..`, `1*3`: the value and how many times.
    fn duration(&self, d: &str) -> Result<(Duration, usize), Error> {
        let (value, times) = d.split_once('*').unwrap_or((d, "1"));
        let digits = value
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(value.len());
        let (number, dots) = value.split_at(digits);
        let log = match number {
            "1" => 0,
            "2" => 1,
            "4" => 2,
            "8" => 3,
            "16" => 4,
            "32" => 5,
            _ => return self.error(format!("{d}: unsupported duration")),
        };
        let times = times.parse().ok().filter(|&t: &usize| t > 0);
        match (dots.chars().all(|c| c == '.') && dots.len() <= 2, times) {
            (true, Some(times)) => Ok((Duration::new(log, dots.len() as u8), times)),
            _ => self.error(format!("{d}: unsupported duration")),
        }
    }
}

impl Mode {
    fn absolute() -> Mode {
        Mode {
            relative: None,
            duration: Duration::QUARTER,
        }
    }
}

/// Step and alteration of a Dutch note name: `c`, `fis`, `ees`, `es`,
/// `as`, `beses`.
fn note_name(name: &str) -> Option<(u8, i8)> {
    let mut chars = name.chars();
    let letter = chars.next()?;
    let step = STEP_NAMES.iter().position(|&n| n == letter)? as u8;
    let alter = match (letter, chars.as_str()) {
        (_, "") => 0,
        (_, "is") => 1,
        (_, "isis") => 2,
        ('e' | 'a', "s" | "es") => -1,
        ('e' | 'a', "ses" | "eses") => -2,
        (_, "es") => -1,
        (_, "eses") => -2,
        _ => return None,
    };
    Some((step, alter))
}

/// Staves from the music, and whether they are one piano's.
fn staves(music: Music) -> Result<(Vec<Staff>, bool), String> {
    match music {
        Music::Seq(events) => Ok((
            vec![Staff {
                name: String::new(),
                events,
            }],
            false,
        )),
        Music::Staff(name, inner) => match *inner {
            Music::Seq(events) => Ok((vec![Staff { name, events }], false)),
            _ => Err("several voices in one staff are not supported yet".into()),
        },
        Music::Piano(inner) => staves(*inner).map(|(s, _)| (s, true)),
        Music::Par(parts) => {
            let mut all = Vec::new();
            let mut piano = false;
            for part in parts {
                if matches!(part, Music::Seq(_)) {
                    return Err("several voices in one staff are not supported yet".into());
                }
                let (staves, p) = staves(part)?;
                all.extend(staves);
                piano |= p;
            }
            Ok((all, piano))
        }
    }
}

fn describe(t: Option<&Tok>) -> String {
    match t {
        None => "the end of the file".into(),
        Some(Tok::Command(c)) => format!("\\{c}"),
        Some(Tok::Word(w)) => w.clone(),
        Some(Tok::Str(s)) => format!("\"{s}\""),
        Some(Tok::Sym(s)) => (*s).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(step: u8, alter: i8, octave: i8, log: u8) -> Event {
        Event::Note {
            pitches: vec![Pitch::new(step, alter, octave)],
            duration: Duration::new(log, 0),
            tie: false,
        }
    }

    fn events_of(src: &str) -> Vec<Event> {
        let score = read(src).unwrap_or_else(|e| panic!("{src}: {e}"));
        score.staves[0].events.clone()
    }

    #[test]
    fn pitch_names() {
        let cases = [
            (Pitch::new(0, 0, 1), "c'"),
            (Pitch::new(3, 1, 2), "fis''"),
            (Pitch::new(2, -1, 0), "ees"),
            (Pitch::new(5, -2, -1), "aeses,"),
            (Pitch::new(6, -1, -2), "bes,,"),
        ];
        for (pitch, text) in cases {
            assert_eq!(pitch_text(pitch), text);
            let (read, rest) = Parser {
                tokens: Vec::new(),
                at: 0,
                variables: HashMap::new(),
                end_line: 1,
            }
            .pitch(text, None)
            .expect("a pitch");
            assert_eq!((read, rest), (pitch, ""), "{text}");
        }
        assert_eq!(note_name("es"), Some((2, -1)));
        assert_eq!(note_name("as"), Some((5, -1)));
        assert_eq!(note_name("h"), None);
    }

    #[test]
    fn absolute_notes_with_carried_durations() {
        let cases = [
            (
                "{ c'4 d' e'8. f'16 }",
                vec![
                    note(0, 0, 1, 2),
                    note(1, 0, 1, 2),
                    Event::Note {
                        pitches: vec![Pitch::new(2, 0, 1)],
                        duration: Duration::new(3, 1),
                        tie: false,
                    },
                    note(3, 0, 1, 4),
                ],
            ),
            (
                "{ r2 R1*2 }",
                vec![
                    Event::Rest(Duration::new(1, 0)),
                    Event::Rest(Duration::new(0, 0)),
                    Event::Rest(Duration::new(0, 0)),
                ],
            ),
            (
                "{ <c' e' g'>2 ~ <c' e' g'> }",
                vec![
                    Event::Note {
                        pitches: vec![
                            Pitch::new(0, 0, 1),
                            Pitch::new(2, 0, 1),
                            Pitch::new(4, 0, 1),
                        ],
                        duration: Duration::new(1, 0),
                        tie: true,
                    },
                    Event::Note {
                        pitches: vec![
                            Pitch::new(0, 0, 1),
                            Pitch::new(2, 0, 1),
                            Pitch::new(4, 0, 1),
                        ],
                        duration: Duration::new(1, 0),
                        tie: false,
                    },
                ],
            ),
        ];
        for (src, want) in cases {
            assert_eq!(events_of(src), want, "{src}");
        }
    }

    #[test]
    fn relative_notes_go_to_the_nearest_octave() {
        let cases = [
            (
                "\\relative c' { c d e f g a b c }",
                vec![1, 1, 1, 1, 1, 1, 1, 2],
            ),
            ("\\relative c'' { c g c, }", vec![2, 1, 1]),
            ("\\relative { f c' }", vec![0, 1]),
            ("\\relative c' { <c e g> c }", vec![1, 1]),
        ];
        for (src, octaves) in cases {
            let got: Vec<i8> = events_of(src)
                .iter()
                .filter_map(|e| match e {
                    Event::Note { pitches, .. } => Some(pitches[0].octave),
                    _ => None,
                })
                .collect();
            assert_eq!(got, octaves, "{src}");
        }
    }

    #[test]
    fn clefs_keys_times_and_variables() {
        let src = "melody = \\relative c'' { \\clef bass \\key bes \\major \\time 3/4 g4 }\n\
                   \\score { \\new Staff \\melody \\layout { } }";
        assert_eq!(
            events_of(src),
            vec![
                Event::Clef(Clef::Bass),
                Event::Key(Key {
                    fifths: -2,
                    minor: false
                }),
                Event::Time(Time { beats: 3, unit: 4 }),
                note(4, 0, 1, 2),
            ]
        );
    }

    #[test]
    fn refusals_name_the_line() {
        let cases = [
            ("{ c'4\n  \\slurUp d' }", 2, "\\slurUp is not supported yet"),
            ("{ c'4 d'3 }", 1, "3: unsupported duration"),
            (
                "\\language \"deutsch\" { h }",
                1,
                "only Dutch note names so far, not deutsch",
            ),
            (
                "<< { c' } { e' } >>",
                1,
                "several voices in one staff are not supported yet",
            ),
            ("{ c'4\n\n", 2, "{ without its }"),
        ];
        for (src, line, msg) in cases {
            assert_eq!(
                read(src),
                Err(Error {
                    line,
                    msg: msg.into()
                }),
                "{src}"
            );
        }
    }

    #[test]
    fn written_scores_read_back() {
        let mut score = Score {
            header: vec![
                ("title".into(), "Ode \"to\" joy".into()),
                ("composer".into(), "L. v. B.".into()),
            ],
            staves: vec![
                Staff {
                    name: "Right".into(),
                    events: vec![
                        Event::Clef(Clef::Treble),
                        Event::Key(Key {
                            fifths: 2,
                            minor: false,
                        }),
                        Event::Time(Time { beats: 3, unit: 4 }),
                        note(5, 1, 1, 2),
                        Event::Note {
                            pitches: vec![Pitch::new(0, 1, 2), Pitch::new(2, 0, 2)],
                            duration: Duration::new(1, 0),
                            tie: true,
                        },
                        Event::Note {
                            pitches: vec![Pitch::new(0, 1, 2), Pitch::new(2, 0, 2)],
                            duration: Duration::new(1, 1),
                            tie: false,
                        },
                    ],
                },
                Staff {
                    name: String::new(),
                    events: vec![
                        Event::Clef(Clef::Bass),
                        Event::Rest(Duration::new(1, 1)),
                        note(1, 0, -1, 2),
                    ],
                },
            ],
            piano: true,
        };
        let text = write(&score);
        assert!(text.contains("\\new PianoStaff <<"), "{text}");
        assert!(text.contains(" ais'4 <cis'' e''>2 ~ |"), "{text}");
        assert_eq!(read(&text), Ok(score.clone()), "{text}");
        score.staves.truncate(1);
        score.piano = false;
        assert_eq!(read(&write(&score)), Ok(score));
    }
}
