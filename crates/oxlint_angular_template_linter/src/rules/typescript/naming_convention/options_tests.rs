use super::{SELECTORS, Subjects};

#[test]
fn meta_selectors_cover_the_others() {
    let single = SELECTORS.iter().filter(|(_, subjects, _)| subjects.0.is_power_of_two());
    let all = single.fold(0, |all, (_, subjects, _)| all | subjects.0);
    let metas = [Subjects::VARIABLE_LIKE, Subjects::MEMBER_LIKE, Subjects::TYPE_LIKE];
    let metas = metas.iter().fold(Subjects::IMPORT.0, |all, subjects| all ^ subjects.0);
    assert_eq!(all, metas);
    assert_eq!(all, (1 << 19) - 1);
}
