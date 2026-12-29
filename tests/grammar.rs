//! Holds the scanner to the hub's ABNF, read a second way. Each rule is an expression, and to read
//! a byte is to take the expression's derivative: what may follow that byte. A prefix that no text
//! of the rule begins with has a derivative that matches nothing, which is where a refusal's index
//! is.

mod random;

use std::rc::Rc;

use ltr8_number::{FloatFormat, NumberForm, NumberGrammar, NumberParserError, Reason, Width};
use random::Random;

#[derive(Clone, Debug)]
enum Rule {
    Nothing,
    Empty,
    Bytes(Rc<[u8]>),
    Then(Rc<Rule>, Rc<Rule>),
    Or(Rc<Rule>, Rc<Rule>),
    Many(Rc<Rule>),
}

use Rule::{Bytes, Empty, Many, Nothing, Or, Then};

impl Rule {
    /// `Nothing` is kept out of every other rule, so that a rule that matches nothing is `Nothing`.
    fn then(self, next: Rule) -> Rule {
        match (self, next) {
            (Nothing, _) | (_, Nothing) => Nothing,
            (Empty, rule) | (rule, Empty) => rule,
            (first, next) => Then(first.into(), next.into()),
        }
    }

    fn or(self, other: Rule) -> Rule {
        match (self, other) {
            (Nothing, rule) | (rule, Nothing) => rule,
            (first, other) => Or(first.into(), other.into()),
        }
    }

    fn many(self) -> Rule {
        Many(self.into())
    }

    fn maybe(self) -> Rule {
        Empty.or(self)
    }

    /// This rule where a switch is on.
    fn when(self, on: bool) -> Rule {
        if on { self } else { Nothing }
    }

    fn is_complete(&self) -> bool {
        match self {
            Nothing | Bytes(_) => false,
            Empty | Many(_) => true,
            Then(first, next) => first.is_complete() && next.is_complete(),
            Or(first, other) => first.is_complete() || other.is_complete(),
        }
    }

    fn after(&self, byte: u8) -> Rule {
        match self {
            Nothing | Empty => Nothing,
            Bytes(bytes) if bytes.contains(&byte) => Empty,
            Bytes(_) => Nothing,
            Many(rule) => rule.after(byte).then(self.clone()),
            Or(first, other) => first.after(byte).or(other.after(byte)),
            Then(first, next) => {
                let after = first.after(byte).then((**next).clone());
                if first.is_complete() {
                    after.or(next.after(byte))
                } else {
                    after
                }
            }
        }
    }
}

fn bytes(bytes: &str) -> Rule {
    Bytes(bytes.as_bytes().into())
}

fn text(text: &str) -> Rule {
    text.chars()
        .fold(Empty, |rule, c| rule.then(bytes(&c.to_string())))
}

#[derive(Clone, Copy, Debug)]
struct Switches {
    plus: bool,
    point: bool,
    separators: bool,
    radix: bool,
    special: bool,
}

impl Switches {
    fn all() -> impl Iterator<Item = Switches> {
        (0..32).map(|bits| Switches {
            plus: bits & 1 != 0,
            point: bits & 2 != 0,
            separators: bits & 4 != 0,
            radix: bits & 8 != 0,
            special: bits & 16 != 0,
        })
    }

    fn grammar(self) -> NumberGrammar {
        let builder = NumberGrammar::builder()
            .allow_plus_sign(self.plus)
            .allow_leading_point(self.point)
            .allow_separators(self.separators)
            .allow_radix_prefixes(self.radix)
            .allow_special_values(self.special);
        builder.build().expect("a grammar")
    }

    fn lead(self) -> Rule {
        bytes("-").or(bytes("+").when(self.plus)).maybe()
    }

    /// `first *(sep digit)`
    fn run(self, first: &str, digit: &str) -> Rule {
        let separator = bytes("_").when(self.separators).maybe();
        bytes(first).then(separator.then(bytes(digit)).many())
    }

    fn digits(self) -> Rule {
        self.run(TEN, TEN)
    }

    fn natural(self) -> Rule {
        bytes("0").or(self.run("123456789", TEN))
    }

    fn exponent(self) -> Rule {
        bytes("eE").then(bytes("-+").maybe()).then(self.digits())
    }

    fn pointed(self) -> Rule {
        let point = bytes(".").then(self.digits());
        let plain = self.natural().then(point.clone());
        plain.or(point.when(self.point))
    }

    fn number(self) -> Rule {
        let decimal = self.pointed().then(self.exponent().maybe());
        let decimal = decimal.or(self.natural().then(self.exponent()));
        let based = text("0x").then(self.run(HEX, HEX));
        let based = based.or(text("0o").then(self.run("01234567", "01234567")));
        let based = based.or(text("0b").then(self.run("01", "01")));
        let infinity = text(".inf").or(text(".infinity"));
        let special = self.lead().then(infinity).or(text(".nan"));
        special
            .when(self.special)
            .or(self.lead().then(based).when(self.radix))
            .or(self.lead().then(decimal))
            .or(self.lead().then(self.natural()))
    }

    fn rational(self) -> Rule {
        let denominator = self.run("123456789", TEN);
        self.lead()
            .then(self.natural())
            .then(bytes("/"))
            .then(denominator)
    }

    fn complex(self) -> Rule {
        let magnitude = self.natural().or(self.pointed());
        let magnitude = magnitude.then(self.exponent().maybe());
        let unit = bytes("ij");
        let one = self.lead().then(magnitude.clone());
        let two = one.clone().then(bytes("-+")).then(magnitude);
        // A real alone is a complex number, of no imaginary part.
        two.then(unit.clone()).or(one.clone().then(unit)).or(one)
    }

    fn hex_float(self) -> Rule {
        let digits = self.run(HEX, HEX);
        let exponent = bytes("pP").then(bytes("-+").maybe()).then(self.digits());
        let fraction = bytes(".").then(digits.clone());
        let significand = digits.then(fraction.clone().maybe()).or(fraction);
        self.lead()
            .then(text("0x"))
            .then(significand)
            .then(exponent)
    }

    fn rules(self) -> [Rule; 4] {
        [
            self.number(),
            self.rational(),
            self.complex(),
            self.hex_float(),
        ]
    }
}

const TEN: &str = "0123456789";
const HEX: &str = "0123456789abcdefABCDEF";

/// A digit of each kind, every other byte that a rule names, and some that none does.
const ALPHABET: &[u8] = b"017aF_.-+eExXobpPijnfty/ \xc3\xff";

type Answer = Result<(), (Reason, usize)>;

fn answer<T>(read: Result<T, NumberParserError>) -> Answer {
    match read {
        Ok(_) => Ok(()),
        // A float format refuses a text of the grammar that rounds to an infinity, for its value.
        Err(refusal) if refusal.constraint() == Some(ltr8_number::Constraint::RefuseOverflow) => {
            Ok(())
        }
        Err(NumberParserError::Syntax { reason, index, .. }) => Err((reason, index)),
        Err(other) => panic!("{other:?}"),
    }
}

fn read(grammar: &NumberGrammar, rule: usize, text: &[u8]) -> Answer {
    let wide = FloatFormat::builder()
        .grammar(*grammar)
        .build()
        .expect("a format");
    let narrow = FloatFormat::builder()
        .grammar(*grammar)
        .width(Width::Binary32);
    let narrow = narrow.build().expect("a format");
    let reads = match rule {
        0 => vec![
            answer(grammar.parse(text)),
            // No text is refused for its value but an overflow, so these refuse what the grammar
            // does.
            answer(wide.read(text)),
            answer(narrow.read_f32(text)),
        ],
        1 => vec![answer(grammar.parse_rational(text))],
        2 => vec![answer(grammar.parse_complex(text))],
        _ => vec![
            answer(wide.read_hex_float(text)),
            answer(narrow.read_hex_float32(text)),
        ],
    };
    assert!(
        reads.iter().all(|read| *read == reads[0]),
        "{reads:?} for {}",
        text.escape_ascii()
    );
    reads[0]
}

/// What the rule says of a text, and what it says of the number that opens one.
fn expect(rule: &Rule, text: &[u8]) -> (Answer, Result<usize, (Reason, usize)>) {
    let mut rest = rule.clone();
    for (at, &byte) in text.iter().enumerate() {
        let next = rest.after(byte);
        if matches!(next, Nothing) {
            let refused = (Reason::Character, at);
            return (
                Err(refused),
                if rest.is_complete() {
                    Ok(at)
                } else {
                    Err(refused)
                },
            );
        }
        rest = next;
    }
    let refused = (Reason::End, text.len());
    if rest.is_complete() {
        (Ok(()), Ok(text.len()))
    } else {
        (Err(refused), Err(refused))
    }
}

fn check(switches: Switches, grammar: &NumberGrammar, rule: usize, expression: &Rule, text: &[u8]) {
    let (whole, opening) = expect(expression, text);
    let shown = text.escape_ascii();
    assert_eq!(
        read(grammar, rule, text),
        whole,
        "rule {rule} of {shown} under {switches:?}"
    );
    if rule == 0 {
        let scanned = grammar.scan(text).map_err(|refusal| match refusal {
            NumberParserError::Syntax { reason, index, .. } => (reason, index),
            other => panic!("{other:?}"),
        });
        assert_eq!(scanned, opening, "scan of {shown} under {switches:?}");
    }
}

/// Every text to a length over the alphabet, but that one refused at a byte is not made longer:
/// what follows that byte is never read.
#[test]
fn every_short_text_is_read_as_the_abnf_says() {
    fn longer(
        of: (Switches, &NumberGrammar, usize, &Rule),
        rest: &Rule,
        text: &mut Vec<u8>,
        asked: &mut usize,
    ) {
        let (switches, grammar, rule, expression) = of;
        check(switches, grammar, rule, expression, text);
        *asked += 1;
        if text.len() == 5 || matches!(rest, Nothing) {
            return;
        }
        for &byte in ALPHABET {
            text.push(byte);
            longer(of, &rest.after(byte), text, asked);
            text.pop();
        }
    }
    let mut asked = 0;
    for switches in Switches::all() {
        let grammar = switches.grammar();
        for (rule, expression) in switches.rules().iter().enumerate() {
            let of = (switches, &grammar, rule, expression);
            longer(of, expression, &mut Vec::new(), &mut asked);
        }
    }
    println!("{asked} texts");
    assert!(asked > 1_000_000, "{asked} texts");
}

/// A text that follows a rule for most of its way, and is cut or broken anywhere.
fn walk(random: &mut Random, rule: &Rule) -> Vec<u8> {
    let mut text = Vec::new();
    let mut rest = rule.clone();
    for _ in 0..random.below(60) {
        let byte = random.one_of(ALPHABET);
        let next = rest.after(byte);
        if !matches!(next, Nothing) {
            rest = next;
            text.push(byte);
        } else if random.below(150) == 0 {
            text.push(byte);
        }
    }
    text
}

#[test]
fn a_longer_text_is_read_as_the_abnf_says() {
    let mut random = Random(1);
    let mut accepted = 0;
    for switches in Switches::all() {
        let grammar = switches.grammar();
        for (rule, expression) in switches.rules().iter().enumerate() {
            for _ in 0..400 {
                let text = walk(&mut random, expression);
                check(switches, &grammar, rule, expression, &text);
                accepted += usize::from(read(&grammar, rule, &text).is_ok());
            }
        }
    }
    println!("{accepted} accepted");
    assert!(accepted > 10_000, "{accepted} accepted");
}

/// A form is the parts of its text in their order, so put together they are the text.
#[test]
fn a_form_holds_the_whole_text() {
    let mut random = Random(2);
    let sign = |sign| match sign {
        Some(ltr8_number::Sign::Plus) => "+",
        Some(ltr8_number::Sign::Minus) => "-",
        None => "",
    };
    for switches in Switches::all() {
        let grammar = switches.grammar();
        for _ in 0..400 {
            let text = walk(&mut random, &switches.number());
            let Ok(form) = grammar.parse(&text) else {
                continue;
            };
            let text = std::str::from_utf8(&text).expect("a number is ASCII");
            let without_exponent_letter = text.replace(['e', 'E'], "");
            match form {
                NumberForm::Integer(form) => {
                    assert_eq!(format!("{}{}", sign(form.sign()), form.digits()), text);
                }
                NumberForm::BasedInteger(form) => {
                    let prefix = match form.radix() {
                        16 => "0x",
                        8 => "0o",
                        _ => "0b",
                    };
                    assert_eq!(
                        format!("{}{prefix}{}", sign(form.sign()), form.digits()),
                        text
                    );
                }
                NumberForm::Float(form) => {
                    let point = if form.fraction().is_some() { "." } else { "" };
                    assert_eq!(
                        format!(
                            "{}{}{point}{}{}{}",
                            sign(form.sign()),
                            form.integer().unwrap_or(""),
                            form.fraction().unwrap_or(""),
                            sign(form.exponent_sign()),
                            form.exponent().unwrap_or("")
                        ),
                        without_exponent_letter
                    );
                }
                NumberForm::SpecialValue(form) => {
                    assert_eq!(form.to_f64().is_nan(), text == ".nan");
                    assert_eq!(form.to_f64() < 0.0, text.starts_with('-'));
                }
                other => panic!("{other:?}"),
            }
        }
    }
}
