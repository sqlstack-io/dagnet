use crate::selector::main::selection_tokens_with_kinds::selection_tokens_with_kinds;
use crate::selector::models::ParsedSelector;
use crate::selector::tests::helpers::kind;
use crate::selector::tests::test_types::ProductKindsTestCase;

#[test]
fn given_product_kinds_when_parsing_then_only_those_kinds_are_accepted_before_a_colon() {
    let test_cases = [
        ProductKindsTestCase {
            description: "a product's own kinds parse, with + on either side and comma parts",
            kinds: &["pipeline", "model"],
            input: "+pipeline:orders,model:daily_revenue+ daily_revenue",
            expected_parts: vec![
                Ok(kind("pipeline", "orders", (true, false))),
                Ok(kind("model", "daily_revenue", (false, true))),
                Ok(kind("name", "daily_revenue", (false, false))),
            ],
        },
        ProductKindsTestCase {
            description: "a default kind the product does not name is refused with S005",
            kinds: &["pipeline", "model"],
            input: "tag:finance job:nightly",
            expected_parts: vec![Err("S005"), Err("S005")],
        },
    ];
    for test_case in test_cases {
        let tokens = selection_tokens_with_kinds(test_case.input, test_case.kinds);
        let parts: Vec<Result<ParsedSelector, &str>> = tokens
            .iter()
            .flat_map(|token| &token.parts)
            .map(|part| part.parsed.clone().map_err(|error| error.code))
            .collect();
        assert_eq!(parts, test_case.expected_parts, "{}", test_case.description);
    }
}
