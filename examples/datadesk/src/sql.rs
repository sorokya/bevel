//! The Data Desk's tiny SQL dialect: `SELECT * [WHERE field = value] [ORDER BY field
//! [ASC|DESC]]`. It is a filter/sort command line, not a database engine.

/// The filter and sort a statement asks for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    /// `WHERE field = value`, as the field's index and the value to match.
    pub filter: Option<(usize, String)>,
    /// `ORDER BY field`, as the field's index and whether it ascends.
    pub order: Option<(usize, bool)>,
}

/// Parses `text`, resolving field names with `field` (a field's index for its name, case
/// insensitive). Returns a sentence for the status bar when the statement is malformed.
pub fn parse(text: &str, field: impl Fn(&str) -> Option<usize>) -> Result<Query, String> {
    let words = tokenize(text);
    let mut query = Query::default();
    let mut i = 0;
    while i < words.len() {
        match words[i].to_ascii_uppercase().as_str() {
            "WHERE" => {
                let name = words.get(i + 1).ok_or("WHERE needs a field name")?;
                let index = field(name).ok_or_else(|| format!("Unknown field '{name}'"))?;
                if words.get(i + 2).map(String::as_str) != Some("=") {
                    return Err("WHERE needs 'field = value'".to_owned());
                }
                let value = words.get(i + 3).ok_or("WHERE needs a value")?;
                query.filter = Some((index, value.clone()));
                i += 4;
            }
            "ORDER" => {
                if !words
                    .get(i + 1)
                    .is_some_and(|word| word.eq_ignore_ascii_case("BY"))
                {
                    return Err("ORDER needs BY".to_owned());
                }
                let name = words.get(i + 2).ok_or("ORDER BY needs a field name")?;
                let index = field(name).ok_or_else(|| format!("Unknown field '{name}'"))?;
                let ascending = !words
                    .get(i + 3)
                    .is_some_and(|word| word.eq_ignore_ascii_case("DESC"));
                query.order = Some((index, ascending));
                i += 4;
            }
            _ => i += 1,
        }
    }
    Ok(query)
}

/// Splits a statement into words, keeping `'quoted values'` together (without the quotes).
fn tokenize(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for c in text.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => current.push(c),
            None if c == '\'' || c == '"' => {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
                quote = Some(c);
            }
            None if c.is_whitespace() || c == ';' || c == ',' => {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
            }
            None => current.push(c),
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(name: &str) -> Option<usize> {
        ["Id", "Name", "City", "Country"]
            .iter()
            .position(|candidate| candidate.eq_ignore_ascii_case(name))
    }

    #[test]
    fn a_plain_select_only_limits_the_table() {
        assert_eq!(
            parse("SELECT * FROM Customers", field).unwrap(),
            Query::default()
        );
    }

    #[test]
    fn where_and_order_are_parsed() {
        let query = parse("select * where City = 'Oslo' order by Name desc", field).unwrap();
        assert_eq!(query.filter, Some((2, "Oslo".to_owned())));
        assert_eq!(query.order, Some((1, false)));
    }

    #[test]
    fn values_may_be_bare_words() {
        let query = parse("WHERE Country = Norway ORDER BY Id", field).unwrap();
        assert_eq!(query.filter, Some((3, "Norway".to_owned())));
        assert_eq!(query.order, Some((0, true)));
    }

    #[test]
    fn mistakes_are_reported() {
        assert_eq!(
            parse("WHERE Nope = 1", field).unwrap_err(),
            "Unknown field 'Nope'"
        );
        assert!(parse("WHERE City", field).is_err());
        assert!(parse("WHERE City Oslo", field).is_err());
        assert!(parse("ORDER Name", field).is_err());
    }
}
