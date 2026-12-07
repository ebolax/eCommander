use super::*;

#[tokio::test]
async fn picked_colours_update_the_draft_while_cancel_preserves_it_and_reset_restores_the_origin() {
    let key = theme::themes::KEYS[0];
    let origin = Theme {
        id: "own:picker-test".into(),
        name: "Picker test".into(),
        dark: true,
        accent: ThemeAccent::Colour("#112233".into()),
        tokens: BTreeMap::from([(key.into(), "#334455".into())]),
        builtin: false,
    };
    let mut editor = Editor::open(origin.clone());
    let slot = Slot::Token(key);
    let (effects, close) = editor.update(EditorMsg::Picked(slot, Some("#aabbcc".into())));
    assert!(!effects.is_empty());
    assert!(!close);
    assert_eq!(editor.theme.tokens.get(key).unwrap(), "#aabbcc");
    assert_eq!(editor.typed.get(&slot).unwrap(), "#aabbcc");
    assert!(editor.changed(key));
    let saved = editor.saved();
    let (effects, close) = editor.update(EditorMsg::Picked(slot, None));
    assert!(effects.is_empty());
    assert!(!close);
    assert_eq!(editor.saved(), saved);
    editor.update(EditorMsg::Reset(key));
    assert_eq!(editor.theme.tokens, origin.tokens);
    editor.update(EditorMsg::Picked(Slot::Accent, Some("#445566".into())));
    assert_eq!(editor.theme.accent, ThemeAccent::Colour("#445566".into()));
    let (_, close) = editor.update(EditorMsg::Cancel);
    assert!(close);
    assert_eq!(editor.origin, origin);
}
