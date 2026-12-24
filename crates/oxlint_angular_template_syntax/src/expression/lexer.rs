use std::ops::Range;

const KEYWORDS: [&str; 14] = [
    "var",
    "let",
    "as",
    "null",
    "undefined",
    "true",
    "false",
    "if",
    "else",
    "this",
    "typeof",
    "void",
    "in",
    "instanceof",
];

/// The longest first.
const OPERATORS: [&str; 39] = [
    "...", "**=", "??=", "&&=", "||=", "===", "!==", "**", "??", "?.", "&&", "||", "==", "!=",
    "=>", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "++", "--", "+", "-", "*", "/",
    "%", "^", "?", "<", ">", "!", "=", "&", "|",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TokenKind {
    /// A bracket, a separator or a `.`.
    Character,
    Operator,
    Identifier,
    PrivateIdentifier,
    Keyword,
    Number,
    String,
    /// The text of a template literal before a `${}`.
    TemplatePart,
    /// The text of a template literal up to its end.
    TemplateEnd,
    Regex,
    RegexFlags,
    /// What could not be read.
    Error,
}

#[derive(Clone, Debug)]
pub(super) struct Token {
    pub(super) kind: TokenKind,
    pub(super) range: Range<usize>,
}

#[derive(Debug)]
pub(super) struct Tokens {
    pub(super) tokens: Vec<Token>,
    /// Why the last token is a [`TokenKind::Error`].
    pub(super) error: Option<String>,
}

/// The tokens of `code`, up to the first that cannot be read.
pub(super) fn tokenize(code: &str) -> Tokens {
    let mut lexer = Lexer { code, start: 0, at: 0, tokens: Vec::new(), braces: Vec::new() };
    let mut error = None;
    while error.is_none() && lexer.skip_blanks() {
        match lexer.token() {
            Ok(kind) => lexer.push(kind),
            Err(message) => {
                lexer.push(TokenKind::Error);
                error = Some(message);
            }
        }
    }
    Tokens { tokens: lexer.tokens, error }
}

struct Lexer<'c> {
    code: &'c str,
    /// Where the token being read starts.
    start: usize,
    at: usize,
    tokens: Vec<Token>,
    /// For each open `{`, whether it is the one of a `${}`.
    braces: Vec<bool>,
}

impl<'c> Lexer<'c> {
    fn push(&mut self, kind: TokenKind) {
        self.tokens.push(Token { kind, range: self.start..self.at });
        self.start = self.at;
    }

    fn rest(&self) -> &'c str {
        self.code.get(self.at..).unwrap_or_default()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn advance(&mut self) {
        self.at += self.peek().map_or(0, char::len_utf8);
    }

    fn take_while(&mut self, accepts: fn(char) -> bool) {
        while self.peek().is_some_and(accepts) {
            self.advance();
        }
    }

    /// Whether something is left after them.
    fn skip_blanks(&mut self) -> bool {
        self.take_while(|character| character <= ' ' || character == '\u{a0}');
        self.start = self.at;
        self.at < self.code.len()
    }

    /// Reads a token, and pushes those that come with it before the last.
    fn token(&mut self) -> Result<TokenKind, String> {
        let character = self.peek().unwrap_or_default();
        if is_name_start(character) {
            self.take_while(is_name);
            let name = self.code.get(self.start..self.at).unwrap_or_default();
            let is_keyword = KEYWORDS.contains(&name);
            return Ok(if is_keyword { TokenKind::Keyword } else { TokenKind::Identifier });
        }
        let has_decimals = self.byte_at(self.at + 1).is_some_and(|byte| byte.is_ascii_digit());
        if character.is_ascii_digit() || (character == '.' && has_decimals) {
            return self.number();
        }
        match character {
            '"' | '\'' => return self.string(character),
            '`' => {
                self.advance();
                return self.template_part();
            }
            '#' => return self.private_identifier(),
            '/' if self.is_regex_start() => return self.regex(),
            '{' => self.braces.push(false),
            '}' if self.braces.pop() == Some(true) => {
                self.advance();
                self.push(TokenKind::Character);
                return self.template_part();
            }
            _ => {}
        }
        if let Some(operator) = OPERATORS.iter().find(|it| self.rest().starts_with(**it)) {
            self.at += operator.len();
            return Ok(TokenKind::Operator);
        }
        let is_known = matches!(character, '(' | ')' | '[' | ']' | '{' | '}' | ',' | ':' | ';')
            || (character == '.' && !self.rest().starts_with(".."));
        self.advance();
        if is_known {
            Ok(TokenKind::Character)
        } else {
            Err(format!("Unexpected character [{character}]"))
        }
    }

    fn byte_at(&self, at: usize) -> Option<u8> {
        self.code.as_bytes().get(at).copied()
    }

    fn private_identifier(&mut self) -> Result<TokenKind, String> {
        self.advance();
        if !self.peek().is_some_and(is_name_start) {
            return Err("Invalid character [#]".to_owned());
        }
        self.take_while(is_name);
        Ok(TokenKind::PrivateIdentifier)
    }

    fn number(&mut self) -> Result<TokenKind, String> {
        self.advance();
        while let Some(character) = self.peek() {
            match character {
                '0'..='9' | '.' => {}
                '_' => {
                    let around = [self.byte_at(self.at - 1), self.byte_at(self.at + 1)];
                    if !around.iter().all(|byte| byte.is_some_and(|it| it.is_ascii_digit())) {
                        return Err("Invalid numeric separator".to_owned());
                    }
                }
                'e' | 'E' => {
                    self.advance();
                    if matches!(self.peek(), Some('+' | '-')) {
                        self.advance();
                    }
                    if !self.peek().is_some_and(|it| it.is_ascii_digit()) {
                        return Err("Invalid exponent".to_owned());
                    }
                }
                _ => break,
            }
            self.advance();
        }
        Ok(TokenKind::Number)
    }

    fn string(&mut self, quote: char) -> Result<TokenKind, String> {
        self.advance();
        while let Some(character) = self.peek() {
            if character == quote {
                self.advance();
                return Ok(TokenKind::String);
            }
            self.string_character(character)?;
        }
        Err("Unterminated quote".to_owned())
    }

    fn template_part(&mut self) -> Result<TokenKind, String> {
        while let Some(character) = self.peek() {
            if character == '`' {
                self.advance();
                return Ok(TokenKind::TemplateEnd);
            }
            if self.rest().starts_with("${") {
                self.push(TokenKind::TemplatePart);
                self.braces.push(true);
                self.at += 2;
                return Ok(TokenKind::Operator);
            }
            self.string_character(character)?;
        }
        Err("Unterminated template literal".to_owned())
    }

    /// Reads `character`, with the escape sequence it starts.
    fn string_character(&mut self, character: char) -> Result<(), String> {
        self.advance();
        if character != '\\' {
            return Ok(());
        }
        if self.peek() == Some('u') {
            let digits = self.rest().chars().skip(1).take(4).collect::<String>();
            if digits.is_empty() || !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
                return Err(format!("Invalid unicode escape [\\u{digits}]"));
            }
            self.at += digits.len();
        }
        self.advance();
        Ok(())
    }

    /// Whether a `/` here starts a regular expression and is no division.
    fn is_regex_start(&self) -> bool {
        let text = |token: &Token| self.code.get(token.range.clone()).unwrap_or_default();
        let mut before = self.tokens.iter().rev();
        let Some(last) = before.next() else { return true };
        if last.kind == TokenKind::Operator && text(last) == "!" {
            return before.next().is_none_or(|token| {
                token.kind != TokenKind::Identifier && !matches!(text(token), ")" | "]")
            });
        }
        let is_character = last.kind == TokenKind::Character;
        last.kind == TokenKind::Operator
            || (is_character && matches!(text(last), "(" | "[" | "," | ":"))
    }

    fn regex(&mut self) -> Result<TokenKind, String> {
        self.advance();
        let mut is_escaped = false;
        let mut is_in_class = false;
        loop {
            let Some(character) = self.peek() else {
                return Err("Unterminated regular expression".to_owned());
            };
            self.advance();
            match character {
                _ if is_escaped => is_escaped = false,
                '\\' => is_escaped = true,
                '[' => is_in_class = true,
                ']' => is_in_class = false,
                '/' if !is_in_class => break,
                _ => {}
            }
        }
        if !self.peek().is_some_and(|character| character.is_ascii_alphabetic()) {
            return Ok(TokenKind::Regex);
        }
        self.push(TokenKind::Regex);
        self.take_while(|character| character.is_ascii_alphabetic());
        Ok(TokenKind::RegexFlags)
    }
}

fn is_name_start(character: char) -> bool {
    character.is_ascii_alphabetic() || matches!(character, '_' | '$')
}

fn is_name(character: char) -> bool {
    is_name_start(character) || character.is_ascii_digit()
}
