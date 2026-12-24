use super::{
    TextError,
    lexer::{Token, TokenKind, Tokens, tokenize},
};

const BINARY_OPERATORS: [&str; 19] = [
    "||",
    "&&",
    "??",
    "==",
    "===",
    "!=",
    "!==",
    "<",
    ">",
    "<=",
    ">=",
    "in",
    "instanceof",
    "+",
    "-",
    "*",
    "%",
    "/",
    "**",
];

const ASSIGNMENTS: [&str; 10] = ["=", "+=", "-=", "*=", "/=", "%=", "**=", "&&=", "||=", "??="];

/// What an expression is, as far as what may be around it depends on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operand {
    /// `-a`, `!a`, `typeof a` or `void a`, which cannot be before `**`.
    Unary,
    /// `a.b` or `a[b]`, which can be assigned to.
    Target,
    /// `a?.b` or `a?.[b]`.
    SafeRead,
    Other,
}

type Parsed<T> = Result<T, TextError>;

/// Checks the statements of an action, or the only expression of a binding.
pub(super) fn check_statements(code: &str, is_action: bool) -> Parsed<()> {
    let mut parser = Parser::new(code, is_action);
    while parser.next().is_some() {
        parser.pipe()?;
        if parser.take(";") {
            if !is_action {
                return parser.fail("Binding expression cannot contain chained expression");
            }
            while parser.take(";") {}
        } else if parser.next().is_some() {
            return parser.fail(format!("Unexpected token '{}'", parser.next_value()));
        }
    }
    Ok(())
}

/// Checks `let item of items; trackBy: f` and the like.
pub(super) fn check_template_bindings(code: &str) -> Parsed<()> {
    let mut parser = Parser::new(code, false);
    parser.directive_binding()?;
    while parser.next().is_some() {
        if parser.take_keyword("let") {
            parser.binding_key()?;
            if parser.take("=") {
                parser.binding_key()?;
            }
        } else {
            parser.binding_key()?;
            if parser.take_keyword("as") {
                parser.binding_key()?;
            } else {
                parser.directive_binding()?;
            }
        }
        parser.end_of_binding();
    }
    Ok(())
}

struct Parser<'c> {
    code: &'c str,
    tokens: Vec<Token>,
    lexer_error: Option<String>,
    at: usize,
    /// Whether it can assign.
    is_action: bool,
}

impl<'c> Parser<'c> {
    fn new(code: &'c str, is_action: bool) -> Self {
        let Tokens { tokens, error } = tokenize(code);
        Self { code, tokens, lexer_error: error, at: 0, is_action }
    }

    fn next(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn next_kind(&self) -> Option<TokenKind> {
        self.next().map(|token| token.kind)
    }

    fn text(&self, token: Option<&Token>) -> &'c str {
        token.and_then(|token| self.code.get(token.range.clone())).unwrap_or_default()
    }

    /// The next token when it is a character or an operator, or nothing.
    fn next_symbol(&self) -> &'c str {
        let symbol =
            self.next().filter(|it| matches!(it.kind, TokenKind::Character | TokenKind::Operator));
        self.text(symbol)
    }

    /// The next token as the messages write it: a string without its quotes.
    fn next_value(&self) -> &'c str {
        let text = self.text(self.next());
        match self.next_kind() {
            Some(TokenKind::String) => text.get(1..text.len() - 1).unwrap_or_default(),
            Some(TokenKind::TemplatePart) => text.strip_prefix('`').unwrap_or(text),
            Some(TokenKind::TemplateEnd) => {
                let text = text.strip_suffix('`').unwrap_or(text);
                text.strip_prefix('`').unwrap_or(text)
            }
            _ => text,
        }
    }

    fn take(&mut self, symbol: &str) -> bool {
        let is_next = self.next_symbol() == symbol;
        self.at += usize::from(is_next);
        is_next
    }

    fn take_keyword(&mut self, keyword: &str) -> bool {
        let is_next = self.is_keyword(keyword);
        self.at += usize::from(is_next);
        is_next
    }

    fn is_keyword(&self, keyword: &str) -> bool {
        self.next_kind() == Some(TokenKind::Keyword) && self.text(self.next()) == keyword
    }

    fn expect(&mut self, symbol: &str) -> Parsed<()> {
        if self.take(symbol) { Ok(()) } else { self.fail(format!("Missing expected {symbol}")) }
    }

    /// Fails at the next token, whose own error comes first.
    fn fail<T>(&self, message: impl Into<String>) -> Parsed<T> {
        let next = self.next();
        let is_unread = next.is_some_and(|token| token.kind == TokenKind::Error);
        let lexer_error = self.lexer_error.clone().filter(|_| is_unread);
        Err(TextError {
            message: lexer_error.unwrap_or_else(|| message.into()),
            range: next.map(|token| token.range.clone()),
        })
    }

    fn pipe(&mut self) -> Parsed<Operand> {
        let operand = self.conditional()?;
        if self.next_symbol() != "|" {
            return Ok(operand);
        }
        if self.is_action {
            return self.fail("Cannot have a pipe in an action expression");
        }
        while self.take("|") {
            self.name()?;
            while self.take(":") {
                self.conditional()?;
            }
        }
        Ok(Operand::Other)
    }

    fn conditional(&mut self) -> Parsed<Operand> {
        let start = self.next().map_or(0, |token| token.range.start);
        let operand = self.operation()?;
        if !self.take("?") {
            return Ok(operand);
        }
        self.pipe()?;
        if !self.take(":") {
            let end = self.next().map_or(self.code.len(), |token| token.range.start);
            let expression = self.code.get(start..end).unwrap_or_default().trim_end();
            return self
                .fail(format!("Conditional expression {expression} requires all 3 expressions"));
        }
        self.pipe()?;
        Ok(Operand::Other)
    }

    /// Operands separated by operators, whose precedence does not change what is accepted.
    fn operation(&mut self) -> Parsed<Operand> {
        let mut operand = self.prefix()?;
        let mut is_alone = true;
        while matches!(self.next_kind(), Some(TokenKind::Operator | TokenKind::Keyword))
            && BINARY_OPERATORS.contains(&self.text(self.next()))
        {
            if operand == Operand::Unary && self.next_symbol() == "**" {
                return self.fail(
                    "Unary operator used immediately before exponentiation expression. Parenthesis must be used to disambiguate operator precedence",
                );
            }
            self.at += 1;
            operand = self.prefix()?;
            is_alone = false;
        }
        Ok(if is_alone { operand } else { Operand::Other })
    }

    fn prefix(&mut self) -> Parsed<Operand> {
        match self.next_symbol() {
            "+" | "-" | "!" => {}
            "++" | "--" => {
                self.at += 1;
                let operand = self.prefix()?;
                self.check_update(operand)?;
                return Ok(Operand::Other);
            }
            _ if self.is_keyword("typeof") || self.is_keyword("void") => {}
            _ => return self.call_chain(),
        }
        self.at += 1;
        self.prefix()?;
        Ok(Operand::Unary)
    }

    /// Checks that `++` or `--` can apply to `operand`.
    fn check_update(&self, operand: Operand) -> Parsed<()> {
        if !self.is_action {
            return self.fail("Bindings cannot contain assignments");
        }
        match operand {
            Operand::Target => Ok(()),
            Operand::SafeRead => self.fail("The '?.' operator cannot be used in the assignment"),
            _ => self.fail("The expression cannot be used in the assignment"),
        }
    }

    fn call_chain(&mut self) -> Parsed<Operand> {
        let mut operand = self.primary()?;
        // Each turn takes a token
        loop {
            if self.take(".") {
                self.name()?;
                operand = self.property()?;
            } else if self.take("?.") {
                operand = self.safe_access()?;
            } else if self.take("[") {
                self.key()?;
                operand = self.assignment()?;
            } else if self.take("(") {
                self.arguments()?;
                operand = Operand::Other;
            } else if self.is_template_literal() {
                self.template_literal()?;
                operand = Operand::Other;
            } else if !self.take("!") {
                break;
            }
        }
        if self.take("++") || self.take("--") {
            self.check_update(operand)?;
            return Ok(Operand::Other);
        }
        Ok(operand)
    }

    fn key(&mut self) -> Parsed<()> {
        self.pipe()?;
        self.expect("]")
    }

    fn is_assignment(&self) -> bool {
        ASSIGNMENTS.contains(&self.next_symbol())
    }

    /// After `?.`.
    fn safe_access(&mut self) -> Parsed<Operand> {
        if self.take("(") {
            self.arguments()?;
            return Ok(Operand::Other);
        }
        if self.take("[") {
            self.key()?;
        } else {
            self.name()?;
        }
        if self.is_assignment() {
            return self.fail("The '?.' operator cannot be used in the assignment");
        }
        Ok(Operand::SafeRead)
    }

    /// After the name of a property.
    fn property(&mut self) -> Parsed<Operand> {
        if self.is_assignment() && !self.is_action {
            return self.fail("Bindings cannot contain assignments");
        }
        self.assignment()
    }

    /// The value assigned to a property or a key, if any. The compiler lets a binding assign to
    /// `a[b]`.
    fn assignment(&mut self) -> Parsed<Operand> {
        if !self.is_assignment() {
            return Ok(Operand::Target);
        }
        self.at += 1;
        self.conditional()?;
        Ok(Operand::Other)
    }

    fn primary(&mut self) -> Parsed<Operand> {
        if self.is_arrow_function() {
            self.arrow_function()?;
            return Ok(Operand::Other);
        }
        if self.is_template_literal() {
            self.template_literal()?;
            return Ok(Operand::Other);
        }
        if self.take("(") {
            let operand = self.pipe()?;
            if !self.take(")") {
                return self.fail("Missing closing parentheses");
            }
            return Ok(if operand == Operand::Unary { Operand::Other } else { operand });
        }
        if self.take("[") {
            self.array()?;
            return Ok(Operand::Other);
        }
        if self.take("{") {
            self.object()?;
            return Ok(Operand::Other);
        }
        let text = self.text(self.next());
        match self.next_kind() {
            Some(TokenKind::Identifier) => {
                self.at += 1;
                return self.property();
            }
            Some(TokenKind::Number | TokenKind::String) => {}
            Some(TokenKind::Keyword)
                if matches!(text, "null" | "undefined" | "true" | "false" | "this") => {}
            Some(TokenKind::Regex) => {
                self.at += 1;
                self.regex_flags()?;
                return Ok(Operand::Other);
            }
            Some(TokenKind::PrivateIdentifier) => return self.fail(private_identifier(text)),
            Some(_) => return self.fail(format!("Unexpected token {}", self.next_value())),
            None => return self.fail("Unexpected end of expression"),
        }
        self.at += 1;
        Ok(Operand::Other)
    }

    fn array(&mut self) -> Parsed<()> {
        while self.next_symbol() != "]" {
            self.take("...");
            self.pipe()?;
            if !self.take(",") {
                break;
            }
        }
        self.expect("]")
    }

    fn object(&mut self) -> Parsed<()> {
        while self.next_symbol() != "}" {
            if self.take("...") {
                self.pipe()?;
            } else {
                let is_quoted = self.is_string();
                self.name_or_string()?;
                if is_quoted {
                    self.expect(":")?;
                    self.pipe()?;
                } else if self.take(":") {
                    self.pipe()?;
                }
            }
            if !self.take(",") {
                break;
            }
        }
        self.expect("}")
    }

    fn arguments(&mut self) -> Parsed<()> {
        if self.take(")") {
            return Ok(());
        }
        loop {
            self.take("...");
            self.pipe()?;
            if !self.take(",") {
                return self.expect(")");
            }
        }
    }

    fn is_template_literal(&self) -> bool {
        matches!(self.next_kind(), Some(TokenKind::TemplatePart | TokenKind::TemplateEnd))
    }

    fn template_literal(&mut self) -> Parsed<()> {
        while self.next_kind() == Some(TokenKind::TemplatePart) {
            self.at += 1;
            self.expect("${")?;
            self.pipe()?;
            self.expect("}")?;
        }
        if self.next_kind() == Some(TokenKind::TemplateEnd) {
            self.at += 1;
            return Ok(());
        }
        self.fail("Unterminated template literal")
    }

    fn regex_flags(&mut self) -> Parsed<()> {
        if self.next_kind() != Some(TokenKind::RegexFlags) {
            return Ok(());
        }
        let flags = self.text(self.next());
        for (at, flag) in flags.char_indices() {
            if !"dgimsuvy".contains(flag) {
                return self.fail(format!(
                    "Unsupported regular expression flag \"{flag}\". The supported flags are: \"d\", \"g\", \"i\", \"m\", \"s\", \"u\", \"v\", \"y\""
                ));
            }
            if flags.get(..at).is_some_and(|before| before.contains(flag)) {
                return self.fail(format!("Duplicate regular expression flag \"{flag}\""));
            }
        }
        self.at += 1;
        Ok(())
    }

    fn is_arrow_function(&self) -> bool {
        let rest = self.tokens.get(self.at..).unwrap_or_default();
        let is_arrow = |token: Option<&Token>| self.text(token) == "=>";
        let is_identifier = |token: &Token| token.kind == TokenKind::Identifier;
        match rest {
            [first, after @ ..] if is_identifier(first) => is_arrow(after.first()),
            [first, after @ ..] if self.text(Some(first)) == "(" => {
                let end = after
                    .iter()
                    .position(|token| !is_identifier(token) && self.text(Some(token)) != ",");
                end.is_some_and(|end| {
                    self.text(after.get(end)) == ")" && is_arrow(after.get(end + 1))
                })
            }
            _ => false,
        }
    }

    fn arrow_function(&mut self) -> Parsed<()> {
        if !self.take("(") {
            self.at += 1;
        } else if !self.take(")") {
            loop {
                if self.next_kind() != Some(TokenKind::Identifier) {
                    return self.fail(format!("Unexpected token {}", self.next_value()));
                }
                self.at += 1;
                if self.take(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        self.expect("=>")?;
        if self.next_symbol() == "{" {
            return self.fail(
                "Multi-line arrow functions are not supported. If you meant to return an object literal, wrap it with parentheses.",
            );
        }
        let around = std::mem::replace(&mut self.is_action, true);
        self.conditional()?;
        self.is_action = around;
        Ok(())
    }

    fn is_string(&self) -> bool {
        self.next_kind() == Some(TokenKind::String) || self.is_template_literal()
    }

    fn name(&mut self) -> Parsed<()> {
        if self.is_string() {
            let value = self.next_value();
            return self.fail(format!("Unexpected token {value}, expected identifier or keyword"));
        }
        self.word("identifier or keyword", "identifier or keyword")
    }

    fn name_or_string(&mut self) -> Parsed<()> {
        if self.is_string() {
            self.at += 1;
            return Ok(());
        }
        self.word("identifier, keyword, or string", "identifier, keyword or string")
    }

    /// An identifier or a keyword. The compiler does not write what it expects the same way when
    /// it finds a private identifier.
    fn word(&mut self, expected: &str, expected_not_private: &str) -> Parsed<()> {
        match self.next_kind() {
            Some(TokenKind::Identifier | TokenKind::Keyword) => {
                self.at += 1;
                Ok(())
            }
            Some(TokenKind::PrivateIdentifier) => {
                let private = private_identifier(self.text(self.next()));
                self.fail(format!("{private}, expected {expected_not_private}"))
            }
            Some(_) => {
                self.fail(format!("Unexpected token {}, expected {expected}", self.next_value()))
            }
            None => self.fail(format!("Unexpected end of input, expected {expected}")),
        }
    }

    /// The expression given to a directive or one of its inputs, with its alias.
    fn directive_binding(&mut self) -> Parsed<()> {
        self.take(":");
        let has_expression =
            self.next().is_some() && !self.is_keyword("as") && !self.is_keyword("let");
        if has_expression {
            self.pipe()?;
        }
        if self.take_keyword("as") {
            self.binding_key()?;
        }
        self.end_of_binding();
        Ok(())
    }

    fn binding_key(&mut self) -> Parsed<()> {
        loop {
            self.name_or_string()?;
            if !self.take("-") {
                return Ok(());
            }
        }
    }

    fn end_of_binding(&mut self) {
        if !self.take(";") {
            self.take(",");
        }
    }
}

fn private_identifier(name: &str) -> String {
    format!("Private identifiers are not supported. Unexpected private identifier: {name}")
}
