//! Sorgu dili: `tür = nokta ve içinde(parsel 128/4) ve kot arasında 920 925`. Türkçe ve İngilizce sözcükler birlikte çalışır;
//! büyük–küçük harf ve Türkçe harflerin noktası ayırt edilmez. Hata, metindeki yeriyle bildirilir.

use crate::index::{parallel, Index};
use crate::prims::{self, dist, Prim, P2};
use crate::region::{Fence, Region};
use crate::select::{is_label, measure, outline, plain_text};
use crate::track::Track;
use crate::{ops, Editor};
use pegax_model::{EntRef, Entity, Kind};
use serde::Serialize;

/// Anlaşılmayan ya da çizimde karşılığı olmayan yer; harf sırası.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Mistake {
    pub code: &'static str,
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Word(String),
    /// tırnak içinde
    Text(String),
    /// köşeli ayraç içinde: ek veri alanı
    Data(String),
    Op(Op),
    Open,
    Close,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}
#[derive(Clone, Debug)]
struct Piece {
    token: Token,
    from: usize,
    to: usize,
}

/// Küçük harf; Türkçe harfler noktasız ve şapkasız eşlenir.
pub fn fold(s: &str) -> String {
    let one = |c: char| match c {
        'I' | 'İ' | 'ı' => 'i',
        'Ç' | 'ç' => 'c',
        'Ğ' | 'ğ' => 'g',
        'Ö' | 'ö' => 'o',
        'Ş' | 'ş' => 's',
        'Ü' | 'ü' | 'û' => 'u',
        'â' => 'a',
        'î' => 'i',
        c => c.to_lowercase().next().unwrap_or(c),
    };
    s.chars().map(one).collect()
}

fn scan(s: &str) -> Result<Vec<Piece>, Mistake> {
    let c: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        let from = i;
        i += 1;
        let next = c.get(i).copied();
        let token = match c[from] {
            c if c.is_whitespace() => continue,
            ',' | ';' => continue,
            '(' => Token::Open,
            ')' => Token::Close,
            '=' => Token::Op(Op::Eq),
            '≠' => Token::Op(Op::Ne),
            '≤' => Token::Op(Op::Le),
            '≥' => Token::Op(Op::Ge),
            '!' if next == Some('=') => {
                i += 1;
                Token::Op(Op::Ne)
            }
            '<' | '>' => {
                let (alone, with) = if c[from] == '<' { (Op::Lt, Op::Le) } else { (Op::Gt, Op::Ge) };
                match next {
                    Some('=') => {
                        i += 1;
                        Token::Op(with)
                    }
                    Some('>') if c[from] == '<' => {
                        i += 1;
                        Token::Op(Op::Ne)
                    }
                    _ => Token::Op(alone),
                }
            }
            '"' | '“' | '”' => {
                while i < c.len() && !matches!(c[i], '"' | '“' | '”') {
                    i += 1;
                }
                if i == c.len() {
                    return Err(Mistake { code: "quote", from, to: c.len() });
                }
                i += 1;
                Token::Text(c[from + 1..i - 1].iter().collect())
            }
            '[' => {
                while i < c.len() && c[i] != ']' {
                    i += 1;
                }
                if i == c.len() || i == from + 1 {
                    return Err(Mistake { code: "field", from, to: i });
                }
                i += 1;
                Token::Data(c[from + 1..i - 1].iter().collect())
            }
            '!' => return Err(Mistake { code: "char", from, to: i }),
            _ => {
                let part = |k: usize| {
                    // sayının içindeki virgül ondalıktır
                    let digit = |k: Option<&char>| k.is_some_and(|c| c.is_ascii_digit());
                    match c[k] {
                        ',' => digit(c.get(k.wrapping_sub(1))) && digit(c.get(k + 1)),
                        c => !c.is_whitespace() && !"()=!<>\"“”≠≤≥;".contains(c),
                    }
                };
                while i < c.len() && part(i) {
                    i += 1;
                }
                Token::Word(c[from..i].iter().collect())
            }
        };
        out.push(Piece { token, from, to: i });
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Type,
    Layer,
    Color,
    Linetype,
    Length,
    Area,
    Closed,
    Level,
    Code,
    Name,
    Block,
    Text,
    Radius,
    Height,
}
/// Alanlar: Türkçe ve İngilizce adları.
const FIELDS: [(Field, &[&str]); 14] = [
    (Field::Type, &["tür", "type", "kind"]),
    (Field::Layer, &["katman", "tabaka", "layer"]),
    (Field::Color, &["renk", "color", "colour"]),
    (Field::Linetype, &["çizgitipi", "linetype"]),
    (Field::Length, &["uzunluk", "boy", "length"]),
    (Field::Area, &["alan", "area"]),
    (Field::Closed, &["kapalı", "closed"]),
    (Field::Level, &["kot", "elevation", "z"]),
    (Field::Code, &["kod", "code"]),
    (Field::Name, &["no", "ad", "name", "number"]),
    (Field::Block, &["blok", "block"]),
    (Field::Text, &["yazı", "text"]),
    (Field::Radius, &["yarıçap", "radius"]),
    (Field::Height, &["yükseklik", "height"]),
];
impl Field {
    fn is_number(self) -> bool {
        matches!(self, Field::Length | Field::Area | Field::Level | Field::Radius | Field::Height)
    }
}

/// Türlerin adları; [`crate::select::type_of`].
const KINDS: [(&[&str], &[&str]); 19] = [
    (&["Point"], &["nokta", "point"]),
    (&["Line"], &["çizgi", "doğru", "line"]),
    (&["LwPolyline", "Polyline", "Polygon"], &["çoklu çizgi", "polyline"]),
    (&["Polygon"], &["poligon", "polygon"]),
    (&["Circle"], &["daire", "çember", "circle"]),
    (&["Arc"], &["yay", "arc"]),
    (&["Text", "MText"], &["yazı", "metin", "text"]),
    (&["Insert"], &["blok", "block", "insert"]),
    (&["Attrib"], &["öznitelik", "attribute"]),
    (&["Hatch"], &["tarama", "hatch"]),
    (&["Spline"], &["eğri", "spline"]),
    (&["Ray"], &["yardımcı çizgi", "ray"]),
    (&["Ellipse"], &["elips", "ellipse"]),
    (&["Dimension"], &["ölçü", "dimension"]),
    (&["Leader"], &["kılavuz", "leader"]),
    (&["Solid", "Trace"], &["dolgu", "solid"]),
    (&["Face3d"], &["yüz", "3b yüz", "3dface", "face"]),
    (&["Ole2Frame"], &["gömülü", "embedded"]),
    (&["Other"], &["öteki", "other"]),
];
/// ACI renkleri.
const COLORS: [(i32, &[&str]); 9] = [
    (256, &["katman", "katmandan", "bylayer"]),
    (0, &["blok", "bloktan", "byblock"]),
    (1, &["kırmızı", "red"]),
    (2, &["sarı", "yellow"]),
    (3, &["yeşil", "green"]),
    (4, &["camgöbeği", "cyan"]),
    (5, &["mavi", "blue"]),
    (6, &["mor", "eflatun", "magenta"]),
    (7, &["beyaz", "siyah", "white", "black"]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    /// kapanması unutulmuş çizgi
    Open,
    Twin,
    Zero,
    Crossed,
    /// içinde yazısı olmayan alan
    Nameless,
}
const CHECKS: [(Check, &[&str]); 5] = [
    (Check::Open, &["açık poligon", "kapanmamış poligon", "open polygon"]),
    (Check::Twin, &["çift nesne", "çift çizgi", "duplicate object", "duplicate"]),
    (Check::Zero, &["sıfır uzunluk", "zero length"]),
    (Check::Crossed, &["kendini kesen", "self intersecting"]),
    (Check::Nameless, &["etiketsiz", "yazısız", "unlabeled", "unlabelled"]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Relation {
    Inside,
    Meets,
    Outside,
    Distance,
}
const RELATIONS: [(Relation, &[&str]); 4] = [
    (Relation::Inside, &["içinde", "inside", "within"]),
    (Relation::Meets, &["kesişir", "intersects", "crosses"]),
    (Relation::Outside, &["dışında", "outside"]),
    (Relation::Distance, &["uzaklık", "distance"]),
];

#[derive(Clone, Debug, PartialEq)]
enum Target {
    Parcel(String),
    Point(String),
    Layer(String),
    Selection,
    Fence,
    Axis,
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    And(Vec<Node>),
    Or(Vec<Node>),
    Not(Box<Node>),
    Types(Vec<&'static str>, bool),
    /// yazılı alan: örnek (`*` her şey) ya da parçası
    Text(Field, Match, bool),
    Number(Field, Range),
    /// ek veri: adı `fold`'lanmış
    Data(String, Test),
    Color(i32, bool),
    Closed(bool),
    Check(Check),
    Place(Relation, Target, Range, [usize; 2]),
}
#[derive(Clone, Debug, PartialEq)]
enum Test {
    Text(Match, bool),
    Number(Range),
}
#[derive(Clone, Debug, PartialEq)]
enum Match {
    /// `*` ile ayrılmış parçalar
    Like(Vec<String>),
    Contains(String),
    Starts(String),
}
impl Match {
    fn on(&self, s: &str) -> bool {
        let s = fold(s.trim());
        match self {
            Match::Contains(v) => s.contains(v),
            Match::Starts(v) => s.starts_with(v),
            Match::Like(v) if v.len() == 1 => s == v[0],
            Match::Like(v) => {
                let Some(mut rest) = s.strip_prefix(&v[0][..]) else { return false };
                for part in &v[1..v.len() - 1] {
                    let Some(k) = rest.find(&part[..]) else { return false };
                    rest = &rest[k + part.len()..];
                }
                rest.ends_with(&v[v.len() - 1][..])
            }
        }
    }
}
/// Sayı aralığı; uçları içeride mi, dışı mı isteniyor.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Range {
    from: f64,
    to: f64,
    ends: bool,
    not: bool,
}
impl Range {
    const ANY: Range = Range { from: f64::NEG_INFINITY, to: f64::INFINITY, ends: true, not: false };
    fn of(op: Op, v: f64) -> Range {
        // eşitlik, yazılabilen en küçük fark kadar gevşektir
        let same = Range { from: v - 1e-6, to: v + 1e-6, ends: true, not: false };
        match op {
            Op::Eq => same,
            Op::Ne => Range { not: true, ..same },
            Op::Lt => Range { to: v, ends: false, ..Range::ANY },
            Op::Gt => Range { from: v, ends: false, ..Range::ANY },
            Op::Le => Range { to: v, ..Range::ANY },
            Op::Ge => Range { from: v, ..Range::ANY },
        }
    }
    fn on(&self, v: f64) -> bool {
        (if self.ends { v >= self.from && v <= self.to } else { v > self.from && v < self.to }) != self.not
    }
}

/// Anlaşılmış sorgu.
#[derive(Clone, Debug, PartialEq)]
pub struct Query(Node);

struct Parser {
    list: Vec<Piece>,
    at: usize,
    end: usize,
}
const JOINS: [&str; 7] = ["ve", "and", "veya", "ya da", "or", "değil", "not"];

impl Parser {
    fn wrong<T>(&self, code: &'static str) -> Result<T, Mistake> {
        let (from, to) = self.list.get(self.at).map_or((self.end, self.end), |p| (p.from, p.to));
        Err(Mistake { code: if self.at == self.list.len() && code != "empty" { "end" } else { code }, from, to })
    }
    fn word(&self, k: usize) -> Option<String> {
        match &self.list.get(self.at + k)?.token {
            Token::Word(w) => Some(fold(w)),
            _ => None,
        }
    }
    /// Sıradaki sözcükler bu adlardan biri mi; öyleyse geçer.
    fn takes(&mut self, names: &[&str]) -> bool {
        for n in names {
            let want: Vec<String> = n.split(' ').map(fold).collect();
            if want.iter().enumerate().all(|(k, w)| self.word(k).as_ref() == Some(w)) {
                self.at += want.len();
                return true;
            }
        }
        false
    }
    fn table<T: Copy>(&mut self, table: &[(T, &[&str])]) -> Option<T> {
        table.iter().find(|r| self.takes(r.1)).map(|r| r.0)
    }
    fn either(&mut self) -> Result<Node, Mistake> {
        let mut list = vec![self.both()?];
        while self.takes(&["veya", "ya da", "or"]) {
            list.push(self.both()?);
        }
        Ok(if list.len() == 1 { list.remove(0) } else { Node::Or(list) })
    }
    fn both(&mut self) -> Result<Node, Mistake> {
        let mut list = vec![self.one()?];
        while self.takes(&["ve", "and"]) {
            list.push(self.one()?);
        }
        Ok(if list.len() == 1 { list.remove(0) } else { Node::And(list) })
    }
    fn one(&mut self) -> Result<Node, Mistake> {
        if self.takes(&["değil", "not"]) {
            return Ok(Node::Not(Box::new(self.one()?)));
        }
        match self.list.get(self.at).map(|p| &p.token) {
            Some(Token::Open) => {
                self.at += 1;
                let n = self.either()?;
                self.close()?;
                return Ok(n);
            }
            Some(Token::Data(name)) => {
                let name = fold(name.trim());
                self.at += 1;
                return Ok(Node::Data(name, self.test()?));
            }
            Some(Token::Word(w)) => {
                // veri.malik
                let w = fold(w);
                if let Some(name) = w.strip_prefix("veri.").or_else(|| w.strip_prefix("data.")).filter(|n| !n.is_empty()) {
                    let name = name.to_owned();
                    self.at += 1;
                    return Ok(Node::Data(name, self.test()?));
                }
            }
            _ => return self.wrong("field"),
        }
        if let Some(c) = self.table(&CHECKS) {
            return Ok(Node::Check(c));
        }
        if self.list.get(self.at + 1).is_some_and(|p| p.token == Token::Open) {
            if let Some(r) = self.table(&RELATIONS) {
                return self.place(r);
            }
        }
        let Some(f) = self.table(&FIELDS) else { return self.wrong("field") };
        self.compare(f)
    }
    fn close(&mut self) -> Result<(), Mistake> {
        if self.list.get(self.at).is_none_or(|p| p.token != Token::Close) {
            // kapanmayan ayraç da, arada kalan sözcük de buradadır
            return self.wrong("join");
        }
        self.at += 1;
        Ok(())
    }
    fn number(&mut self) -> Result<f64, Mistake> {
        let v = match self.list.get(self.at).map(|p| &p.token) {
            Some(Token::Word(w)) => w.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()),
            _ => None,
        };
        let Some(v) = v else { return self.wrong("number") };
        self.at += 1;
        Ok(v)
    }
    fn between(&mut self) -> Result<Range, Mistake> {
        let a = self.number()?;
        if self.word(0).is_some_and(|w| w == "ve" || w == "and" || w == "ile") {
            self.at += 1;
        }
        let b = self.number()?;
        Ok(Range { from: a.min(b), to: a.max(b), ..Range::ANY })
    }
    fn range(&mut self) -> Result<Range, Mistake> {
        if self.takes(&["arasında", "between"]) {
            return self.between();
        }
        let Some(op) = self.op() else { return self.wrong("operator") };
        Ok(Range::of(op, self.number()?))
    }
    fn op(&mut self) -> Option<Op> {
        let Token::Op(o) = self.list.get(self.at)?.token else { return None };
        self.at += 1;
        Some(o)
    }
    fn text(&mut self) -> Result<String, Mistake> {
        let v = match self.list.get(self.at).map(|p| &p.token) {
            Some(Token::Text(s)) => s.clone(),
            Some(Token::Word(w)) if !JOINS.contains(&&fold(w)[..]) => w.clone(),
            _ => return self.wrong("value"),
        };
        self.at += 1;
        Ok(v)
    }
    /// Ek verinin sınaması: yazı ya da sayı.
    fn test(&mut self) -> Result<Test, Mistake> {
        if self.takes(&["içerir", "contains"]) {
            return Ok(Test::Text(Match::Contains(fold(&self.text()?)), true));
        }
        if self.takes(&["ile başlar", "starts with", "startswith"]) {
            return Ok(Test::Text(Match::Starts(fold(&self.text()?)), true));
        }
        let start = self.at;
        match self.op() {
            Some(o @ (Op::Eq | Op::Ne)) => {
                let like = fold(&self.text()?).split('*').map(str::to_owned).collect();
                Ok(Test::Text(Match::Like(like), o == Op::Eq))
            }
            _ => {
                self.at = start;
                Ok(Test::Number(self.range()?))
            }
        }
    }
    fn compare(&mut self, f: Field) -> Result<Node, Mistake> {
        if f.is_number() {
            return Ok(Node::Number(f, self.range()?));
        }
        if f == Field::Closed {
            let Some(op) = self.op() else { return Ok(Node::Closed(true)) };
            let yes = self.takes(&["evet", "doğru", "yes", "true", "1"]);
            if !matches!(op, Op::Eq | Op::Ne) || !yes && !self.takes(&["hayır", "yanlış", "no", "false", "0"]) {
                return self.wrong("value");
            }
            return Ok(Node::Closed(yes == (op == Op::Eq)));
        }
        let written = matches!(f, Field::Layer | Field::Linetype | Field::Code | Field::Name | Field::Block | Field::Text);
        if written && self.takes(&["içerir", "contains"]) {
            return Ok(Node::Text(f, Match::Contains(fold(&self.text()?)), true));
        }
        if written && self.takes(&["ile başlar", "starts with", "startswith"]) {
            return Ok(Node::Text(f, Match::Starts(fold(&self.text()?)), true));
        }
        let start = self.at;
        let want = match self.op() {
            Some(Op::Eq) => true,
            Some(Op::Ne) => false,
            _ => {
                self.at = start;
                // numara aralığı: `no arasında 100 200`
                if f == Field::Name {
                    return Ok(Node::Number(f, self.range()?));
                }
                return self.wrong("operator");
            }
        };
        match f {
            Field::Type => match KINDS.iter().find(|k| self.takes(k.1)) {
                Some(k) => Ok(Node::Types(k.0.to_vec(), want)),
                None => self.wrong("kind"),
            },
            Field::Color => {
                if let Some(c) = self.table(&COLORS) {
                    return Ok(Node::Color(c, want));
                }
                match self.word(0).and_then(|w| w.parse().ok()).filter(|c| (0..=256).contains(c)) {
                    Some(c) => {
                        self.at += 1;
                        Ok(Node::Color(c, want))
                    }
                    None => self.wrong("color"),
                }
            }
            _ => Ok(Node::Text(f, Match::Like(fold(&self.text()?).split('*').map(str::to_owned).collect()), want)),
        }
    }
    fn place(&mut self, r: Relation) -> Result<Node, Mistake> {
        self.at += 1;
        let from = self.at;
        let named = |p: &mut Parser| -> Result<String, Mistake> {
            let mut v = vec![];
            while p.list.get(p.at).is_some_and(|p| matches!(p.token, Token::Word(_) | Token::Text(_))) {
                v.push(match &p.list[p.at].token {
                    Token::Word(s) | Token::Text(s) => s.clone(),
                    _ => unreachable!(),
                });
                p.at += 1;
            }
            if v.is_empty() {
                return p.wrong("value");
            }
            Ok(fold(&v.join(" ")))
        };
        let target = if self.takes(&["parsel", "parcel"]) {
            Target::Parcel(named(self)?)
        } else if self.takes(&["nokta", "point"]) {
            Target::Point(named(self)?)
        } else if self.takes(&["katman", "layer"]) {
            Target::Layer(named(self)?)
        } else if self.takes(&["seçim", "selection"]) {
            Target::Selection
        } else if self.takes(&["çit", "fence"]) {
            Target::Fence
        } else if self.takes(&["eksen", "axis"]) {
            Target::Axis
        } else {
            return self.wrong("target");
        };
        let span = [self.list[from].from, self.list[self.at - 1].to];
        self.close()?;
        let range = if r == Relation::Distance { self.range()? } else { Range::ANY };
        Ok(Node::Place(r, target, range, span))
    }
}

impl Query {
    pub fn parse(s: &str) -> Result<Query, Mistake> {
        let list = scan(s)?;
        let mut p = Parser { list, at: 0, end: s.chars().count() };
        if p.list.is_empty() {
            return p.wrong("empty");
        }
        let n = p.either()?;
        if p.at < p.list.len() {
            return p.wrong("join");
        }
        Ok(Query(n))
    }
    /// Sonuç, nesnenin yalnız kendisine mi bağlı? Değilse başka nesne değişince de yenilenir.
    pub fn is_local(&self) -> bool {
        fn local(n: &Node) -> bool {
            match n {
                Node::And(v) | Node::Or(v) => v.iter().all(local),
                Node::Not(n) => local(n),
                Node::Place(..) => false,
                Node::Check(c) => !matches!(c, Check::Twin | Check::Nameless),
                _ => true,
            }
        }
        local(&self.0)
    }
    /// `eksen` geçiyor mu?
    pub fn uses_axis(&self) -> bool {
        fn uses(n: &Node) -> bool {
            match n {
                Node::And(v) | Node::Or(v) => v.iter().any(uses),
                Node::Not(n) => uses(n),
                Node::Place(_, t, ..) => *t == Target::Axis,
                _ => false,
            }
        }
        uses(&self.0)
    }
}

/// Sorguda adı geçebilenler.
#[derive(Clone, Default)]
pub struct Scope<'a> {
    pub selection: &'a [u32],
    pub fence: Option<&'a Fence>,
}

/// Çizime bağlanmış sorgu: adlar ve yerler bir kez çözülür.
enum Bound {
    And(Vec<Bound>),
    Or(Vec<Bound>),
    Not(Box<Bound>),
    Types(Vec<&'static str>, bool),
    /// ad sırasına göre
    Named(Vec<bool>, bool),
    Text(Field, Match, bool),
    Number(Field, Range),
    Data(String, Test),
    Color(i32, bool),
    Closed(bool),
    Check(Check),
    /// önceden bulunanlar
    Among(Vec<bool>),
}

impl Editor {
    /// Sorguya uyan, `visible` katmanlardaki nesneler.
    pub fn ask(&mut self, q: &Query, scope: &Scope, visible: &[bool]) -> Result<Vec<u32>, Mistake> {
        self.prepare();
        let all = self.on_layers(visible);
        self.ask_among(q, scope, all)
    }
    pub(crate) fn ask_among(&mut self, q: &Query, scope: &Scope, ids: Vec<u32>) -> Result<Vec<u32>, Mistake> {
        self.prepare();
        let b = self.bind(&q.0, scope)?;
        let on = parallel(ids.len(), |k| self.fits(&b, &self.doc.entities.get(ids[k] as usize)));
        Ok(ids.into_iter().zip(on).filter(|v| v.1).map(|v| v.0).collect())
    }

    fn bind(&mut self, n: &Node, scope: &Scope) -> Result<Bound, Mistake> {
        let list = |e: &mut Editor, v: &[Node]| -> Result<Vec<Bound>, Mistake> {
            let mut out: Vec<Bound> = v.iter().map(|n| e.bind(n, scope)).collect::<Result<_, _>>()?;
            // ucuz sınama önce
            out.sort_by_key(cost);
            Ok(out)
        };
        Ok(match n {
            Node::And(v) => Bound::And(list(self, v)?),
            Node::Or(v) => Bound::Or(list(self, v)?),
            Node::Not(n) => Bound::Not(Box::new(self.bind(n, scope)?)),
            Node::Types(v, want) => Bound::Types(v.clone(), *want),
            Node::Text(Field::Layer, m, want) => {
                let of = self.layer_index();
                let names = 0..=self.doc.names().len() as u32;
                Bound::Named(names.map(|n| self.doc.layers.get(of(pegax_model::NameId(n))).is_some_and(|l| m.on(&l.name))).collect(), *want)
            }
            Node::Text(f, m, want) => Bound::Text(*f, m.clone(), *want),
            Node::Number(f, r) => Bound::Number(*f, *r),
            Node::Data(n, t) => Bound::Data(n.clone(), t.clone()),
            Node::Color(c, want) => Bound::Color(*c, *want),
            Node::Closed(c) => Bound::Closed(*c),
            Node::Check(Check::Twin) => Bound::Among(self.twins()),
            Node::Check(Check::Nameless) => Bound::Among(self.nameless()),
            Node::Check(c) => Bound::Check(*c),
            Node::Place(r, t, range, span) => Bound::Among(self.place(*r, t, *range, *span, scope)?),
        })
    }

    fn fits(&self, b: &Bound, e: &EntRef) -> bool {
        match b {
            Bound::And(v) => v.iter().all(|b| self.fits(b, e)),
            Bound::Or(v) => v.iter().any(|b| self.fits(b, e)),
            Bound::Not(b) => !self.fits(b, e),
            Bound::Types(v, want) => v.contains(&crate::select::type_of(e)) == *want,
            Bound::Named(v, want) => v[(e.layer().0 as usize).min(v.len() - 1)] == *want,
            Bound::Text(f, m, want) => self.text_of(*f, e).is_some_and(|s| m.on(&s) == *want),
            Bound::Number(f, r) => self.numbers_of(*f, e, r),
            Bound::Data(name, t) => e.data().iter().find(|d| fold(&d.0) == *name).is_some_and(|(_, v)| match t {
                Test::Text(m, want) => m.on(v) == *want,
                Test::Number(r) => v.trim().replace(',', ".").parse().is_ok_and(|v| r.on(v)),
            }),
            Bound::Color(c, want) => (e.color() == *c) == *want,
            Bound::Closed(c) => measure(&self.doc, e).is_some_and(|m| m.closed == *c),
            Bound::Check(c) => self.check(*c, e),
            Bound::Among(v) => v.get(e.id() as usize).copied().unwrap_or(false),
        }
    }
    /// Nesnede bulunmayan alan yoktur: karşılaştırmaya uymaz.
    fn text_of<'a>(&'a self, f: Field, e: &EntRef<'a>) -> Option<std::borrow::Cow<'a, str>> {
        let some = |s: Option<&'a str>| s.filter(|s| !s.trim().is_empty()).map(Into::into);
        match (f, e.kind()) {
            (Field::Code, Kind::Point) => some(e.str(1)),
            (Field::Name, Kind::Point) => some(e.str(0)),
            (Field::Block, Kind::Insert) => some(e.str(0)),
            (Field::Text, Kind::Text | Kind::Attrib) => some(e.str(0)),
            (Field::Text, Kind::MText) => plain_text(e).map(Into::into),
            (Field::Linetype, _) => {
                let own = self.doc.name(e.linetype()).filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("bylayer"));
                let layer = || self.doc.name(e.layer()).and_then(|n| Some(&self.doc.layers[self.doc.layer_id(n)?]));
                Some(own.or_else(|| layer()?.linetype.as_deref()).unwrap_or("Continuous").into())
            }
            _ => None,
        }
    }
    fn numbers_of(&self, f: Field, e: &EntRef, r: &Range) -> bool {
        let v = e.f();
        let some = |v: Option<f64>| v.is_some_and(|v| r.on(v));
        match f {
            Field::Name => some((e.kind() == Kind::Point).then(|| e.str(0).and_then(serial)).flatten()),
            Field::Length => some(measure(&self.doc, e).map(|m| m.length)),
            Field::Area => some(measure(&self.doc, e).filter(|m| m.closed).map(|m| m.area)),
            Field::Radius => some(matches!(e.kind(), Kind::Circle | Kind::Arc).then(|| v[3])),
            Field::Height => some(matches!(e.kind(), Kind::Text | Kind::Attrib | Kind::MText).then(|| v[3])),
            // kotu değişen çizginin bütün köşeleri uymalı
            Field::Level => match e.kind() {
                Kind::Line => r.on(v[2]) && r.on(v[5]),
                Kind::Polyline => !v.is_empty() && v.as_chunks::<4>().0.iter().all(|p| r.on(p[2])),
                Kind::LwPolyline => r.on(e.elevation().unwrap_or(v[0])),
                Kind::Circle | Kind::Arc | Kind::Point | Kind::Text | Kind::Attrib | Kind::MText | Kind::Insert => {
                    !v[2].is_nan() && r.on(v[2])
                }
                _ => false,
            },
            _ => false,
        }
    }
    fn check(&self, c: Check, e: &EntRef) -> bool {
        let line = matches!(e.kind(), Kind::Line | Kind::LwPolyline | Kind::Polyline | Kind::Arc | Kind::Circle);
        match c {
            Check::Zero if line => measure(&self.doc, e).is_none_or(|m| m.length <= 1e-6),
            // başı ile sonu arasındaki açıklık, boyunun onda birinden azsa kapatılması unutulmuştur
            Check::Open if matches!(e.kind(), Kind::LwPolyline | Kind::Polyline) => ops::to_track(&Entity::of(&self.doc, e))
                .filter(|t| !t.closed && t.els.len() >= 3)
                .is_some_and(|t| dist(t.els[0].at(0.0), t.els[t.els.len() - 1].at(1.0)) <= 0.1 * t.length()),
            Check::Crossed if matches!(e.kind(), Kind::LwPolyline | Kind::Polyline) => {
                ops::to_track(&Entity::of(&self.doc, e)).is_some_and(|t| crosses_itself(&t))
            }
            _ => false,
        }
    }

    /// Aynı yerdeki aynı nesnenin sonradan çizilenleri: silinince çizim değişmez.
    fn twins(&self) -> Vec<bool> {
        const TOL: f64 = 1e-6;
        let ids: Vec<u32> = self.on_layers(&[]);
        let mut list: Vec<(f64, f64, u32)> =
            ids.into_iter().map(|i| (self.index.get(i), i)).filter(|(b, _)| b[0] <= b[2]).map(|(b, i)| (b[0], b[1], i)).collect();
        list.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut out = vec![false; self.doc.entities.len()];
        let mut from = 0;
        while from < list.len() {
            let mut to = from + 1;
            while to < list.len() && list[to].0 - list[to - 1].0 <= TOL {
                to += 1;
            }
            let run = &mut list[from..to];
            run.sort_unstable_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
            for i in 0..run.len() {
                for j in (0..i).rev().take_while(|j| run[i].1 - run[*j].1 <= TOL) {
                    let (a, b) = (run[i].2, run[j].2);
                    let (p, q) = (self.index.get(a), self.index.get(b));
                    if (0..4).all(|k| (p[k] - q[k]).abs() <= TOL) && !(out[a as usize] && out[b as usize]) && self.same(a, b, TOL) {
                        out[a.max(b) as usize] = true;
                    }
                }
            }
            from = to;
        }
        out
    }
    fn same(&self, a: u32, b: u32, tol: f64) -> bool {
        let (e, f) = (self.doc.entities.get(a as usize), self.doc.entities.get(b as usize));
        if let (Some(a), Some(b)) = (measure(&self.doc, &e), measure(&self.doc, &f)) {
            if (a.length - b.length).abs() > tol * 10.0 || a.closed != b.closed {
                return false;
            }
            let track = |e: &EntRef| ops::to_track(&Entity::of(&self.doc, e));
            let (Some(s), Some(t)) = (track(&e), track(&f)) else { return false };
            // her parçanın ortası ve ucu ötekinin üstünde; boyları da eşit
            let on = |s: &Track, t: &Track| s.els.iter().all(|e| [0.0, 0.5].iter().all(|k| t.nearest(e.at(*k)).1 <= tol));
            return on(&s, &t) && on(&t, &s);
        }
        e.kind() == f.kind()
            && [0, 1].iter().all(|k| e.str(*k) == f.str(*k))
            && e.f().len() == f.f().len()
            && e.f().iter().zip(f.f()).all(|(a, b)| (a - b).abs() <= tol || a.is_nan() && b.is_nan())
            && match (e.hatch(), f.hatch()) {
                (Some(a), Some(b)) => a.loops == b.loops && a.name == b.name,
                (None, None) => true,
                _ => false,
            }
    }
    /// İçinde yazı bulunmayan kapalı çizgiler.
    fn nameless(&self) -> Vec<bool> {
        let points = self.point_layers();
        let texts: Vec<P2> = self
            .on_layers(&[])
            .into_iter()
            .map(|i| self.doc.entities.get(i as usize))
            .filter(|e| is_label(e, &points) && plain_text(e).is_some_and(|s| !s.trim().is_empty()))
            .map(|e| [e.f()[0], e.f()[1]])
            .collect();
        let index: Index = texts.iter().map(|p| [p[0], p[1], p[0], p[1]]).collect();
        parallel(self.doc.entities.len(), |i| {
            let e = self.doc.entities.get(i);
            if e.is_hidden() || !matches!(e.kind(), Kind::LwPolyline | Kind::Polyline | Kind::Circle) {
                return false;
            }
            let Some(t) = ops::to_track(&Entity::of(&self.doc, &e)).filter(|t| t.closed) else { return false };
            let v = outline(&t);
            !index.query(self.index.get(i as u32)).into_iter().any(|k| prims::inside(&v, texts[k as usize]))
        })
    }

    fn place(&mut self, r: Relation, t: &Target, range: Range, span: [usize; 2], scope: &Scope) -> Result<Vec<bool>, Mistake> {
        let (regions, own) = self.target(t, scope).ok_or(Mistake { code: "missing", from: span[0], to: span[1] })?;
        if r == Relation::Inside && !regions.iter().any(Region::is_closed) {
            return Err(Mistake { code: "open", from: span[0], to: span[1] });
        }
        let mut out = vec![false; self.doc.entities.len()];
        // sınır yoksa bakılacak en uzak yer; "daha uzak" olanlar yakındakilerin dışındakilerdir
        let far = range.to.is_infinite();
        let limit = if r == Relation::Distance {
            if far {
                range.from
            } else {
                range.to
            }
        } else {
            0.0
        };
        let mut best = vec![f64::INFINITY; if r == Relation::Distance { out.len() } else { 0 }];
        let seen = self.on(&[]);
        let one = |region: &Region| -> Vec<(u32, f64)> {
            let mut ids = self.index.query(&crate::index::grown(&region.bounds, limit.max(0.0)));
            ids.retain(|i| seen(*i));
            let found = parallel(ids.len(), |k| {
                let list: Vec<Prim> = prims::of(&self.doc, ids[k] as usize);
                match r {
                    Relation::Distance => region.gap(&list, limit),
                    Relation::Inside => (region.is_closed() && region.relation(&list).inside).then_some(0.0),
                    _ => region.relation(&list).touches.then_some(0.0),
                }
            });
            ids.into_iter().zip(found).filter_map(|(i, d)| Some((i, d?))).collect()
        };
        for (i, d) in parallel(regions.len(), |k| one(&regions[k])).into_iter().flatten() {
            out[i as usize] = true;
            if let Some(b) = best.get_mut(i as usize) {
                *b = b.min(d);
            }
        }
        match r {
            Relation::Outside => out.iter_mut().for_each(|v| *v = !*v),
            // bakılan yerin dışındakiler sınırdan uzaktır
            Relation::Distance => {
                out.iter_mut().zip(&best).for_each(|(v, d)| *v = if d.is_finite() { range.on(*d) } else { far || range.not })
            }
            _ => {}
        }
        own.into_iter().for_each(|i| out[i as usize] = false);
        Ok(out)
    }
    /// Adı geçen yerin sınırları ve kendisi olan nesneler.
    fn target(&mut self, t: &Target, scope: &Scope) -> Option<(Vec<Region>, Vec<u32>)> {
        let of = |e: &Editor, ids: Vec<u32>| {
            let on = |i: &u32| Region::of_track(&ops::to_track(&e.entity(*i).ok()?)?);
            let node = |i: &u32| {
                prims::of(&e.doc, *i as usize).into_iter().find_map(|p| match p {
                    Prim::Node { p, .. } => Region::new(vec![prims::El::Seg([p[0], p[1]], [p[0], p[1]])], false),
                    _ => None,
                })
            };
            let list: Vec<Region> = ids.iter().filter_map(|i| on(i).or_else(|| node(i))).collect();
            (!list.is_empty()).then_some((list, ids))
        };
        match t {
            Target::Axis => Some((vec![Region::of_track(self.axis.as_ref()?)?], vec![])),
            Target::Fence => Some((vec![Region::of(scope.fence?)?], vec![])),
            Target::Selection => of(self, scope.selection.iter().copied().filter(|i| self.alive(*i)).collect()),
            Target::Layer(name) => {
                let m = Match::Like(name.split('*').map(str::to_owned).collect());
                let on: Vec<bool> = self.doc.layers.iter().map(|l| m.on(&l.name)).collect();
                let ids = self.on_layers(&on);
                of(self, ids)
            }
            Target::Point(name) => {
                let id = self.point_named(name)?;
                of(self, vec![id])
            }
            Target::Parcel(name) => {
                let points = self.point_layers();
                let texts: Vec<P2> = self
                    .on_layers(&[])
                    .into_iter()
                    .map(|i| self.doc.entities.get(i as usize))
                    .filter(|e| {
                        is_label(e, &points) && plain_text(e).is_some_and(|s| s.lines().next().is_some_and(|l| fold(l.trim()) == *name))
                    })
                    .map(|e| [e.f()[0], e.f()[1]])
                    .collect();
                let ids: Vec<u32> = texts.into_iter().filter_map(|p| self.around(p, &[])).collect();
                of(self, ids)
            }
        }
    }
    /// Adı `name` olan nokta; son çizileni. Adı yazılmamış noktada yanındaki yazının ilk sözcüğü.
    pub fn point_named(&mut self, name: &str) -> Option<u32> {
        let name = fold(name.trim());
        let t = &self.doc.entities;
        let is = |i: &u32| {
            let e = t.get(*i as usize);
            e.kind() == Kind::Point && !e.is_hidden() && !e.is_paper() && e.str(0).is_some_and(|s| fold(s.trim()) == name)
        };
        if let Some(id) = (0..t.len() as u32).rev().find(is) {
            return Some(id);
        }
        let label = |i: &u32| {
            let e = t.get(*i as usize);
            !e.is_hidden() && !e.is_paper() && caption(&e).is_some_and(|c| fold(&c.0) == name)
        };
        let texts: Vec<u32> = (0..t.len() as u32).rev().filter(label).collect();
        texts.into_iter().find_map(|i| {
            let (_, p, h) = caption(&self.doc.entities.get(i as usize))?;
            let far = |d: &Self, i: u32| {
                let f = d.doc.entities.get(i as usize).f();
                dist(p, [f[0], f[1]])
            };
            let near = self.near(&[p[0] - h, p[1] - h, p[0] + h, p[1] + h], &[]);
            let points = near.into_iter().filter(|i| self.doc.entities.get(*i as usize).kind() == Kind::Point).map(|i| (far(self, i), i));
            points.filter(|c| c.0 <= h).min_by(|a, b| a.0.total_cmp(&b.0)).map(|c| c.1)
        })
    }
    /// Adı yazılmamış noktanın yanındaki yazının ilk sözcüğü.
    pub(crate) fn beside(&mut self, p: P2) -> Option<String> {
        let near = self.near(&[p[0] - BESIDE, p[1] - BESIDE, p[0] + BESIDE, p[1] + BESIDE], &[]);
        let names = near.into_iter().filter_map(|i| {
            let (name, q, h) = caption(&self.doc.entities.get(i as usize))?;
            Some((dist(p, q), name)).filter(|c| c.0 <= h)
        });
        names.min_by(|a, b| a.0.total_cmp(&b.0)).map(|c| c.1)
    }
}

/// Noktanın adı bu uzaklığa kadar yanındaki yazıda aranır, m.
const BESIDE: f64 = 25.0;
/// Nokta adı olabilecek yazı: ilk sözcüğü (kot değilse), yeri ve noktanın bulunabileceği uzaklık (yazının iki boyu).
fn caption(e: &EntRef) -> Option<(String, P2, f64)> {
    if !matches!(e.kind(), Kind::Text | Kind::MText) {
        return None;
    }
    let s = plain_text(e)?;
    let word = s.split_whitespace().next()?;
    let level = word.contains(['.', ',']) && word.replace(',', ".").parse::<f64>().is_ok();
    (!level).then(|| (word.to_owned(), [e.f()[0], e.f()[1]], 2.0 * e.f()[3].abs()))
}

fn cost(b: &Bound) -> u8 {
    match b {
        Bound::Named(..) | Bound::Among(_) | Bound::Color(..) => 0,
        Bound::Types(..) => 1,
        Bound::Number(Field::Length | Field::Area, _) | Bound::Closed(_) => 4,
        Bound::Number(..) => 2,
        Bound::Text(..) | Bound::Data(..) => 3,
        Bound::Check(_) => 5,
        Bound::Not(b) => cost(b),
        Bound::And(v) | Bound::Or(v) => v.iter().map(cost).max().unwrap_or(0),
    }
}

/// Komşu olmayan parçaları kesişiyor ya da değiyor mu?
pub(crate) fn crosses_itself(t: &Track) -> bool {
    let n = t.els.len();
    let index: Index = t
        .els
        .iter()
        .map(|e| {
            let mut b = prims::EMPTY;
            e.grow(&mut b);
            b
        })
        .collect();
    let on = |t: f64| (-1e-9..=1.0 + 1e-9).contains(&t);
    (0..n).any(|i| {
        index.query(index.get(i as u32)).into_iter().map(|j| j as usize).filter(|j| *j > i).any(|j| {
            let (a, b) = (&t.els[i], &t.els[j]);
            // komşular ortak köşede buluşur; bir yayla komşusu başka yerde de kesişebilir
            let shared: Vec<P2> = [
                (j == i + 1).then(|| a.at(1.0)),
                (t.closed && i == 0 && j == n - 1 || dist(a.at(0.0), b.at(1.0)) < 1e-9 && i == 0 && j == n - 1).then(|| a.at(0.0)),
            ]
            .into_iter()
            .flatten()
            .collect();
            a.meets(b).into_iter().any(|(s, u)| on(s) && on(u) && shared.iter().all(|p| dist(*p, a.at(s)) > 1e-6))
        })
    })
}

/// Nokta numarasının sondaki sayısı: `P47` → 47.
fn serial(name: &str) -> Option<f64> {
    let name = name.trim();
    name[name.trim_end_matches(|c: char| c.is_ascii_digit()).len()..].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_and_wildcards() {
        assert_eq!(fold("ÇİZGİ IĞDIR şöyle"), "cizgi igdir soyle");
        let like = |p: &str, s: &str| Match::Like(fold(p).split('*').map(str::to_owned).collect()).on(s);
        assert!(
            like("YOL*", "yol_kenar") && like("*KENAR", "YOL_KENAR") && like("y*l*r", "YOL_KENAR") && like("*", "x") && like("Yol", "YOL")
        );
        assert!(!like("YOL", "YOL_KENAR") && !like("*YOL", "YOL_KENAR") && !like("a*b*c", "acb"));
    }
}
