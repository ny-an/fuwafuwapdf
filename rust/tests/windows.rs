//! What GDI has for fonts, as `shodo::windows` works it out. These hold on
//! any system; tests/smoke.py checks the fonts themselves on Windows.

use shodo::windows::{device_heights, substitute, whole_advance, wider_families};

#[test]
fn names() {
    assert_eq!(substitute("helvetica"), Some("Arial"));
    assert_eq!(substitute("Helvetica Neue"), None);
    assert_eq!(wider_families("Yu Gothic UI Semilight").collect::<Vec<_>>(), ["Yu Gothic UI", "Yu Gothic", "Yu"]);
    assert_eq!(wider_families("Meiryo").count(), 0);
}

#[test]
fn whole_advances() {
    // `あ` and `#` of MS UI Gothic at 14px and 15px in wkhtmltopdf.
    assert_eq!(whole_advance(11.43, 14.0, false), 11.0);
    assert_eq!(whole_advance(7.5, 15.0, false), 8.0);
    assert_eq!(whole_advance(7.5, 15.0, true), 9.0);
    // 8pt is measured at 11px.
    assert_eq!(whole_advance(10.67, 10.67, false), 11.0);
    assert_eq!(whole_advance(0.0, 14.0, true), 0.0);
}

#[test]
fn heights_for_square_pixels() {
    let mut table = vec![0, 0, 0, 1, 0, 2];
    // 2:1 pixels, then every other.
    table.extend([1, 2, 1, 1, 1, 0, 0, 0]);
    table.extend([0, 18, 0, 28]);
    table.extend([0, 1, 13, 13, 0, 13, 0, 99, 0xff, 0x9d]);
    table.extend([0, 2, 13, 14, 0, 13, 0, 13, 0xff, 0xfd, 0, 14, 0, 14, 0xff, 0xfc]);
    assert_eq!(device_heights(&table, 13), Some((13.0, 3.0)));
    assert_eq!(device_heights(&table, 14), Some((14.0, 4.0)));
    assert_eq!(device_heights(&table, 15), None);
    assert_eq!(device_heights(&table[..30], 14), None);
    assert_eq!(device_heights(&[], 14), None);
    table[10] = 0;
    assert_eq!(device_heights(&table, 14), None);
}
