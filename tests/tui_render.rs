//! ROM-less rendering tests for the LCD view, using synthetic LCD frames.

use termatama::tui::{LCD_HEIGHT, LCD_WIDTH, Lcd, LcdView, VIEW_COLS, VIEW_ROWS};
use vcts_ttylib::output::CountingWriter;

/// Text the pre-vcts-ttylib renderer printed for `lcd` (its `\r\n` line
/// endings become `\n`).
fn reference_text(lcd: &Lcd) -> String {
    let mut s = String::from("┌────────────────────────────────┐\n");
    for row in lcd {
        s.push('│');
        for &pixel in row {
            s.push(if pixel { '█' } else { ' ' });
        }
        s.push_str("│\n");
    }
    s.push_str("└────────────────────────────────┘\n");
    s
}

fn pattern(seed: usize) -> Lcd {
    let mut lcd = [[false; LCD_WIDTH]; LCD_HEIGHT];
    for (y, row) in lcd.iter_mut().enumerate() {
        for (x, p) in row.iter_mut().enumerate() {
            *p = (x * 7 + y * 3 + seed).is_multiple_of(5);
        }
    }
    lcd
}

#[test]
fn view_is_34_by_18_cells() {
    assert_eq!((VIEW_COLS, VIEW_ROWS), (34, 18));
}

#[test]
fn frames_match_the_previous_renderer() {
    let frames = [
        [[false; LCD_WIDTH]; LCD_HEIGHT],
        [[true; LCD_WIDTH]; LCD_HEIGHT],
        pattern(0),
        pattern(3),
    ];
    let mut view = LcdView::new();
    for lcd in &frames {
        view.draw(lcd);
        assert_eq!(view.frame().to_text(), reference_text(lcd));
    }
}

#[test]
fn unchanged_frames_write_nothing_and_changes_are_incremental() {
    let mut view = LcdView::new();
    let mut out = CountingWriter::recording();

    let lcd = pattern(1);
    view.draw(&lcd);
    view.present(&mut out).unwrap();
    assert_eq!(out.writes, 1, "first frame: one write");
    let full = out.bytes;
    assert!(full > 0);

    out.reset_counts();
    view.draw(&lcd);
    view.present(&mut out).unwrap();
    assert_eq!(
        (out.writes, out.bytes, out.flushes),
        (0, 0, 0),
        "unchanged frame"
    );

    let mut changed = lcd;
    changed[5][9] = !changed[5][9];
    view.draw(&changed);
    view.present(&mut out).unwrap();
    assert_eq!(out.writes, 1);
    assert!(
        out.bytes < full / 10,
        "one pixel: {} vs {full} bytes",
        out.bytes
    );

    out.reset_counts();
    view.invalidate();
    view.draw(&changed);
    view.present(&mut out).unwrap();
    assert!(out.bytes >= full / 2, "invalidate forces a full redraw");
}

#[test]
fn output_is_monochrome() {
    let mut view = LcdView::new();
    let mut out = CountingWriter::recording();
    view.draw(&pattern(2));
    view.present(&mut out).unwrap();
    let s = String::from_utf8(out.take_data()).unwrap();
    // Every SGR sequence (ESC [ params m) must be a plain reset.
    let mut rest = s.as_str();
    let mut sgr = 0;
    while let Some(i) = rest.find("\x1b[") {
        rest = &rest[i + 2..];
        let end = rest
            .find(|c: char| c.is_ascii_alphabetic())
            .expect("terminated CSI");
        if rest.as_bytes()[end] == b'm' {
            sgr += 1;
            assert!(matches!(&rest[..end], "" | "0"), "SGR {:?}", &rest[..end]);
        }
        rest = &rest[end + 1..];
    }
    assert!(sgr >= 1, "full redraw starts with an SGR reset");
}
