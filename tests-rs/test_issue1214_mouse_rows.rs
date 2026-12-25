// The mouse side of #1214: a client shorter than the pane draws the rows from
// `view_first_row` on, so a screen row is that many rows further down in the
// pane. The cursor knew that, and the mouse and the client's own selection did
// not: a click on row 10 reached the program as row 10 while the screen showed
// row 40 there, and a drag copied text that was not on the screen.
use super::*;

const FORMAT: &str = "#P";

/// A leaf whose rows read `<name>row<n>`.
fn leaf(id: usize, name: &str, rows: usize, active: bool, cursor_row: u16) -> serde_json::Value {
    let rows_v2: Vec<_> = (0..rows)
        .map(|i| {
            serde_json::json!({ "runs": [
                { "text": format!("{name}row{i}"), "fg": "default", "bg": "default", "flags": 0, "width": 10 }
            ]})
        })
        .collect();
    serde_json::json!({
        "type": "leaf", "id": id, "rows": rows, "cols": 80, "cursor_row": cursor_row, "cursor_col": 0,
        "active": active, "copy_mode": false, "scroll_offset": 0, "rows_v2": rows_v2,
    })
}

fn layout(value: serde_json::Value) -> LayoutJson {
    serde_json::from_value(value).unwrap()
}

/// A full screen program in a 59 row pane, its cursor on the last row.
fn tall() -> LayoutJson {
    layout(leaf(1, "", 59, true, 58))
}

fn first_rows(layout: &LayoutJson, area: Rect, status: &str) -> Vec<(usize, u16)> {
    let mut out = Vec::new();
    collect_first_rows(layout, area, status, FORMAT, &mut out);
    out
}

#[test]
fn a_click_reaches_the_pane_row_drawn_under_it() {
    let screen = Rect::new(0, 0, 80, 29);
    let firsts = first_rows(&tall(), screen, "off");
    assert_eq!(firsts, [(1, 30)]);
    for (row, pane) in [(0, 30), (2, 32), (10, 40), (28, 58)] {
        assert_eq!(pane_row(&firsts, 1, screen, row), pane, "screen row {row}");
    }
}

#[test]
fn a_pane_that_fits_keeps_the_screen_row() {
    let screen = Rect::new(0, 1, 80, 59);
    let firsts = first_rows(&tall(), screen, "off");
    assert_eq!(firsts, [(1, 0)]);
    assert_eq!(pane_row(&firsts, 1, screen, 11), 10);
    // Above the pane, as a drag that leaves it reports.
    assert_eq!(pane_row(&firsts, 1, screen, 0), -1);
    // A pane the last frame did not have.
    assert_eq!(pane_row(&firsts, 9, screen, 11), 10);
}

#[test]
fn each_pane_has_its_own_first_row() {
    let two = layout(serde_json::json!({
        "type": "split", "kind": "Vertical", "sizes": [50, 50],
        "children": [leaf(1, "a", 29, false, 0), leaf(2, "b", 29, true, 3)],
    }));
    // The active one's view stays with its cursor; the other shows its end.
    assert_eq!(first_rows(&two, Rect::new(0, 0, 80, 29), "off"), [(1, 15), (2, 0)]);
}

#[test]
fn the_border_label_takes_a_row_of_the_view() {
    assert_eq!(first_rows(&tall(), Rect::new(0, 0, 80, 29), "top"), [(1, 31)]);
}

#[test]
fn the_mouse_and_the_drawing_agree() {
    // What the renderer puts on each screen row is the pane row the mouse names.
    let screen = Rect::new(0, 0, 80, 29);
    for (cursor, status) in [(58, "off"), (3, "off"), (40, "off"), (58, "top"), (58, "bottom")] {
        let pane = layout(leaf(1, "", 59, true, cursor));
        let inner = pane_content_inner(screen, status, FORMAT);
        let firsts = first_rows(&pane, screen, status);
        let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 29)).unwrap();
        terminal
            .draw(|f| {
                render_layout_json(
                    f, &pane, screen, false, Style::default(), Style::default(), false, Color::Cyan, None, "",
                    false, status, FORMAT, 1, None, None, WindowContentStyles::default(),
                    PaneBorderIndicators::Off,
                )
            })
            .unwrap();
        let drawn = terminal.backend().buffer();
        for y in inner.y..inner.y + inner.height {
            let text: String = (0..10).map(|x| drawn[(x, y)].symbol()).collect();
            let row = pane_row(&firsts, 1, inner, y);
            assert_eq!(text.trim_end(), format!("row{row}"), "cursor {cursor}, label {status}, screen row {y}");
        }
    }
}

#[test]
fn a_selection_copies_the_rows_on_the_screen() {
    let screen = Rect::new(0, 0, 80, 29);
    let text = extract_selection_text(&tall(), screen, (0, 10), (9, 11), false, None, "off", "");
    assert_eq!(text, "row40\nrow41");
}

#[test]
fn a_double_click_takes_the_word_on_the_screen() {
    let screen = Rect::new(0, 0, 80, 29);
    // Row 8 reads "row8" and row 38, drawn on screen row 8, reads "row38".
    assert_eq!(word_bounds_at(&tall(), screen, screen, 4, 8, "off", ""), Some((0, 4)));
}

#[test]
fn a_release_and_a_drag_name_the_pane_of_the_press() {
    let screen = Rect::new(0, 0, 80, 29);
    let firsts = first_rows(&tall(), screen, "off");
    let pressed = Some((1, screen));
    assert_eq!(press_drag(pressed, &firsts, (9, 12), "off", ""), "pane-mouse 1 32 9 42 M\n");
    assert_eq!(press_release(pressed, &firsts, (9, 10), "off", ""), "pane-mouse 1 0 9 40 m\n");
    // Left of the pane and above it: its first column and the first row shown.
    let lower = Rect::new(20, 10, 40, 29);
    assert_eq!(press_release(Some((1, lower)), &firsts, (3, 4), "off", ""), "pane-mouse 1 0 0 30 m\n");
}

#[test]
fn without_a_press_in_a_pane_the_screen_cell_goes_out() {
    assert_eq!(press_drag(None, &[], (9, 12), "off", ""), "mouse-drag 9 12\n");
    assert_eq!(press_release(None, &[], (9, 10), "off", ""), "mouse-up 9 10\n");
}
