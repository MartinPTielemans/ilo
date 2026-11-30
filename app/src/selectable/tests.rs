use gpui::{HighlightStyle, Hsla, hsla};

use super::with_selection;

fn bold() -> HighlightStyle {
    HighlightStyle {
        font_weight: Some(gpui::FontWeight::BOLD),
        ..Default::default()
    }
}

#[test]
fn a_selection_is_drawn_over_the_styles_it_crosses() {
    let color: Hsla = hsla(0.6, 0.5, 0.5, 0.28);
    let code = HighlightStyle {
        background_color: Some(hsla(0., 0., 0.5, 0.1)),
        ..Default::default()
    };
    let drawn = with_selection(vec![(2..5, bold()), (8..12, code)], 4..10, color);
    let ranges: Vec<_> = drawn.iter().map(|(range, _)| range.clone()).collect();
    assert_eq!(ranges, [2..4, 4..5, 5..8, 8..10, 10..12]);
    let backgrounds: Vec<_> = drawn
        .iter()
        .map(|(_, style)| style.background_color)
        .collect();
    assert_eq!(
        backgrounds,
        [
            None,
            Some(color),
            Some(color),
            Some(color),
            code.background_color
        ]
    );
    assert_eq!(
        drawn[1].1.font_weight,
        bold().font_weight,
        "bold under the selection"
    );
    assert_eq!(
        with_selection(Vec::new(), 1..3, color)
            .into_iter()
            .map(|(range, _)| range)
            .collect::<Vec<_>>(),
        [1..3]
    );
}
