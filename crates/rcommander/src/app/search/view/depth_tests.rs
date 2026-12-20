use super::options;
use crate::app::search::Form;

#[test]
fn depth_choices_match_the_search_query() {
    let mut form = Form::starting_in("/tmp".to_owned());
    assert_eq!(form.query().unwrap().max_depth, None);
    let choices = options();
    assert_eq!(choices[0].to_string(), "Unlimited depth");
    assert_eq!(choices[1].to_string(), "Current dir");
    assert_eq!(choices[2].to_string(), "1 level");
    assert_eq!(choices[3].to_string(), "2 levels");
    assert_eq!(choices[51].to_string(), "50 levels");
    for (choice, expected) in choices
        .into_iter()
        .zip(std::iter::once(None).chain((0..=50).map(Some)))
    {
        form.depth = choice.0;
        assert_eq!(form.query().unwrap().max_depth, expected);
    }
}
