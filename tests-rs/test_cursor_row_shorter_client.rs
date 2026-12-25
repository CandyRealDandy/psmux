// A client shorter than the pane drew the cursor on the pane's last row.
//
// With `window-size largest` and two clients of different heights attached, the
// pane is taller than the shorter client. That client paints the bottom rows
// (`downscale_rows_v2`), but the cursor's row was only limited to the last one,
// not moved up by the rows that were cut from the top.
//
// Each test paints the pane through the client's own renderer and asserts that
// the cursor is on the screen row that shows the pane row it belongs to.

use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::Terminal;

use super::{pane_content_inner, pane_cursor_on_screen, render_layout_json};
use crate::layout::{CellRunJson, LayoutJson, RowRunsJson};

fn row_of(text: &str, cols: u16) -> RowRunsJson {
    let text = format!("{text:<width$}", width = cols as usize);
    RowRunsJson {
        runs: vec![CellRunJson {
            text,
            fg: "default".to_string(),
            bg: "default".to_string(),
            flags: 0,
            width: cols,
            link: None,
            ul: 0,
            ulc: None,
            ol: false,
        }],
    }
}

/// An active pane of `rows` x `cols` with "row N" on its first `used` rows.
fn pane(id: usize, rows: u16, cols: u16, used: u16) -> LayoutJson {
    let rows_v2 = (0..rows)
        .map(|r| row_of(&if r < used { format!("row {r}") } else { String::new() }, cols))
        .collect();
    LayoutJson::Leaf {
        id, rows, cols,
        cursor_row: 0, cursor_col: 0,
        alternate_screen: false, wants_mouse: false, hide_cursor: false, cursor_shape: 0, cursor_colour: None, cursor_blink: None, default_colours: None,
        active: true, copy_mode: false, scroll_offset: 0, view_offset: 0,
        sel_start_row: None, sel_start_col: None, sel_end_row: None, sel_end_col: None,
        sel_mode: None, copy_cursor_row: None, copy_cursor_col: None,
        content: Vec::new(), rows_v2, title: None, border_label: None, clock: false, copy_hl: Vec::new(), images: vec![],
    }
}

/// What the client paints on each row of a `w` x `h` screen.
fn painted(root: &LayoutJson, w: u16, h: u16, border_status: &str, border_format: &str) -> Vec<String> {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| {
        let area = Rect::new(0, 0, w, h);
        let active_rect = super::compute_active_rect_json(root, area);
        render_layout_json(
            f, root, area, false,
            Style::default().fg(Color::DarkGray),
            Style::default().fg(Color::Green),
            false, Color::Reset, active_rect, "", false, border_status, border_format, 1,
            crate::border_lines::border_chars("single"), None,
            super::WindowContentStyles::default(),
            crate::pane_border::PaneBorderIndicators::Colour,
        );
    }).unwrap();
    let buf = term.backend().buffer().clone();
    (0..h)
        .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>().trim_end().to_string())
        .collect()
}

#[test]
fn the_cursor_stays_on_its_own_row_when_the_top_is_cut() {
    // The measured case: a 59 row pane on a 29 row client, cursor on row 53.
    let root = pane(1, 59, 120, 59);
    let screen = painted(&root, 120, 29, "off", "");
    let (x, y) = pane_cursor_on_screen(&root, Rect::new(0, 0, 120, 29), 2, 53).unwrap();
    assert_eq!(screen[y as usize], "row 53", "the cursor is on screen row {y}");
    assert_eq!((x, y), (2, 23));
}

#[test]
fn every_painted_row_takes_its_cursor() {
    let root = pane(1, 100, 80, 100);
    let screen = painted(&root, 80, 70, "off", "");
    for row in 30..100u16 {
        let (_, y) = pane_cursor_on_screen(&root, Rect::new(0, 0, 80, 70), 0, row).unwrap();
        assert_eq!(screen[y as usize], format!("row {row}"));
    }
}

#[test]
fn a_cursor_on_a_row_that_was_cut_is_not_drawn() {
    // Nothing on this screen shows the row, so there is no place for it. tmux
    // turns the cursor off as well when it is outside the part a client shows.
    let root = pane(1, 59, 120, 59);
    assert_eq!(pane_cursor_on_screen(&root, Rect::new(0, 0, 120, 29), 2, 29), None);
    assert_eq!(pane_cursor_on_screen(&root, Rect::new(0, 0, 120, 29), 2, 30), Some((2, 0)));
}

#[test]
fn blank_rows_below_the_prompt_are_not_counted_as_cut() {
    // A shell with its prompt halfway down: the blank rows under it are dropped
    // first, so fewer rows are cut from the top than the heights suggest.
    let root = pane(1, 60, 80, 40);
    let screen = painted(&root, 80, 30, "off", "");
    let (_, y) = pane_cursor_on_screen(&root, Rect::new(0, 0, 80, 30), 5, 39).unwrap();
    assert_eq!(screen[y as usize], "row 39");
    // The empty line right under the text, where a new prompt line would be.
    assert_eq!(pane_cursor_on_screen(&root, Rect::new(0, 0, 80, 30), 0, 40), Some((0, 29)));
}

#[test]
fn a_pane_that_fits_keeps_its_cursor_where_it_was() {
    let root = pane(1, 30, 120, 30);
    let inner = Rect::new(4, 2, 120, 30);
    assert_eq!(pane_cursor_on_screen(&root, inner, 7, 24), Some((11, 26)));
    // Too wide only: columns are clipped, rows are not moved.
    let wide = pane(1, 30, 200, 30);
    assert_eq!(pane_cursor_on_screen(&wide, inner, 150, 24), Some((123, 26)));
}

#[test]
fn a_border_label_row_is_part_of_the_offset() {
    let root = pane(1, 59, 120, 59);
    let inner = pane_content_inner(Rect::new(0, 0, 120, 30), "top", "#{pane_index}");
    let screen = painted(&root, 120, 30, "top", "#{pane_index}");
    let (_, y) = pane_cursor_on_screen(&root, inner, 0, 53).unwrap();
    assert_eq!(screen[y as usize], "row 53");
}

#[test]
fn the_active_pane_of_a_split_is_the_one_that_counts() {
    let mut other = pane(1, 59, 60, 59);
    if let LayoutJson::Leaf { active, .. } = &mut other {
        *active = false;
    }
    let root = LayoutJson::Split {
        kind: "Horizontal".to_string(),
        sizes: vec![50, 50],
        children: vec![other, pane(2, 40, 60, 40)],
    };
    assert_eq!(pane_cursor_on_screen(&root, Rect::new(61, 0, 59, 30), 0, 35), Some((61, 25)));
}
