//! The public behaviour of masks.

use campion_graph::Mask;

#[test]
fn a_new_mask_shows_everything() {
    let mask = Mask::showing_all(130);

    assert_eq!(mask.len(), 130);
    assert!((0..130).all(|index| mask.shows(index)));
}

#[test]
fn a_flag_changes_alone_on_either_side_of_a_word_boundary() {
    for index in [0, 63, 64, 129] {
        let mut mask = Mask::showing_all(130);

        mask.hide(index);
        assert!((0..130).all(|other| mask.shows(other) == (other != index)), "{index}");

        mask.show(index);
        assert_eq!(mask, Mask::showing_all(130));
    }
}

#[test]
fn a_mask_can_be_empty() {
    assert!(Mask::showing_all(0).is_empty());
    assert!(!Mask::showing_all(1).is_empty());
}

#[test]
#[should_panic(expected = "outside a mask")]
fn a_flag_past_the_end_panics_even_inside_the_last_word() {
    Mask::showing_all(3).shows(3);
}
