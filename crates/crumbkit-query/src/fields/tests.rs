use crate::Fields;
use crate::example::Field;

#[test]
fn a_field_is_named_in_any_case() {
    assert_eq!(Field::named("type"), Some(Field::Type));
    assert_eq!(Field::named("FROM"), Some(Field::From));
    assert_eq!(Field::named("path"), None);
    assert_eq!(Field::named(""), None);
}

#[test]
fn a_field_without_a_hint_has_none_by_default() {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    struct Only;
    impl Fields for Only {
        const ALL: &'static [Self] = &[Self];
        fn name(self) -> &'static str {
            "only"
        }
    }
    assert_eq!(Only.needs(), None);
    assert_eq!(Only::named("Only"), Some(Only));
}
