//! Aristide sidecar files: instrument-specific configuration in a TOML
//! file next to the sample set, never modifying the set itself.
//!
//! `<set>.aristide.toml` beside `<set>` (e.g. `demo.organ.aristide.toml`)
//! is the first sidecar layer: startup registration and MIDI channel
//! mapping. Voicing, tuning, routing, and effects land here as their
//! engine features arrive (DESIGN.md "Sidecar files").

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SidecarError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidecar {
    /// What to call this organ instead of the name the set declares —
    /// how a set is renamed without touching it. Applies when the set
    /// is loaded as the instrument itself; inside a composite the
    /// composite's own name stands. Empty means the set's own name.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub midi: Midi,
    #[serde(default)]
    pub registration: Registration,
    #[serde(default)]
    pub wind: Wind,
    /// A hand-declared tremulant. `None` (section absent) lets the
    /// set's own `[Tremulant]` definitions stand; writing the section
    /// replaces them with this single instrument-wide one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tremulant: Option<Tremulant>,
    /// Deprecated (2026-09-03): residency, streaming and the load cache
    /// are facts about the machine, kept in the user config and edited
    /// in Preferences. A file that still carries the section is loaded
    /// with a warning and the section ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub samples: Option<SamplesConfig>,
    #[serde(default)]
    pub tuning: TuningConfig,
    #[serde(default)]
    pub reverb: ReverbConfig,
    #[serde(default)]
    pub noises: NoisesConfig,
    /// Absent on existing organs, which fade the end of each release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_end_fade: Option<bool>,
    #[serde(default)]
    pub enclosures: EnclosuresConfig,
    #[serde(default)]
    pub couplers: CouplersConfig,
    #[serde(default)]
    pub routing: RoutingConfig,
    #[serde(default)]
    pub voicing: VoicingConfig,
    /// Stop rules edited in Build, one per stop that is more than its
    /// own pipes from key-down to release.
    #[serde(default, rename = "rule", skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleDef>,
}

/// One stop's rule: what a key press on it sounds. Stops are named as
/// the console shows them, with their manual. `stamps` are the shared
/// timestamps events start and end at, beside the fixed `down` and
/// `up` (0 ms after key-down and key-up). An event without `end`
/// sounds until release.
///
/// ```toml
/// [[rule]]
/// manual = "Grand-orgue"
/// stop = "Théorbe"
/// stamps = [{ id = "t1", anchor = "down", ms = 50.0 }]
///
/// [[rule.event]]
/// manual = "Grand-orgue"
/// stop = "Théorbe"
/// start = "down"
///
/// [[rule.event]]
/// manual = "Positif"
/// stop = "Flûte 4'"
/// rank = "Flûte"           # one rank of it; absent = all of them
/// cents = 1250.0
/// level_db = -3.0
/// start = "down"
/// end = "t1"
///
/// [[rule.event]]
/// manual = "Pédale"         # no stop: press this keyboard, as coupled
/// cents = 300.0
/// start = "down"
///
/// [rule.event.played]      # only keys whose pitch lies in this window
/// low = -900.0
///
/// [rule.event.sounding]    # only while the event itself sounds below
/// high = 2700.0
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleDef {
    pub manual: String,
    pub stop: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stamps: Vec<RuleStampDef>,
    #[serde(default, rename = "event")]
    pub events: Vec<RuleEventDef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleStampDef {
    pub id: String,
    /// `down` or `up`: which key edge the offset counts from.
    pub anchor: String,
    pub ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleEventDef {
    pub manual: String,
    /// Absent: the event presses `manual` itself, as a coupler would.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<String>,
    #[serde(default)]
    pub cents: f64,
    #[serde(default)]
    pub level_db: f64,
    pub start: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played: Option<PitchWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sounding: Option<PitchWindow>,
}

/// A band of pitch, in cents from the organ's own pitch standard (the
/// a′ its pitch reference implies, at 0). Cents, not keys or note
/// names, so the same window means the same thing under any tuning.
/// Either edge may be open; both edges are inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PitchWindow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high: Option<f64>,
}

impl PitchWindow {
    pub fn contains(&self, cents: f64) -> bool {
        self.low.is_none_or(|low| cents >= low) && self.high.is_none_or(|high| cents <= high)
    }
}

/// Audio routing: which stops render onto which output bus, where each
/// bus lands on the interface, and the bus's insert effects. Everything
/// not named stays on the main bus (the first output pair) — a stereo
/// rig never writes this table.
///
/// ```toml
/// [[routing.bus]]
/// name = "chamade"
/// stops = ["Trompette en chamade*"]
/// output = [3, 4]          # 1-based interface channels
/// gain_db = -3.0
/// [routing.bus.delay]      # optional insert: displace or echo
/// ms = 120
/// mix = 1.0
/// dry = 0.0                # dry 0 = the division moves in time
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutingConfig {
    #[serde(default, rename = "bus")]
    pub buses: Vec<BusDef>,
    /// The Route panel's rows: a division's or a stop's own sends,
    /// by speaker group. Anything not listed follows its division, and
    /// a division not listed plays through the main group.
    #[serde(default, rename = "source")]
    pub sources: Vec<SourceRouteDef>,
}

/// One routed source. With `stop`, that stop of the named manual;
/// without, the whole division. `sends` maps speaker-group names (the
/// player's Setup defines them; `Main` is the first output pair) to a
/// level in dB. An empty table is a source routed nowhere.
///
/// ```toml
/// [[routing.source]]
/// manual = "Positif"
/// sends = { Main = 0.0, Rear = -6.0 }
///
/// [[routing.source]]
/// manual = "Positif"
/// stop = "Cornet V"
/// sends = { Rear = 0.0 }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRouteDef {
    pub manual: String,
    #[serde(default)]
    pub stop: Option<String>,
    #[serde(default)]
    pub sends: BTreeMap<String, f64>,
}

/// One routed bus: name patterns pick its members (stops directly, or
/// every stop of named manuals), `output` the 1-based interface channel
/// pair it lands on (omit for the main pair).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusDef {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub stops: Vec<String>,
    #[serde(default)]
    pub manuals: Vec<String>,
    pub output: Option<[u8; 2]>,
    #[serde(default)]
    pub gain_db: f64,
    pub delay: Option<BusDelayDef>,
}

/// A bus's delay insert. `mix` is the wet level, `dry` the undelayed
/// level (1 = echo on top; 0 = the sound itself arrives late), and
/// `feedback` recirculates for repeating echoes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusDelayDef {
    pub ms: f64,
    #[serde(default)]
    pub feedback: f64,
    #[serde(default = "one")]
    pub mix: f64,
    #[serde(default = "one")]
    pub dry: f64,
}

fn one() -> f64 {
    1.0
}

/// Per-pipe voicing adjustments. First resident: speaking delays.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoicingConfig {
    /// Onset (tracker/speaking) delays by stop pattern: every pipe the
    /// stop sounds waits `ms` before speaking — long mechanical runs,
    /// distant chests, or a canon trick per division.
    ///
    /// ```toml
    /// [[voicing.delay]]
    /// stops = ["Montre*"]
    /// ms = 12.5
    /// ```
    #[serde(default, rename = "delay")]
    pub delays: Vec<OnsetDelayDef>,
    /// Level, tone and fine-tuning adjustments by stop pattern — the
    /// fix for one honking stop, one screaming pipe, or a division out
    /// of balance, without touching the set:
    ///
    /// ```toml
    /// [[voicing.adjust]]
    /// stops = ["Trompette*"]
    /// gain_db = -2.5
    /// cents = 1.5
    ///
    /// [[voicing.adjust]]
    /// stops = ["Trompette 8"]
    /// keys = "C2..B2"          # the bass octave alone
    /// gain_db = -4.0
    ///
    /// [[voicing.adjust]]
    /// stops = ["Fourniture IV"]
    /// key = "F#3"              # one pipe
    /// rank = "Tierce"          # one rank of it
    /// brightness_db = -3.0
    /// ```
    #[serde(default, rename = "adjust")]
    pub adjusts: Vec<VoicingAdjustDef>,
}

/// One onset-delay rule.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnsetDelayDef {
    pub stops: Vec<String>,
    pub ms: f64,
}

/// One level/tone/tuning voicing rule. Cents ride the same pitch math
/// as tuning (wind draw and brightness follow the sounding pitch).
///
/// A rule may narrow to part of a stop: `keys`/`key` pick the pipes by
/// the keys that sound them, `rank` picks one rank inside a mixture.
/// A field left out is not "0" — it says nothing, and the pipe keeps
/// what a broader rule gave it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoicingAdjustDef {
    pub stops: Vec<String>,
    /// The keys this rule speaks about, as an inclusive span in
    /// scientific pitch notation (`"C2..B3"`, C4 = middle C) or as raw
    /// key numbers (`"48..59"` — what a microtonal manual's keys are).
    /// A bare note (`"F#3"`) is one key. Absent = every key the stop
    /// answers to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys: Option<String>,
    /// Exactly one key, spelled as a name or a number — the same thing
    /// as a one-key `keys`, in the spelling `[[couplers.define]]` uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<KeySpec>,
    /// One rank inside the stop, by the rank's name — a mixture's
    /// tierce voiced apart from its octaves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain_db: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cents: Option<f64>,
    /// Treble tilt in dB: a one-pole high shelf hinged at the pipe's
    /// 2nd harmonic — the same filter form the wind model breathes the
    /// timbre with and the swell shutters close over. Positive
    /// brightens (more upper work), negative darkens; 0 (and absence)
    /// bypasses the filter exactly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brightness_db: Option<f64>,
    /// The footage the stop should speak at (`16`, `4`, `"2 2/3"`…),
    /// against 8' as unison. The shift is priced like tuning: whole
    /// semitones re-anchor each key to the neighbouring pipe that
    /// really sounds there (a unit-organ extension, not a tape-speed
    /// trick); only the sub-semitone remainder is bent. Absent, the
    /// stop speaks at whatever pitch its samples were cut for.
    ///
    /// A footage is a fact about the whole stop — which rank of pipes
    /// each key draws on — so it is read only on an unnarrowed rule; a
    /// `keys`/`key`/`rank` rule carrying one warns and is ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<FootageSpec>,
}

impl VoicingAdjustDef {
    /// The keys this rule speaks about, inclusive, or `None` for the
    /// whole compass. `Some(Err(…))` is a span that doesn't parse.
    pub fn key_span(&self) -> Option<Result<(i32, i32), String>> {
        match (&self.key, &self.keys) {
            (None, None) => None,
            (Some(key), None) => Some(match key_number(key) {
                Some(key) => Ok((key, key)),
                None => Err(format!("{key:?} is not a key")),
            }),
            (None, Some(text)) => Some(match parse_key_span(text) {
                Some(span) => Ok(span),
                None => Err(format!("{text:?} is not a key or a key span")),
            }),
            (Some(_), Some(_)) => {
                Some(Err("key and keys name the same thing — give one".into()))
            }
        }
    }

    /// Does this rule narrow to less than the whole stop?
    pub fn is_narrowed(&self) -> bool {
        self.key.is_some() || self.keys.is_some() || self.rank.is_some()
    }
}

/// A [`KeySpec`] as an absolute key number. Unlike
/// [`KeySpec::midi_note`] this is not capped at MIDI's 127: a widened
/// or microtonal manual's keys run past it, exactly as `[[manual]]`
/// hex anchors do.
pub fn key_number(key: &KeySpec) -> Option<i32> {
    match key {
        KeySpec::Number(n) => i32::try_from(*n).ok().filter(|&n| n >= 0),
        KeySpec::Name(name) => parse_note_name(name).map(i32::from),
    }
}

/// `"C2..B3"` → (36, 59); `"F#3"` → (54, 54); `"48..59"` → (48, 59).
/// Ends are inclusive — an organist reads "C2 to B3" as both included
/// — and are accepted in either order. Names are the scientific pitch
/// notation the rest of the files use (C4 = middle C); numbers are raw
/// key numbers, which is what a microtonal manual has instead of note
/// names.
pub fn parse_key_span(text: &str) -> Option<(i32, i32)> {
    let text = text.trim();
    let one = |part: &str| -> Option<i32> {
        let part = part.trim();
        match part.parse::<i32>() {
            Ok(number) if number >= 0 => Some(number),
            _ => parse_note_name(part).map(i32::from),
        }
    };
    match text.split_once("..") {
        // "C2..=B3" too: Rust's inclusive spelling reads the same way
        // and costs nothing to accept.
        Some((low, high)) => {
            let (low, high) = (one(low)?, one(high.strip_prefix('=').unwrap_or(high))?);
            Some((low.min(high), low.max(high)))
        }
        None => one(text).map(|key| (key, key)),
    }
}

/// The reverse of [`parse_key_span`], for writers: note names when the
/// span sits inside MIDI's range and the keyboard has note names, raw
/// numbers otherwise (a microtonal manual's keys are numbers).
pub fn format_key_span(span: (i32, i32), named: bool) -> String {
    let spell = |key: i32| match (named, u8::try_from(key)) {
        (true, Ok(key)) if key <= 127 => note_name(key),
        _ => key.to_string(),
    };
    if span.0 == span.1 {
        spell(span.0)
    } else {
        format!("{}..{}", spell(span.0), spell(span.1))
    }
}

/// A stop's footage in a voicing rule: a TOML number (`16`, `2.667`)
/// or a string with the organ builder's fraction spelling (`"2 2/3"`,
/// `"5-1/3"`, `"1 3/5"`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FootageSpec {
    Number(f64),
    Text(String),
}

impl FootageSpec {
    /// The footage in feet, or None for text that names no footage.
    pub fn feet(&self) -> Option<f64> {
        match self {
            FootageSpec::Number(feet) => (*feet > 0.0).then_some(*feet),
            FootageSpec::Text(text) => parse_footage(text),
        }
    }
}

/// "16" → 16.0, "2 2/3" → 8/3, "5-1/3" → 16/3, "2.667" → 2.667. The
/// trailing foot mark (`'` or `′`) is tolerated, as on a stop knob.
pub fn parse_footage(text: &str) -> Option<f64> {
    let text = text.trim().trim_end_matches(['\'', '′']).trim();
    let (whole, frac) = match text.find([' ', '-']) {
        Some(at) if text[..at].chars().all(|c| c.is_ascii_digit()) && text[at + 1..].contains('/') => {
            (text[..at].parse::<f64>().ok()?, &text[at + 1..])
        }
        _ => (0.0, text),
    };
    let value = match frac.split_once('/') {
        Some((num, den)) => {
            let num = num.trim().parse::<f64>().ok()?;
            let den = den.trim().parse::<f64>().ok()?;
            if den <= 0.0 {
                return None;
            }
            num / den
        }
        None => frac.trim().parse::<f64>().ok()?,
    };
    let feet = whole + value;
    (feet.is_finite() && feet > 0.0).then_some(feet)
}

/// The conventional spelling of a footage: whole feet plain ("8"),
/// harmonic fractions the way they're engraved ("2 2/3"), anything
/// else as a decimal.
pub fn format_footage(feet: f64) -> String {
    if (feet - feet.round()).abs() < 1e-4 && feet.round() >= 1.0 {
        return format!("{}", feet.round() as i64);
    }
    for den in [3i64, 5, 7, 9, 2, 4, 6, 8] {
        let scaled = feet * den as f64;
        if (scaled - scaled.round()).abs() < 1e-3 && scaled.round() >= 1.0 {
            let num = scaled.round() as i64;
            let (whole, rem) = (num / den, num % den);
            return if rem == 0 {
                format!("{whole}")
            } else if whole == 0 {
                format!("{rem}/{den}")
            } else {
                format!("{whole} {rem}/{den}")
            };
        }
    }
    format!("{feet:.2}")
}

/// How couplers behave at the edges of a division, and any couplers the
/// user defines on top of the set's own.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CouplersConfig {
    /// Whether a coupled note may be repitched from a neighbouring pipe
    /// when the division it lands on hasn't got that one — a 16'
    /// running off the bottom of a rank, or a coupler into a shorter
    /// compass.
    ///
    /// Off, and this is the important default. Repitching exists to
    /// cover the gap between a sample set's compass and the player's
    /// keyboard; a coupler is not a keyboard, and letting it invent
    /// pipes would change the instrument rather than reach it. Sets
    /// built for the other behaviour (or a piece that wants it) can
    /// turn it on — or a single defined route can, below.
    #[serde(default)]
    pub repitch: bool,
    /// Console names for couplers the sources carry in — the rocker's
    /// engraving, exact original name → what it says here. A coupler
    /// this file defines needs no entry (its `define` name is its own).
    ///
    /// ```toml
    /// [couplers.rename]
    /// "Swell to Great" = "II/I"
    /// ```
    #[serde(default)]
    pub rename: BTreeMap<String, String>,
    /// Couplers of the user's own devising, appended to the set's and
    /// engageable like any other. Each is a named bundle of routes:
    ///
    /// ```toml
    /// [[couplers.define]]
    /// name = "Fourths II/I"
    /// [[couplers.define.route]]
    /// from = "II"
    /// to = "I"
    /// shift = -5
    /// low = "C3"          # tenor C; a MIDI number works too
    /// ```
    ///
    /// A coupler may carry several routes (a 16' that transposes the
    /// bottom octave instead of doubling it is two), and a route may
    /// set `unison_off`, `repitch`, `own_pipes` (speak an independent
    /// set of pipes instead of sharing ones already sounding), and
    /// `scope` (`"bass"`/`"melody"` for the intelligent couplers that
    /// follow only the lowest/highest held key).
    #[serde(default, rename = "define")]
    pub define: Vec<CouplerDef>,
    /// Couplers taken off the console, by name pattern — the set (or a
    /// combination) provides them, this instrument doesn't show them.
    /// They stay restorable from the console's Organ preferences; this
    /// never edits the loaded set itself.
    #[serde(default)]
    pub drop: Vec<String>,
    /// Couplers permanently linked, by exact console name: engaging any
    /// member of a group engages the rest, releasing likewise — one
    /// action with several rockers, the deliberate answer to two
    /// couplers that do the same thing (a duplicated Gt/Ped).
    ///
    /// ```toml
    /// [couplers]
    /// link = [["Great to Pedal", "Gt/Ped (thumb)"]]
    /// ```
    #[serde(default)]
    pub link: Vec<Vec<String>>,
}

/// One user-defined coupler: a name for the console rocker and the
/// routes it engages.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CouplerDef {
    pub name: String,
    #[serde(default, rename = "route")]
    pub routes: Vec<RouteDef>,
}

/// One route of a user-defined coupler. Manuals are named with the same
/// pattern rules as `[midi] channels`; keys are MIDI numbers or note
/// names ("C3", "F#2", "Bb1" — middle C is C4 = 60, so tenor C = "C3").
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteDef {
    /// Manual the route listens on.
    pub from: String,
    /// Destination manual; omit for a pure unison-off route.
    pub to: Option<String>,
    /// Keys added to the source key: -12 = sub-octave, -5 = a fourth
    /// down, 0 = unison.
    #[serde(default)]
    pub shift: i16,
    /// Inclusive bounds on the source keys the route acts on; omit for
    /// the whole compass.
    pub low: Option<KeySpec>,
    pub high: Option<KeySpec>,
    /// Silence the source keys' own division in this range, so the
    /// note moves instead of doubling.
    #[serde(default)]
    pub unison_off: bool,
    /// `"all-keys"` (the default), or `"bass"`/`"melody"`: couple only
    /// the lowest/highest currently-held key in the route's range.
    #[serde(default)]
    pub scope: aristide_model::CouplerScope,
    /// Let this route repitch pipes the destination hasn't got (and so
    /// reach past its compass); omit to follow `[couplers] repitch`.
    pub repitch: Option<bool>,
    /// Give this route's copies pipes of their own. By default a copy
    /// landing on a pipe already speaking at that pitch holds the SAME
    /// pipe (one voice, as a real action would); `own_pipes = true`
    /// makes the route double it instead.
    #[serde(default)]
    pub own_pipes: bool,
}

/// A key in a route definition: a raw MIDI note number or a name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum KeySpec {
    Number(i64),
    Name(String),
}

impl KeySpec {
    pub fn midi_note(&self) -> Option<u8> {
        match self {
            KeySpec::Number(n) => u8::try_from(*n).ok().filter(|&n| n <= 127),
            KeySpec::Name(name) => parse_note_name(name),
        }
    }
}

/// The reverse of [`parse_note_name`]: 60 → "C4", spelled the way
/// the console spells keys (sharps and flats as an organist reads
/// them: C#, Eb, F#, Ab, Bb) so the file and the screen agree.
pub fn note_name(key: u8) -> String {
    format!("{}{}", pitch_class_name(key), (key / 12) as i32 - 1)
}

/// Pitch-class names, index 0 = C, as [`note_name`] spells them but
/// without an octave — the spelling `temperament_root` uses.
const PITCH_CLASS_NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

/// 0 → "C", 6 → "F#": a temperament root's pitch class, spelled the
/// way the sidecar and console read it.
pub fn pitch_class_name(pc: u8) -> &'static str {
    PITCH_CLASS_NAMES[(pc % 12) as usize]
}

/// "D", "F#", "Bb" → a pitch class 0..11, any number of `#`/`b`
/// accidentals (no octave digit — that's [`parse_note_name`]).
pub fn parse_pitch_class(name: &str) -> Option<u8> {
    let name = name.trim();
    let mut chars = name.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let semitone: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut offset = 0i32;
    for c in chars {
        match c {
            '#' | '♯' => offset += 1,
            'b' | '♭' => offset -= 1,
            _ => return None,
        }
    }
    Some((semitone + offset).rem_euclid(12) as u8)
}

/// "C4" → 60 (middle C), scientific pitch notation, any number of
/// `#`/`b` accidentals, octaves -1..9.
pub fn parse_note_name(name: &str) -> Option<u8> {
    let name = name.trim();
    let mut chars = name.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let semitone: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let octave_at = rest
        .find(|c: char| c.is_ascii_digit() || c == '-' || c == '+')
        .unwrap_or(rest.len());
    let (accidentals, octave) = rest.split_at(octave_at);
    let mut offset = 0i32;
    for c in accidentals.chars() {
        match c {
            '#' | '♯' => offset += 1,
            'b' | '♭' => offset -= 1,
            _ => return None,
        }
    }
    let octave: i32 = octave.parse().ok()?;
    u8::try_from((octave + 1) * 12 + semitone + offset)
        .ok()
        .filter(|&n| n <= 127)
}

/// Resolve user-defined couplers against a loaded organ's manuals.
/// Definitions that name what the organ hasn't got (or keys that don't
/// parse) are reported and skipped, never fatal — the same rule
/// bindings follow.
pub fn resolve_couplers(
    organ: &aristide_model::Organ,
    defs: &[CouplerDef],
) -> (Vec<aristide_model::Coupler>, Vec<String>) {
    let names: Vec<&str> = organ.manuals.iter().map(|m| m.name.as_str()).collect();
    let mut warnings = Vec::new();
    let mut couplers = Vec::new();
    for def in defs {
        match resolve_coupler(organ, &names, def) {
            Ok(coupler) => couplers.push(coupler),
            Err(warning) => warnings.push(warning),
        }
    }
    (couplers, warnings)
}

fn resolve_coupler(
    organ: &aristide_model::Organ,
    names: &[&str],
    def: &CouplerDef,
) -> Result<aristide_model::Coupler, String> {
    use aristide_model::{Coupler, CouplerRoute, CouplerTarget};
    let manual = |pattern: &str| -> Result<aristide_model::ManualId, String> {
        match match_names(names, pattern).as_slice() {
            [index] => Ok(organ.manuals[*index].id),
            [] => Err(format!(
                "{:?}: no manual matches {pattern:?} — coupler skipped",
                def.name
            )),
            _ => Err(format!(
                "{:?}: {pattern:?} is ambiguous — coupler skipped",
                def.name
            )),
        }
    };
    let key = |spec: &Option<KeySpec>| -> Result<Option<u8>, String> {
        match spec {
            None => Ok(None),
            Some(spec) => spec.midi_note().map(Some).ok_or_else(|| {
                format!("{:?}: unparseable key {spec:?} — coupler skipped", def.name)
            }),
        }
    };
    let mut routes = Vec::new();
    for route in &def.routes {
        let target = match &route.to {
            Some(to) => Some(CouplerTarget {
                manual: manual(to)?,
                key_shift: route.shift,
                repitch: route.repitch,
                own_pipes: route.own_pipes,
            }),
            None => None,
        };
        routes.push(CouplerRoute {
            from_manual: manual(&route.from)?,
            low_key: key(&route.low)?,
            high_key: key(&route.high)?,
            unison_off: route.unison_off,
            scope: route.scope,
            target,
        });
    }
    if routes.is_empty() {
        return Err(format!("{:?}: no routes — coupler skipped", def.name));
    }
    Ok(Coupler {
        name: def.name.clone(),
        routes,
    })
}

/// Swell box behaviour (applied to every enclosure the set defines;
/// per-box overrides can come later with the voicing layer). Constants
/// and defaults grounded in docs/research/enclosure-modeling.md.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnclosuresConfig {
    /// MIDI expression controller number driving the boxes (11 =
    /// expression, the convention; 7 works for volume-pedal rigs).
    #[serde(default = "default_expression_cc")]
    pub cc: u8,
    /// Broadband attenuation fully closed, dB (negative). 0 = derive
    /// from the set's own AmpMinimumLevel (GO semantics).
    #[serde(default)]
    pub floor_db: f64,
    /// Extra high-shelf attenuation fully closed, dB (negative) —
    /// the "muffle". Measured boxes lose ~10 dB more treble than bass.
    #[serde(default = "default_shelf_db")]
    pub shelf_db: f64,
    /// Shelf corner fully open / fully closed, Hz.
    #[serde(default = "default_corner_open_hz")]
    pub corner_open_hz: f64,
    #[serde(default = "default_corner_closed_hz")]
    pub corner_closed_hz: f64,
    /// Pedal-to-dB curve: 1 = dB-linear (Hauptwerk's law), >1 bunches
    /// the change near closed (raw physics), <1 the opposite.
    #[serde(default = "default_taper")]
    pub taper: f64,
    /// Shutter inertia: full-sweep settle time in seconds (0 = the
    /// pedal drives the shutters directly).
    #[serde(default = "default_full_sweep_s")]
    pub full_sweep_s: f64,
    /// How far the static pressure rises inside a closed box when its
    /// pipes are drawing full load, as a percentage — the pipes exhaust
    /// into the box, so a shut box pushes back and everything in it
    /// goes very slightly flat. Hauptwerk's
    /// `WindModel_BoxPressureRisePctAtMaxLoadWhenClosed`, suggested
    /// 1–5 % ("a very slight, but just discernible detuning"); higher
    /// values start robbing the box's own wind. 0 disables it.
    #[serde(default = "default_pressure_rise_pct")]
    pub pressure_rise_pct: f64,
}

fn default_expression_cc() -> u8 {
    11
}

fn default_shelf_db() -> f64 {
    -10.0
}

fn default_corner_open_hz() -> f64 {
    8_000.0
}

fn default_corner_closed_hz() -> f64 {
    1_000.0
}

fn default_taper() -> f64 {
    1.0
}

fn default_full_sweep_s() -> f64 {
    0.5
}

fn default_pressure_rise_pct() -> f64 {
    2.0
}

impl Default for EnclosuresConfig {
    fn default() -> Self {
        EnclosuresConfig {
            cc: default_expression_cc(),
            floor_db: 0.0,
            shelf_db: default_shelf_db(),
            corner_open_hz: default_corner_open_hz(),
            corner_closed_hz: default_corner_closed_hz(),
            taper: default_taper(),
            full_sweep_s: default_full_sweep_s(),
            pressure_rise_pct: default_pressure_rise_pct(),
        }
    }
}

/// Control-operating noises (drawstop thumps, coupler clacks, blower).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoisesConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_noise_volume")]
    pub volume: f64,
}

fn default_true() -> bool {
    true
}

fn default_noise_volume() -> f64 {
    0.7
}

impl Default for NoisesConfig {
    fn default() -> Self {
        NoisesConfig {
            enabled: true,
            volume: default_noise_volume(),
        }
    }
}

/// Convolution reverb: an impulse-response file next to the set (or
/// "synthetic" for a generated hall) mixed at `wet`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReverbConfig {
    /// Path to an IR wav relative to the set, "synthetic", or "" = off.
    #[serde(default)]
    pub ir: String,
    #[serde(default = "default_reverb_wet")]
    pub wet: f64,
}

fn default_reverb_wet() -> f64 {
    0.25
}

impl Default for ReverbConfig {
    fn default() -> Self {
        ReverbConfig {
            ir: String::new(),
            wet: default_reverb_wet(),
        }
    }
}

/// Temperament / concert pitch / transposition defaults for the set.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TuningConfig {
    /// original | equal | werckmeister3 | kirnberger3 | meantone4 |
    /// pythagorean — twelve-class vocabulary, meaningful only when
    /// `edo = 12`. `original` (the default) is the organ as recorded:
    /// whatever pitch standard and temperament the samples hold,
    /// which the server measures at load; the others are targets
    /// every pipe is retuned to from its measured pitch.
    #[serde(default = "default_temperament")]
    pub temperament: String,
    /// Equal divisions of the octave the keys walk (12 unless said
    /// otherwise); away from 12 the temperament is dormant.
    #[serde(default = "default_edo")]
    pub edo: u16,
    /// The pitch anchor: which piano key (scientific pitch notation,
    /// C4 = middle C, or a MIDI number) sounds `reference_hz`. "a′ =
    /// 440" is only one choice of anchor and only makes sense where
    /// the tuning has an a′ at all; a 15-EDO piece with its tonic on
    /// C wants `reference_key = "C4"` outright.
    #[serde(default = "default_reference_key")]
    pub reference_key: KeySpec,
    /// What the reference key sounds, in Hz. Unsaid, the reference
    /// key sounds what the recording has there under `original`
    /// (the organ's own a′), and the equal-ladder 440 pitch under a
    /// target. `a4_hz` is the older spelling (an A4 anchor) and still
    /// reads.
    #[serde(default, alias = "a4_hz")]
    pub reference_hz: Option<f64>,
    /// Semitones added to incoming keys (a transposer).
    #[serde(default)]
    pub transpose: i8,
    /// A Scala `.scl` file standing in for the temperament, resolved
    /// against the organ file's directory.
    #[serde(default)]
    pub scale: Option<String>,
    /// Its `.kbm` keyboard mapping; omitted, keys map linearly with
    /// the reference key anchored at `reference_hz`.
    #[serde(default)]
    pub keymap: Option<String>,
    /// Under a target tuning: `original` (the default) moves each pipe
    /// by what the organ's fitted tuning moves by, so every pipe keeps
    /// its own few cents of drift — the same instrument retuned;
    /// `exact` lands each pipe on the target from its measured pitch.
    #[serde(default = "default_pipes")]
    pub pipes: String,
    /// The pitch class (a name like "D", "F#", "Bb") a named
    /// temperament is centred on; omitted when C, the default. Dormant
    /// under `original`, `custom` and away from `edo = 12`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperament_root: Option<String>,
    /// The 12 deviations from equal temperament, cents, C..B, that
    /// `temperament = "custom"` plays — required only then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offsets: Option<[f32; 12]>,
    /// A fine offset in cents, added to every key's deviation on top
    /// of whatever the temperament (or `original`) already gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_cents: Option<f64>,
    /// The repeat interval, cents — meaning depends on which system
    /// governs: with `edo` and no `steps`, the equal division's period
    /// (absent = the default 1200, a 2:1 octave); with `steps`, the
    /// inline collection's own repeat interval (absent = the
    /// collection does not repeat at all — a key outside it sounds
    /// nothing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<f64>,
    /// An inline pitch collection standing in for the temperament and
    /// the equal division — cents from step 1 (the first entry is
    /// always 0). Presence selects the "steps" system, the same way
    /// `scale` selects the Scala-file system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<f64>>,
    /// The key that plays step 1 of `steps`; omitted, key 60 (middle
    /// C) does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_key: Option<KeySpec>,
    /// Stops (and ranks within stops) tuned apart from what they would
    /// otherwise follow — `[[tuning.stop]]` rows.
    #[serde(default, rename = "stop", skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<StopTuningDef>,
}

/// A tuning of one scope's own — a sample set's (`[sources.<alias>.tuning]`),
/// a stop's or one rank of a stop's (`[[tuning.stop]]`) — as bare field
/// overrides on top of whatever that scope would otherwise play: every
/// `None` means "as resolved from above". No transpose: transposition
/// is a keyboard's, not a set's or a stop's (a stop shifts pitch by its
/// footage, see `[[voicing.adjust]]`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TuningOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperament: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edo: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_key: Option<KeySpec>,
    #[serde(default, alias = "a4_hz", skip_serializing_if = "Option::is_none")]
    pub reference_hz: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keymap: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pipes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperament_root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offsets: Option<[f32; 12]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_cents: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_key: Option<KeySpec>,
}

impl TuningOverride {
    pub fn is_empty(&self) -> bool {
        *self == TuningOverride::default()
    }
}

/// One `[[tuning.stop]]` row: a stop tuned apart from what it would
/// follow, or one rank inside a stop (a mixture's tierce, say) tuned
/// apart from the stop. `follow` names what a stop plays instead of
/// resolving automatically — `division`, `source`, `organ` — and is
/// exclusive with the tuning fields, which make the row a tuning of
/// the stop's own; a rank row only ever carries its own tuning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopTuningDef {
    /// The stop's console name, exactly (case-insensitive).
    pub stop: String,
    /// Its manual's console name — two divisions routinely both have
    /// a "Bourdon 8", and a row must be able to mean exactly one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual: Option<String>,
    /// A rank within the stop, by the rank's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperament: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edo: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_key: Option<KeySpec>,
    #[serde(default, alias = "a4_hz", skip_serializing_if = "Option::is_none")]
    pub reference_hz: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keymap: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pipes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperament_root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offsets: Option<[f32; 12]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_cents: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_key: Option<KeySpec>,
}

impl StopTuningDef {
    /// The row's tuning fields, as the override they are.
    pub fn tuning(&self) -> TuningOverride {
        TuningOverride {
            temperament: self.temperament.clone(),
            edo: self.edo,
            reference_key: self.reference_key.clone(),
            reference_hz: self.reference_hz,
            scale: self.scale.clone(),
            keymap: self.keymap.clone(),
            pipes: self.pipes.clone(),
            temperament_root: self.temperament_root.clone(),
            offsets: self.offsets,
            offset_cents: self.offset_cents,
            period: self.period,
            steps: self.steps.clone(),
            start_key: self.start_key.clone(),
        }
    }
}

fn default_pipes() -> String {
    "original".into()
}

fn default_temperament() -> String {
    "original".into()
}

fn default_edo() -> u16 {
    12
}

fn default_reference_key() -> KeySpec {
    KeySpec::Name("A4".into())
}

impl Default for TuningConfig {
    fn default() -> Self {
        TuningConfig {
            temperament: default_temperament(),
            edo: default_edo(),
            reference_key: default_reference_key(),
            reference_hz: None,
            transpose: 0,
            scale: None,
            keymap: None,
            pipes: default_pipes(),
            temperament_root: None,
            offsets: None,
            offset_cents: None,
            period: None,
            steps: None,
            start_key: None,
            stops: Vec::new(),
        }
    }
}

/// How decoded audio stays resident in RAM.
/// The former `[samples]` section, kept only so an older organ file
/// still parses. Every field moved to the user config's `[samples]`
/// (`aristide-server::config::SamplePrefs`): where a set's bytes live
/// depends on the machine loading it, and an organ file travels.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SamplesConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bits: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub streaming: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ram_budget_mb: Option<u64>,
}

impl SamplesConfig {
    /// The keys the file set, for the warning that names them.
    pub fn keys(&self) -> Vec<&'static str> {
        let mut keys = Vec::new();
        if self.bits.is_some() {
            keys.push("bits");
        }
        if self.cache.is_some() {
            keys.push("cache");
        }
        if self.streaming.is_some() {
            keys.push("streaming");
        }
        if self.ram_budget_mb.is_some() {
            keys.push("ram_budget_mb");
        }
        keys
    }
}

/// Synthesized tremulant, rendered as periodic wind-pressure modulation
/// (measured behaviour: ~6 Hz, FM ±10–15 cents typical / ±24 ceiling,
/// see docs/research/organ-wind-acoustics.md §5).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tremulant {
    /// Beat rate in Hz.
    #[serde(default = "default_trem_rate_hz")]
    pub rate_hz: f64,
    /// Peak pitch swing in cents.
    #[serde(default = "default_trem_depth_cents")]
    pub depth_cents: f64,
    /// Engage/disengage ramp in seconds — the beater spinning up.
    #[serde(default = "default_trem_ramp_s")]
    pub ramp_s: f64,
    /// Cycle-to-cycle irregularity in percent: how far rate and depth
    /// wander from nominal. 0 is machine-perfect (and sounds it).
    #[serde(default = "default_trem_wobble_pct")]
    pub wobble_pct: f64,
    /// 1-based ODF windchest numbers the tremulant acts on; empty = all.
    #[serde(default)]
    pub chests: Vec<u32>,
}

// Church defaults: a calm beater — moderate rate, a gentle ±9 cents,
// an unhurried spin-up, and the slight unevenness every real one has.
// (Theatre tremulants run deeper; the knobs are live in the console.)
fn default_trem_rate_hz() -> f64 {
    4.6
}

fn default_trem_depth_cents() -> f64 {
    9.0
}

fn default_trem_ramp_s() -> f64 {
    0.9
}

fn default_trem_wobble_pct() -> f64 {
    8.0
}

impl Default for Tremulant {
    fn default() -> Self {
        Tremulant {
            rate_hz: default_trem_rate_hz(),
            depth_cents: default_trem_depth_cents(),
            ramp_s: default_trem_ramp_s(),
            wobble_pct: default_trem_wobble_pct(),
            chests: Vec::new(),
        }
    }
}

/// Wind-supply behaviour for this instrument (applied to every chest;
/// per-chest overrides can come later with the voicing layer).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wind {
    /// Steady pitch sag of a full chorus, in cents. 0 disables the
    /// wind model. Transient dips reach a bit deeper, briefly.
    #[serde(default = "default_sag_cents")]
    pub sag_cents: f64,
    /// Regulator resonance in Hz: response speed and where the bellows
    /// bounce sits.
    #[serde(default = "default_bounce_hz")]
    pub bounce_hz: f64,
    /// Damping ratio: below 1 is bouncy, 1 is critically damped.
    #[serde(default = "default_damping")]
    pub damping: f64,
    /// Per-pipe wind-flow noise in percent (measured 1–5; reeds more).
    /// Slow independent wander per pipe; 0 disables.
    #[serde(default = "default_flow_noise_percent")]
    pub flow_noise_percent: f64,
}

fn default_flow_noise_percent() -> f64 {
    2.0
}

fn default_sag_cents() -> f64 {
    3.0
}

fn default_bounce_hz() -> f64 {
    3.5
}

fn default_damping() -> f64 {
    0.5
}

impl Default for Wind {
    fn default() -> Self {
        Wind {
            // No [wind] table means playback as supplied. Within an explicit
            // table, keep the historical serde defaults for omitted fields.
            sag_cents: 0.0,
            bounce_hz: default_bounce_hz(),
            damping: default_damping(),
            flow_noise_percent: 0.0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Midi {
    /// Manual names in MIDI-channel order: `channels[0]` is the manual
    /// MIDI channel 0 plays, and so on. Names match like stop patterns
    /// (exact first, then shortest substring), case-insensitively.
    #[serde(default)]
    pub channels: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    /// Stop patterns drawn at startup (same matching rules as
    /// `--stops`): a pattern selects every stop whose name matches it
    /// exactly (case-insensitive); if none do, the substring matches
    /// with the shortest names win — so "plein jeu" draws
    /// "Plein jeu III", not "Plein jeu stop noise".
    #[serde(default)]
    pub default: Vec<String>,
}

/// The sidecar path for a given sample-set file.
pub fn path_for(set: &Path) -> PathBuf {
    let mut name = set.file_name().unwrap_or_default().to_os_string();
    name.push(".aristide.toml");
    set.with_file_name(name)
}

/// Load the sidecar next to `set`, if one exists.
pub fn load_for(set: &Path) -> Result<Option<Sidecar>, SidecarError> {
    let path = path_for(set);
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)?;
    Ok(Some(toml::from_str(&text)?))
}

/// The shared pattern-matching rule: indices of `names` selected by
/// `pattern`. Exact (case-insensitive) matches win outright; otherwise
/// every substring match tied for the shortest name is selected.
pub fn match_names(names: &[&str], pattern: &str) -> Vec<usize> {
    if pattern == "*" {
        return (0..names.len()).collect();
    }
    let pattern = pattern.to_lowercase();
    let lowered: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let exact: Vec<usize> = (0..names.len())
        .filter(|&i| lowered[i] == pattern)
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    let matches: Vec<usize> = (0..names.len())
        .filter(|&i| lowered[i].contains(&pattern))
        .collect();
    let Some(shortest) = matches.iter().map(|&i| names[i].len()).min() else {
        return Vec::new();
    };
    matches
        .into_iter()
        .filter(|&i| names[i].len() == shortest)
        .collect()
}

#[cfg(test)]
mod tests {
    /// The deprecated `[samples]` still parses — an older organ file
    /// must not refuse to load — and reports which keys it carried.
    #[test]
    fn a_legacy_samples_section_parses_and_names_its_keys() {
        let sidecar: super::Sidecar =
            toml::from_str("[samples]\nbits = 32\nstreaming = \"on\"\n").expect("parses");
        let legacy = sidecar.samples.as_ref().expect("section kept");
        assert_eq!(legacy.keys(), vec!["bits", "streaming"]);
        let empty: super::Sidecar = toml::from_str("").expect("parses");
        assert!(empty.samples.is_none());
    }

    use super::*;

    #[test]
    fn routing_and_voicing_tables_parse() {
        let text = r#"
[[routing.bus]]
name = "chamade"
stops = ["Trompette*"]
output = [3, 4]
gain_db = -3.0
[routing.bus.delay]
ms = 120
mix = 1.0
dry = 0.0
[[voicing.delay]]
stops = ["Montre*"]
ms = 12.5
"#;
        let sidecar: Sidecar = toml::from_str(text).expect("parses");
        assert_eq!(sidecar.routing.buses.len(), 1);
        let bus = &sidecar.routing.buses[0];
        assert_eq!(bus.output, Some([3, 4]));
        assert_eq!(bus.gain_db, -3.0);
        let delay = bus.delay.as_ref().expect("delay configured");
        assert_eq!(delay.ms, 120.0);
        assert_eq!(delay.feedback, 0.0, "defaults to no feedback");
        assert_eq!(delay.mix, 1.0);
        assert_eq!(delay.dry, 0.0, "a displaced division kills its dry");
        assert_eq!(sidecar.voicing.delays.len(), 1);
        assert_eq!(sidecar.voicing.delays[0].ms, 12.5);
        // Absent tables cost nothing.
        let empty: Sidecar = toml::from_str("").expect("parses");
        assert!(empty.routing.buses.is_empty());
        assert!(empty.routing.sources.is_empty());
        assert!(empty.voicing.delays.is_empty());
    }

    #[test]
    fn routed_sources_parse() {
        let text = r#"
[[routing.source]]
manual = "Positif"
sends = { Main = 0.0, Rear = -6.0 }
[[routing.source]]
manual = "Positif"
stop = "Cornet V"
sends = {}
"#;
        let sidecar: Sidecar = toml::from_str(text).expect("parses");
        let [division, stop] = sidecar.routing.sources.as_slice() else {
            panic!("two sources");
        };
        assert_eq!(division.stop, None);
        assert_eq!(division.sends.get("Rear"), Some(&-6.0));
        assert_eq!(stop.stop.as_deref(), Some("Cornet V"));
        assert!(stop.sends.is_empty(), "a source routed nowhere");
    }

    /// Key spans are how a voicing rule narrows to pipes. Names are
    /// scientific pitch notation (C4 = middle C), numbers are raw key
    /// numbers — what a microtonal manual has instead of names.
    #[test]
    fn key_spans_parse_names_numbers_and_round_trip() {
        assert_eq!(parse_key_span("C2..B3"), Some((36, 59)));
        assert_eq!(parse_key_span(" C2 .. B3 "), Some((36, 59)));
        assert_eq!(parse_key_span("C2..=B3"), Some((36, 59)), "Rust's spelling too");
        assert_eq!(parse_key_span("B3..C2"), Some((36, 59)), "either order");
        assert_eq!(parse_key_span("F#3"), Some((54, 54)), "one key");
        assert_eq!(parse_key_span("Gb3"), Some((54, 54)), "spelled either way");
        assert_eq!(parse_key_span("48..59"), Some((48, 59)), "microtonal key numbers");
        assert_eq!(parse_key_span("200..240"), Some((200, 240)), "past MIDI's 127");
        assert_eq!(parse_key_span("H4"), None);
        assert_eq!(parse_key_span("C2.."), None);
        assert_eq!(parse_key_span(""), None);
        // Round trip through the writer's spelling, both vocabularies.
        for span in [(36, 59), (54, 54)] {
            assert_eq!(parse_key_span(&format_key_span(span, true)), Some(span));
            assert_eq!(parse_key_span(&format_key_span(span, false)), Some(span));
        }
        assert_eq!(format_key_span((36, 59), true), "C2..B3");
        assert_eq!(format_key_span((54, 54), true), "F#3");
        assert_eq!(format_key_span((48, 59), false), "48..59");
        assert_eq!(format_key_span((200, 200), true), "200", "no name past MIDI");
    }

    /// A narrowed rule parses as itself, and an unnarrowed one leaves
    /// every field unsaid rather than zero — absence is what makes the
    /// fall-through to a broader rule possible.
    #[test]
    fn voicing_rules_narrow_to_keys_and_ranks() {
        let text = r#"
[[voicing.adjust]]
stops = ["Trompette 8"]
gain_db = -2.0

[[voicing.adjust]]
stops = ["Trompette 8"]
keys = "C2..B2"
gain_db = -5.0
brightness_db = -3.0

[[voicing.adjust]]
stops = ["Fourniture IV"]
key = "F#3"
rank = "Tierce"
cents = -4.0
"#;
        let sidecar: Sidecar = toml::from_str(text).expect("parses");
        let rules = &sidecar.voicing.adjusts;
        assert_eq!(rules.len(), 3);
        assert_eq!(rules[0].key_span(), None, "the whole stop");
        assert!(!rules[0].is_narrowed());
        assert_eq!(rules[0].gain_db, Some(-2.0));
        assert_eq!(rules[0].cents, None, "unsaid, not zero");
        assert_eq!(rules[0].brightness_db, None);
        assert_eq!(rules[1].key_span(), Some(Ok((36, 47))));
        assert_eq!(rules[1].brightness_db, Some(-3.0));
        assert_eq!(rules[2].key_span(), Some(Ok((54, 54))));
        assert_eq!(rules[2].rank.as_deref(), Some("Tierce"));
        assert!(rules[2].is_narrowed());
        // `key` and `keys` naming the same thing is a mistake, caught
        // where the loader can report it rather than silently picking.
        let both: Sidecar = toml::from_str(
            "[[voicing.adjust]]\nstops = [\"x\"]\nkey = \"C3\"\nkeys = \"C3..D3\"\n",
        )
        .expect("parses");
        assert!(both.voicing.adjusts[0].key_span().expect("narrowed").is_err());
    }

    #[test]
    fn parses_a_full_sidecar() {
        let text = r#"
[midi]
channels = ["First Manual", "Second Manual", "Pedal"]

[registration]
default = ["Bourdon 16'", "Montre 8'", "Prestant 4'", "Plein jeu III"]
"#;
        let sidecar: Sidecar = toml::from_str(text).expect("parses");
        assert_eq!(sidecar.midi.channels.len(), 3);
        assert_eq!(sidecar.registration.default.len(), 4);
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let result: Result<Sidecar, _> = toml::from_str("[typo]\nx = 1\n");
        assert!(result.is_err(), "typos should not pass silently");
    }

    #[test]
    fn sidecar_path_appends_suffix() {
        assert_eq!(
            path_for(Path::new("/sets/demo.organ")),
            PathBuf::from("/sets/demo.organ.aristide.toml")
        );
    }

    #[test]
    fn note_name_round_trips_every_key() {
        assert_eq!(note_name(60), "C4");
        assert_eq!(note_name(69), "A4");
        assert_eq!(note_name(61), "C#4");
        assert_eq!(note_name(63), "Eb4");
        assert_eq!(note_name(0), "C-1");
        for key in 0..=127u8 {
            assert_eq!(parse_note_name(&note_name(key)), Some(key), "key {key}");
        }
    }

    #[test]
    fn tuning_reference_defaults_to_a440_and_reads_the_old_spelling() {
        let tuning: TuningConfig = toml::from_str("").expect("parses");
        assert_eq!(tuning.reference_key.midi_note(), Some(69));
        assert_eq!(tuning.reference_hz, None);
        let old: TuningConfig = toml::from_str("a4_hz = 415.0").expect("parses");
        assert_eq!(old.reference_key.midi_note(), Some(69));
        assert_eq!(old.reference_hz, Some(415.0));
        let anchored: TuningConfig =
            toml::from_str("reference_key = \"C4\"\nreference_hz = 256.0").expect("parses");
        assert_eq!(anchored.reference_key.midi_note(), Some(60));
        assert_eq!(anchored.reference_hz, Some(256.0));
        let numbered: TuningConfig = toml::from_str("reference_key = 60").expect("parses");
        assert_eq!(numbered.reference_key.midi_note(), Some(60));
    }

    #[test]
    fn tuning_root_offsets_and_fine_offset_round_trip() {
        let bare: TuningConfig = toml::from_str("").expect("parses");
        assert_eq!(bare.temperament_root, None, "C is the unsaid default");
        assert_eq!(bare.offsets, None);
        assert_eq!(bare.offset_cents, None);

        let text = r#"
temperament = "custom"
temperament_root = "F#"
offsets = [0.0, 10.0, -5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
offset_cents = 3.5
"#;
        let full: TuningConfig = toml::from_str(text).expect("parses");
        assert_eq!(full.temperament_root.as_deref(), Some("F#"));
        assert_eq!(full.offsets, Some([0.0, 10.0, -5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
        assert_eq!(full.offset_cents, Some(3.5));

        let round_tripped: TuningConfig =
            toml::from_str(&toml::to_string(&full).expect("serializes")).expect("parses");
        assert_eq!(round_tripped.temperament_root, full.temperament_root);
        assert_eq!(round_tripped.offsets, full.offsets);
        assert_eq!(round_tripped.offset_cents, full.offset_cents);

        // A field-less override round-trips to exactly nothing.
        let empty = TuningOverride::default();
        assert!(empty.is_empty());
        let with_root = TuningOverride {
            temperament_root: Some("D".into()),
            ..TuningOverride::default()
        };
        assert!(!with_root.is_empty());
    }

    #[test]
    fn period_steps_and_start_key_round_trip() {
        let bare: TuningConfig = toml::from_str("").expect("parses");
        assert_eq!(bare.period, None);
        assert_eq!(bare.steps, None);
        assert_eq!(bare.start_key, None);

        let text = r#"
edo = 13
period = 1901.955
"#;
        let equal: TuningConfig = toml::from_str(text).expect("parses");
        assert_eq!(equal.period, Some(1901.955));

        let text = r#"
steps = [0.0, 150.0, 350.0]
start_key = "C4"
"#;
        let steps: TuningConfig = toml::from_str(text).expect("parses");
        assert_eq!(steps.steps, Some(vec![0.0, 150.0, 350.0]));
        assert_eq!(steps.start_key, Some(KeySpec::Name("C4".into())));
        assert_eq!(steps.period, None, "absent period on steps means no repetition");

        let round_tripped: TuningConfig =
            toml::from_str(&toml::to_string(&steps).expect("serializes")).expect("parses");
        assert_eq!(round_tripped.steps, steps.steps);
        assert_eq!(round_tripped.start_key, steps.start_key);
    }

    #[test]
    fn pitch_class_names_round_trip() {
        for pc in 0u8..12 {
            let name = pitch_class_name(pc);
            assert_eq!(parse_pitch_class(name), Some(pc), "{name}");
        }
        assert_eq!(parse_pitch_class("Bb"), Some(10));
        assert_eq!(parse_pitch_class("F#"), Some(6));
        assert_eq!(parse_pitch_class("H"), None);
    }

    #[test]
    fn note_names_parse_scientific_pitch() {
        assert_eq!(parse_note_name("C4"), Some(60), "middle C");
        assert_eq!(parse_note_name("C3"), Some(48), "tenor C");
        assert_eq!(parse_note_name("A0"), Some(21));
        assert_eq!(parse_note_name("c#2"), Some(37));
        assert_eq!(parse_note_name("Bb1"), Some(34));
        assert_eq!(parse_note_name("C-1"), Some(0));
        assert_eq!(parse_note_name("H2"), None);
        assert_eq!(parse_note_name("C"), None, "an octave is required");
    }

    fn two_manual_organ() -> aristide_model::Organ {
        let manual = |id: u32, name: &str| aristide_model::Manual {
            id: aristide_model::ManualId(id),
            name: name.into(),
            first_midi_note: 36,
            key_count: 61,
                    kind: Default::default(),
                    hex: None,
        };
        aristide_model::Organ {
            manuals: vec![manual(1, "Grand Orgue"), manual(2, "Récit")],
            ..Default::default()
        }
    }

    #[test]
    fn defined_couplers_resolve_by_manual_name() {
        let text = r#"
[[couplers.define]]
name = "Fourths II/I"
[[couplers.define.route]]
from = "récit"
to = "grand"
shift = -5
low = "C3"

[[couplers.define]]
name = "16' GO"
[[couplers.define.route]]
from = "grand"
to = "grand"
shift = -12
low = 60
[[couplers.define.route]]
from = "grand"
to = "grand"
shift = -12
high = 59
unison_off = true
repitch = true
own_pipes = true
"#;
        let sidecar: Sidecar = toml::from_str(text).expect("parses");
        let (couplers, warnings) = resolve_couplers(&two_manual_organ(), &sidecar.couplers.define);
        assert_eq!(warnings, Vec::<String>::new());
        assert_eq!(couplers.len(), 2);

        let fourths = &couplers[0];
        assert_eq!(fourths.routes.len(), 1);
        let route = &fourths.routes[0];
        assert_eq!(route.from_manual, aristide_model::ManualId(2));
        assert_eq!(route.low_key, Some(48));
        assert_eq!(route.high_key, None);
        let target = route.target.as_ref().expect("has a target");
        assert_eq!((target.manual, target.key_shift), (aristide_model::ManualId(1), -5));

        let sixteen = &couplers[1];
        assert_eq!(sixteen.routes.len(), 2);
        assert!(sixteen.routes[1].unison_off);
        assert_eq!(sixteen.routes[1].target.as_ref().unwrap().repitch, Some(true));
        assert!(sixteen.routes[1].target.as_ref().unwrap().own_pipes);
        assert!(!sixteen.routes[0].target.as_ref().unwrap().own_pipes);
    }

    #[test]
    fn couplers_naming_missing_manuals_are_reported_not_fatal() {
        let defs = vec![CouplerDef {
            name: "Chamade on V".into(),
            routes: vec![RouteDef {
                from: "Bombardewerk".into(),
                to: Some("Grand".into()),
                shift: 0,
                low: None,
                high: None,
                unison_off: false,
                scope: aristide_model::CouplerScope::AllKeys,
                repitch: None,
                own_pipes: false,
            }],
        }];
        let (couplers, warnings) = resolve_couplers(&two_manual_organ(), &defs);
        assert!(couplers.is_empty());
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("Bombardewerk"), "{}", warnings[0]);
    }

    #[test]
    fn matching_prefers_exact_then_shortest() {
        let names = [
            "Plein jeu III",
            "Plein jeu stop noise",
            "Montre 8'",
            "Montre 8' stop noise",
        ];
        assert_eq!(match_names(&names, "plein jeu iii"), vec![0]);
        assert_eq!(match_names(&names, "plein jeu"), vec![0]);
        assert_eq!(match_names(&names, "montre"), vec![2]);
        // Both noise stops are 20 chars — tied shortest, both selected.
        assert_eq!(match_names(&names, "noise"), vec![1, 3]);
        assert!(match_names(&names, "trompette").is_empty());
    }

    /// Footage is spoken the way it's engraved: whole feet, or the
    /// mutation fractions ("2 2/3", "5-1/3"), foot mark tolerated —
    /// and formatting writes the same spellings back.
    #[test]
    fn footage_parses_and_formats_like_a_stop_knob() {
        assert_eq!(parse_footage("16"), Some(16.0));
        assert_eq!(parse_footage("8'"), Some(8.0));
        let quint = parse_footage("2 2/3").expect("nazard");
        assert!((quint - 8.0 / 3.0).abs() < 1e-9, "{quint}");
        assert_eq!(parse_footage("5-1/3"), parse_footage("5 1/3"));
        assert_eq!(parse_footage("2/3"), Some(2.0 / 3.0));
        assert_eq!(parse_footage("1.6"), Some(1.6));
        assert_eq!(parse_footage(""), None);
        assert_eq!(parse_footage("-4"), None);
        assert_eq!(parse_footage("V"), None);

        assert_eq!(format_footage(8.0), "8");
        assert_eq!(format_footage(8.0 / 3.0), "2 2/3");
        assert_eq!(format_footage(16.0 / 3.0), "5 1/3");
        assert_eq!(format_footage(32.0 / 3.0), "10 2/3");
        assert_eq!(format_footage(8.0 / 5.0), "1 3/5");
        assert_eq!(format_footage(2.0 / 3.0), "2/3");
        for text in ["16", "2 2/3", "1 3/5", "1 1/3"] {
            assert_eq!(
                format_footage(parse_footage(text).expect(text)),
                text,
                "round-trips"
            );
        }
    }
}
