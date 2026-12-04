pub fn calculate(text: &str) -> Option<String> {
    let text = text.trim();
    let text = text.strip_prefix('=').unwrap_or(text);
    if is_date(text) {
        return None;
    }
    let text = text
        .replace("**", "^")
        .replace(['×', '·'], "*")
        .replace('÷', "/")
        .replace('−', "-");
    let mut parser = Parser {
        chars: text.chars().collect(),
        at: 0,
        operators: 0,
        depth: 0,
    };
    let value = parser.sum()?;
    let done = parser.peek().is_none();
    (done && parser.operators > 0 && value.is_finite()).then(|| format(value))
}

fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    parts.len() == 3 && parts[0].len() == 4 && parts.iter().all(|part| digits(part))
}

fn format(value: f64) -> String {
    let value: f64 = format!("{value:.11e}").parse().unwrap_or(value);
    if value == 0. {
        return "0".into();
    }
    match (1e-6..1e15).contains(&value.abs()) {
        true => format!("{value}"),
        false => format!("{value:e}"),
    }
}

const MAX_DEPTH: usize = 64;

struct Parser {
    chars: Vec<char>,
    at: usize,
    operators: usize,
    depth: usize,
}

impl Parser {
    fn peek(&mut self) -> Option<char> {
        while self.chars.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }
        self.chars.get(self.at).copied()
    }

    fn take(&mut self, operator: char) -> bool {
        let next = self.peek() == Some(operator);
        if next {
            self.at += 1;
        }
        next
    }

    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?;
        loop {
            if self.take('+') {
                value += self.product()?;
            } else if self.take('-') {
                value -= self.product()?;
            } else {
                return Some(value);
            }
            self.operators += 1;
        }
    }

    fn product(&mut self) -> Option<f64> {
        let mut value = self.unary()?;
        loop {
            if self.take('*') {
                value *= self.unary()?;
            } else if self.take('/') {
                value /= self.unary()?;
            } else {
                return Some(value);
            }
            self.operators += 1;
        }
    }

    fn unary(&mut self) -> Option<f64> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        if self.take('-') {
            self.depth += 1;
            let value = self.unary();
            self.depth -= 1;
            return Some(-value?);
        }
        if self.take('+') {
            self.depth += 1;
            let value = self.unary();
            self.depth -= 1;
            return value;
        }
        self.power()
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.atom()?;
        if !self.take('^') {
            return Some(base);
        }
        if self.depth >= MAX_DEPTH {
            return None;
        }
        self.operators += 1;
        self.depth += 1;
        let exponent = self.unary();
        self.depth -= 1;
        Some(base.powf(exponent?))
    }

    fn atom(&mut self) -> Option<f64> {
        if self.take('(') {
            if self.depth >= MAX_DEPTH {
                return None;
            }
            self.depth += 1;
            let value = self.sum();
            self.depth -= 1;
            let value = value?;
            return self.take(')').then_some(value);
        }
        self.peek()?;
        let start = self.at;
        let mut point = false;
        while let Some(&c) = self.chars.get(self.at) {
            match c {
                '0'..='9' => {}
                '.' if !point => point = true,
                _ => break,
            }
            self.at += 1;
        }
        let number: String = self.chars[start..self.at].iter().collect();
        number.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::calculate;

    #[test]
    fn sums_come_to_what_a_calculator_shows() {
        let cases = [
            ("12*7", "84"),
            ("12 × 7", "84"),
            ("= 1 + 2 * 3", "7"),
            ("(1+2)^3", "27"),
            ("2**10", "1024"),
            ("-2^2", "-4"),
            ("2^-1", "0.5"),
            ("0.1+0.2", "0.3"),
            ("1/3", "0.333333333333"),
            ("10 ÷ 4", "2.5"),
            ("2^60", "1.15292150461e18"),
        ];
        for (text, result) in cases {
            assert_eq!(calculate(text).unwrap_or_default(), result, "{text}");
        }
    }

    #[test]
    fn what_isnt_a_sum_has_no_result() {
        let texts = [
            "42",
            "-5",
            "(5)",
            "1.2.3",
            "1e3",
            "2026-10-26",
            "1/0",
            "2+",
            "12 7",
            "a+1",
        ];
        for text in texts {
            assert_eq!(calculate(text), None, "{text}");
        }
    }

    proptest::proptest! {
        #[test]
        fn calculate_never_panics_never_emits_non_finite_and_rejects_dates_and_deep_nesting(
            arbitrary in ".*",
            year in 1900u32..2200,
            month in 1u32..=12,
            day in 1u32..=31,
            depth in 65usize..200,
        ) {
            if let Some(out) = calculate(&arbitrary) {
                proptest::prop_assert!(!out.contains("NaN") && !out.contains("inf") && !out.contains("Infinity"));
            }
            proptest::prop_assert_eq!(calculate(&format!("{year:04}-{month:02}-{day:02}")), None);
            let deep = format!("{}1+1{}", "(".repeat(depth), ")".repeat(depth));
            proptest::prop_assert_eq!(calculate(&deep), None);
            let deep_pow = format!("{}1", "1^".repeat(depth));
            proptest::prop_assert_eq!(calculate(&deep_pow), None);
        }
    }
}
